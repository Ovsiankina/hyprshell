//! The paint swirl as an iced `shader` widget, cut to a window with elliptical
//! corners. A surface shows several swirls, and iced shares one `Pipeline`
//! between all of them. A single uniform buffer would give every window the
//! values of the last one, so each window has its own slot, found by
//! `Swirl::slot`.
//!
//! How a window ends is its cut: `shader(swirl.cut(Kind::Rake, End::Right))`,
//! with the kind from the table in `docs/design/specs/swirl.md`. Only the
//! wallpaper's windows are drawn whole, as `shader(swirl)`.

use hyprshell_core::color::Rgba;
use hyprshell_core::cut::{Cut, End, Kind, PIECES};
use iced::wgpu;
use iced::widget::shader::{self, Viewport};
use iced::{Rectangle, mouse};
use std::collections::HashMap;

/// One window onto the paint. Plain data: put it in the view-model.
#[derive(Debug, Clone, PartialEq)]
pub struct Swirl {
    /// Unique among the swirls of one surface, stable from frame to frame.
    pub slot: u32,
    /// Phase: seconds of running time * speed (0.32) + seed.
    pub phase: f32,
    /// Where the surface's corner and the eye lie in the pattern, logical px.
    /// `panel` mode: the corner is zero and the eye is inside the surface.
    /// `screen` mode: the corner is the surface's place on the output and the
    /// eye is the output's centre. The window's own place inside the surface
    /// is added when it is drawn.
    pub origin: [f32; 2],
    pub eye: [f32; 2],
    /// Diagonal of the output in logical px.
    pub diagonal: f32,
    /// Field units across the diagonal. 30, or 44 to 78 for thin windows.
    pub units: f32,
    /// Corner radii (x, y): top left, top right, bottom right, bottom left.
    pub radii: [[f32; 2]; 4],
    /// Cut from the top, right, bottom and left. The opening animation.
    pub inset: [f32; 4],
    pub inks: [Rgba; 4],
    /// `Palette::swirl_dim`.
    pub dim: f32,
    /// `screen` mode: compute the pattern at half size, ink it at full size.
    pub half: bool,
}

impl Swirl {
    /// The window with its end cut. The cut is a mask in the window's own
    /// pixels: it stands still while the paint moves and while `inset` opens.
    pub fn cut(self, kind: Kind, end: End) -> Paint {
        Paint { swirl: self, cut: Some(Cut::new(kind, end)) }
    }
}

/// A window and how it ends: what is drawn. Whole when it has no cut.
#[derive(Debug, Clone, PartialEq)]
pub struct Paint {
    pub swirl: Swirl,
    pub cut: Option<Cut>,
}

impl From<Swirl> for Paint {
    fn from(swirl: Swirl) -> Self {
        Self { swirl, cut: None }
    }
}

impl<Message> shader::Program<Message> for Swirl {
    type State = ();
    type Primitive = Paint;

    fn draw(&self, _state: &(), _cursor: mouse::Cursor, _bounds: Rectangle) -> Paint {
        self.clone().into()
    }
}

impl<Message> shader::Program<Message> for Paint {
    type State = ();
    type Primitive = Paint;

    fn draw(&self, _state: &(), _cursor: mouse::Cursor, _bounds: Rectangle) -> Paint {
        self.clone()
    }
}

/// Must match `struct Uniforms` in `swirl.wgsl`: 27 `vec4<f32>`.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniforms {
    rect: [f32; 4],
    place: [f32; 4],
    time: [f32; 4],
    shape: [f32; 4],
    radii_x: [f32; 4],
    radii_y: [f32; 4],
    inset: [f32; 4],
    inks: [[f32; 4]; 4],
    /// The cut's strip: long, high, whether it runs down the window, whether
    /// it ends at the left or the top. A length of 0: no cut.
    cut: [f32; 4],
    /// The dot of `gap`: x, y, radius.
    dot: [f32; 4],
    /// Two for each piece: one side and the height of its bend, the other side.
    pieces: [[f32; 4]; 2 * PIECES],
}

impl Uniforms {
    fn new(paint: &Paint, b: &Rectangle, scale: f32) -> Self {
        let s = &paint.swirl;
        let mask = paint.cut.map(|cut| cut.mask(b.width, b.height));
        // A piece that is not there ends before it begins.
        let mut pieces = [[0.0, 0.0, 0.0, 1.0], [-1.0; 4]].repeat(PIECES);
        for (i, p) in mask.iter().flat_map(|m| &m.pieces).enumerate() {
            pieces[2 * i] = [p.from[0], p.from[1], p.from[2], p.at];
            pieces[2 * i + 1] = [p.to[0], p.to[1], p.to[2], 0.0];
        }
        let [x, y, r] = mask.as_ref().and_then(|m| m.dot).unwrap_or([0.0, 0.0, -1.0]);
        Self {
            cut: mask.as_ref().map_or([0.0; 4], |m| [m.long, m.high, m.upright as u8 as f32, m.back as u8 as f32]),
            dot: [x, y, r, 0.0],
            pieces: pieces.try_into().expect("two for each piece"),
            rect: [b.x * scale, b.y * scale, b.width * scale, b.height * scale],
            place: [s.origin[0] + b.x, s.origin[1] + b.y, s.eye[0], s.eye[1]],
            time: [s.phase, s.diagonal / s.units, s.diagonal, scale],
            shape: [3.3, 0.42, 6.0, 302.2],
            radii_x: s.radii.map(|r| r[0]),
            radii_y: s.radii.map(|r| r[1]),
            inset: s.inset,
            // Premultiplied: inks are opaque except in a card that fades.
            inks: s.inks.map(|c| [c.r * s.dim * c.a, c.g * s.dim * c.a, c.b * s.dim * c.a, c.a]),
        }
    }
}

const LABEL: &str = "hyprshell.swirl";
const FIELD_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R16Float;

pub struct SwirlPipeline {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    slots: HashMap<u32, (wgpu::Buffer, wgpu::BindGroup)>,
    /// `screen` mode: `fs_field` into a half-size target, then `fs_ink`.
    field: wgpu::RenderPipeline,
    ink: wgpu::RenderPipeline,
    field_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    /// Half-size targets by slot and size in pixels. iced shares this pipeline
    /// between all surfaces, and the same slot can have another size on a
    /// monitor with another scale.
    // shortcut: a size that is no longer used is never freed; add `trim` when
    // swirl windows start to change size.
    halves: HashMap<(u32, [u32; 2]), Half>,
    /// The size each slot was last prepared at; `draw` has no bounds.
    latest: HashMap<u32, [u32; 2]>,
}

struct Half {
    uniforms: wgpu::Buffer,
    group: wgpu::BindGroup,
    view: wgpu::TextureView,
    /// Group 1 of `fs_ink`: the field and its sampler.
    sample: wgpu::BindGroup,
}

impl Half {
    fn new(device: &wgpu::Device, p: &SwirlPipeline, size: [u32; 2]) -> Self {
        let (uniforms, group) = slot::<Uniforms>(device, &p.layout);
        let view = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some(LABEL),
                size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: FIELD_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&wgpu::TextureViewDescriptor::default());
        let sample = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(LABEL),
            layout: &p.field_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&p.sampler) },
            ],
        });
        Self { uniforms, group, view, sample }
    }
}

impl shader::Pipeline for SwirlPipeline {
    fn new(device: &wgpu::Device, _queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let module = module(device, LABEL, include_str!("shaders/swirl.wgsl"));
        let layout = uniform_layout(device, LABEL);
        let field_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some(LABEL),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let field_target = wgpu::ColorTargetState { format: FIELD_FORMAT, blend: None, write_mask: wgpu::ColorWrites::ALL };
        Self {
            pipeline: build(device, LABEL, &module, "fs_main", &[&layout], premultiplied(format)),
            field: build(device, LABEL, &module, "fs_field", &[&layout], field_target),
            ink: build(device, LABEL, &module, "fs_ink", &[&layout, &field_layout], premultiplied(format)),
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some(LABEL),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            layout,
            field_layout,
            slots: HashMap::new(),
            halves: HashMap::new(),
            latest: HashMap::new(),
        }
    }
}

impl shader::Primitive for Paint {
    type Pipeline = SwirlPipeline;

    fn prepare(
        &self,
        p: &mut SwirlPipeline,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        bounds: &Rectangle,
        viewport: &Viewport,
    ) {
        let scale = viewport.scale_factor();
        let uniforms = Uniforms::new(self, bounds, scale);
        let layout = &p.layout;
        let s = &self.swirl;
        let (buffer, _) = p.slots.entry(s.slot).or_insert_with(|| slot::<Uniforms>(device, layout));
        queue.write_buffer(buffer, 0, bytemuck::bytes_of(&uniforms));
        // One line per swirl per frame; count them to measure the cost.
        tracing::debug!(target: "hyprshell::gpu", "swirl {} {}x{} @{scale} half={}", s.slot, bounds.width, bounds.height, s.half);
        if !s.half {
            return;
        }

        let size = [bounds.width, bounds.height].map(|v| ((v * scale / 2.0).ceil() as u32).max(1));
        let key = (s.slot, size);
        if !p.halves.contains_key(&key) {
            let half = Half::new(device, p, size);
            p.halves.insert(key, half);
        }
        p.latest.insert(s.slot, size);
        let half = &p.halves[&key];
        // The same field with half as many pixels per logical pixel. The
        // target is rounded up, so it may reach a pixel past the window.
        let field = Uniforms {
            rect: [0.0, 0.0, size[0] as f32, size[1] as f32],
            time: [uniforms.time[0], uniforms.time[1], uniforms.time[2], scale / 2.0],
            ..uniforms
        };
        queue.write_buffer(&half.uniforms, 0, bytemuck::bytes_of(&field));
        // `prepare` has no encoder and `render` would paint this swirl after
        // every plate of its layer, so the field pass is a submission of its own.
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some(LABEL) });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(LABEL),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &half.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(&p.field);
            pass.set_bind_group(0, &half.group, &[]);
            pass.draw(0..3, 0..1);
        }
        queue.submit([encoder.finish()]);
    }

    fn draw(&self, p: &SwirlPipeline, pass: &mut wgpu::RenderPass<'_>) -> bool {
        let s = &self.swirl;
        let Some((_, group)) = p.slots.get(&s.slot) else { return true };
        if s.half {
            let Some(half) = p.latest.get(&s.slot).and_then(|size| p.halves.get(&(s.slot, *size))) else {
                return true;
            };
            pass.set_pipeline(&p.ink);
            pass.set_bind_group(1, &half.sample, &[]);
        } else {
            pass.set_pipeline(&p.pipeline);
        }
        pass.set_bind_group(0, group, &[]);
        pass.draw(0..3, 0..1);
        true
    }
}

/// One full-screen triangle, one uniform buffer, premultiplied blending.
/// Shared with `plate.rs`.
pub(crate) fn pipeline(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    label: &str,
    source: &str,
) -> (wgpu::RenderPipeline, wgpu::BindGroupLayout) {
    let layout = uniform_layout(device, label);
    let pipeline = build(device, label, &module(device, label, source), "fs_main", &[&layout], premultiplied(format));
    (pipeline, layout)
}

pub(crate) fn module(device: &wgpu::Device, label: &str, source: &str) -> wgpu::ShaderModule {
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    })
}

pub(crate) fn uniform_layout(device: &wgpu::Device, label: &str) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(label),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }],
    })
}

pub(crate) fn premultiplied(format: wgpu::TextureFormat) -> wgpu::ColorTargetState {
    wgpu::ColorTargetState {
        format,
        blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
        write_mask: wgpu::ColorWrites::ALL,
    }
}

pub(crate) fn build(
    device: &wgpu::Device,
    label: &str,
    module: &wgpu::ShaderModule,
    fragment: &str,
    groups: &[&wgpu::BindGroupLayout],
    target: wgpu::ColorTargetState,
) -> wgpu::RenderPipeline {
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label),
        bind_group_layouts: groups,
        push_constant_ranges: &[],
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs_main"),
            buffers: &[],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(fragment),
            targets: &[Some(target)],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview: None,
        cache: None,
    })
}

pub(crate) fn slot<U>(device: &wgpu::Device, layout: &wgpu::BindGroupLayout) -> (wgpu::Buffer, wgpu::BindGroup) {
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("hyprshell.slot"),
        size: size_of::<U>() as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("hyprshell.slot"),
        layout,
        entries: &[wgpu::BindGroupEntry { binding: 0, resource: buffer.as_entire_binding() }],
    });
    (buffer, group)
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::wgpu::naga;

    fn parsed(name: &str, source: &str) -> naga::Module {
        let module = naga::front::wgsl::parse_str(source).unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(source)));
        let mut validator = naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all());
        validator.validate(&module).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        module
    }

    // A shader that does not parse is a panic at the first frame, not at the build.
    #[test]
    fn every_shader_parses_and_is_valid() {
        for (name, source) in [
            ("dots", include_str!("shaders/dots.wgsl")),
            ("freeze", include_str!("shaders/freeze.wgsl")),
            ("grain", include_str!("shaders/grain.wgsl")),
            ("graph", include_str!("shaders/graph.wgsl")),
            ("living", include_str!("shaders/living.wgsl")),
            ("mark", include_str!("shaders/mark.wgsl")),
            ("plate", include_str!("shaders/plate.wgsl")),
            ("slats", include_str!("shaders/slats.wgsl")),
            ("star", include_str!("shaders/star.wgsl")),
            ("swirl", include_str!("shaders/swirl.wgsl")),
        ] {
            parsed(name, source);
        }
    }

    #[test]
    fn the_uniforms_are_as_large_as_the_shader_reads_them() {
        for (name, source, size) in [
            ("swirl", include_str!("shaders/swirl.wgsl"), size_of::<Uniforms>()),
            ("living", include_str!("shaders/living.wgsl"), size_of::<crate::living::Uniforms>()),
            ("star", include_str!("shaders/star.wgsl"), size_of::<crate::star::Uniforms>()),
        ] {
            let module = parsed(name, source);
            let (_, uniforms) = module.types.iter().find(|(_, t)| t.name.as_deref() == Some("Uniforms")).unwrap();
            let naga::TypeInner::Struct { span, .. } = uniforms.inner else { panic!("a struct") };
            assert_eq!(span as usize, size, "{name}");
        }
    }
}
