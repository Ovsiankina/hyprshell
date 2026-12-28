//! A mark, torn or whole. The design's SVG is drawn once into a mask texture;
//! everything after that is a shader. A torn mark has a picture of its own
//! that every beat of its `MarkView` changes once, in order, however often
//! the surface is drawn and however many beats it has missed.

use crate::swirl::{build, module, premultiplied};
use hyprshell_core::Rgba;
use hyprshell_core::mark::{Block, Ink, MARGIN, MAX_BANDS, MAX_BLOCKS, MAX_SLICES, MarkView, Which};
use hyprshell_core::theme::Palette;
use iced::widget::shader::{self, Viewport};
use iced::{Element, Rectangle, mouse, wgpu};
use resvg::{tiny_skia, usvg};
use std::collections::HashMap;

/// The mark with the margin its pieces fly into: put the corner `MARGIN` up
/// and left of where the mark stands.
pub fn view<'a, Message: 'a>(mark: &MarkView, p: &Palette) -> Element<'a, Message> {
    let (w, h) = mark.which.sheet();
    shader::Shader::new(Paint { mark: mark.clone(), inks: [p.accent, p.glitch_red, p.glitch_cyan] }).width(w).height(h).into()
}

fn drawing(which: Which) -> &'static [u8] {
    match which {
        Which::Antenna => include_bytes!("../assets/marks/antenna.svg"),
        Which::Emblem | Which::Lock => include_bytes!("../assets/marks/emblem.svg"),
        Which::Brain => include_bytes!("../assets/marks/brain.svg"),
    }
}

#[derive(Debug, Clone)]
pub struct Paint {
    mark: MarkView,
    inks: [Rgba; 3],
}

impl<Message> shader::Program<Message> for Paint {
    type State = ();
    type Primitive = Paint;

    fn draw(&self, _state: &(), _cursor: mouse::Cursor, _bounds: Rectangle) -> Paint {
        self.clone()
    }
}

/// Must match `struct Uniforms` in `mark.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniforms {
    rect: [f32; 4],
    scale: [f32; 4],
    inks: [[f32; 4]; 3],
    grid: [f32; 4],
    slices: [[f32; 4]; MAX_SLICES],
    list: [[f32; 4]; MAX_BLOCKS],
}

const LABEL: &str = "hyprshell.mark";
const PICTURE: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

pub struct MarkPipeline {
    layout: wgpu::BindGroupLayout,
    cut: wgpu::RenderPipeline,
    show: wgpu::RenderPipeline,
    /// By mark and size in pixels: another monitor may have another scale.
    slots: HashMap<(Which, [u32; 2]), Slot>,
    /// What each mark was last prepared at; `draw` has no bounds.
    latest: HashMap<Which, [u32; 2]>,
}

struct Slot {
    mask: wgpu::TextureView,
    /// Of `fs_show`, and of `fs_cut`.
    shown: wgpu::Buffer,
    cut: wgpu::Buffer,
    /// `fs_show` for the plain mark, which has no picture.
    plain: wgpu::BindGroup,
    /// Only while it is torn.
    torn: Option<Torn>,
}

/// The picture of a torn mark, in two textures that take turns.
struct Torn {
    seed: u64,
    /// How many beats are in it.
    done: usize,
    now: usize,
    views: [wgpu::TextureView; 2],
    cut: [wgpu::BindGroup; 2],
    show: [wgpu::BindGroup; 2],
}

impl shader::Pipeline for MarkPipeline {
    fn new(device: &wgpu::Device, _queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let texture = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: false },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some(LABEL),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                    count: None,
                },
                texture(1),
                texture(2),
            ],
        });
        let module = module(device, LABEL, include_str!("shaders/mark.wgsl"));
        let picture = wgpu::ColorTargetState { format: PICTURE, blend: None, write_mask: wgpu::ColorWrites::ALL };
        Self {
            cut: build(device, LABEL, &module, "fs_cut", &[&layout], picture),
            show: build(device, LABEL, &module, "fs_show", &[&layout], premultiplied(format)),
            layout,
            slots: HashMap::new(),
            latest: HashMap::new(),
        }
    }
}

fn texture(device: &wgpu::Device, [width, height]: [u32; 2], format: wgpu::TextureFormat, usage: wgpu::TextureUsages) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(LABEL),
        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: usage | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    })
}

fn group(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, uniforms: &wgpu::Buffer, mask: &wgpu::TextureView, last: &wgpu::TextureView) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(LABEL),
        layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: uniforms.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(mask) },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(last) },
        ],
    })
}

/// How much of each pixel the mark covers, one byte per pixel.
fn coverage(which: Which, [w, h]: [u32; 2], scale: f32) -> Vec<u8> {
    let tree = usvg::Tree::from_data(drawing(which), &usvg::Options::default()).expect("the design's marks parse");
    let mut map = tiny_skia::Pixmap::new(w, h).expect("a mark has a size");
    let by = which.size().0 * scale / tree.size().width();
    let place = tiny_skia::Transform::from_scale(by, by).post_translate(MARGIN * scale, MARGIN * scale);
    resvg::render(&tree, place, &mut map.as_mut());
    map.pixels().iter().map(|p| p.alpha()).collect()
}

impl Slot {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue, layout: &wgpu::BindGroupLayout, which: Which, size: [u32; 2], scale: f32) -> Self {
        let mask = texture(device, size, wgpu::TextureFormat::R8Unorm, wgpu::TextureUsages::COPY_DST);
        queue.write_texture(
            mask.as_image_copy(),
            &coverage(which, size, scale),
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(size[0]), rows_per_image: None },
            mask.size(),
        );
        let mask = mask.create_view(&Default::default());
        let uniforms = || {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(LABEL),
                size: size_of::<Uniforms>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let (shown, cut) = (uniforms(), uniforms());
        let plain = group(device, layout, &shown, &mask, &mask);
        Self { mask, shown, cut, plain, torn: None }
    }

    fn tear(&self, device: &wgpu::Device, layout: &wgpu::BindGroupLayout, size: [u32; 2], seed: u64) -> Torn {
        // A new texture is empty.
        let views = [(); 2].map(|()| texture(device, size, PICTURE, wgpu::TextureUsages::RENDER_ATTACHMENT).create_view(&Default::default()));
        let groups = |uniforms| [0, 1].map(|i: usize| group(device, layout, uniforms, &self.mask, &views[i]));
        Torn { seed, done: 0, now: 0, cut: groups(&self.cut), show: groups(&self.shown), views }
    }
}

impl shader::Primitive for Paint {
    type Pipeline = MarkPipeline;

    fn prepare(&self, p: &mut MarkPipeline, device: &wgpu::Device, queue: &wgpu::Queue, b: &Rectangle, viewport: &Viewport) {
        let (mark, s) = (&self.mark, viewport.scale_factor());
        let size = [b.width, b.height].map(|v| ((v * s).round() as u32).max(1));
        let slot = p.slots.entry((mark.which, size)).or_insert_with(|| Slot::new(device, queue, &p.layout, mark.which, size, s));
        p.latest.insert(mark.which, size);
        tracing::debug!(target: "hyprshell::gpu", "mark {:?} beat {}", mark.which, mark.beats.len());

        let mut uniforms = Uniforms {
            rect: [b.x * s, b.y * s, b.width * s, b.height * s],
            scale: [s, 0.0, 0.0, 0.0],
            inks: self.inks.map(Rgba::premultiplied),
            grid: [0.0; 4],
            slices: [[0.0; 4]; MAX_SLICES],
            list: [[0.0; 4]; MAX_BLOCKS],
        };
        if mark.beats.is_empty() {
            slot.torn = None;
            uniforms.scale[1] = 1.0;
            return queue.write_buffer(&slot.shown, 0, bytemuck::bytes_of(&uniforms));
        }

        let torn = match slot.torn.take() {
            Some(torn) if torn.seed == mark.seed && torn.done <= mark.beats.len() => torn,
            _ => slot.tear(device, &p.layout, size, mark.seed),
        };
        let torn = slot.torn.insert(torn);
        for n in torn.done..mark.beats.len() {
            let cut = mark.cut(n);
            uniforms.scale[2] = cut.slices.len() as f32;
            uniforms.grid = [cut.block.0, cut.block.1, cut.cols as f32, 0.0];
            for (to, s) in uniforms.slices.iter_mut().zip(&cut.slices) {
                let ink = match s.ink {
                    Ink::Good => 0.0,
                    Ink::Red => 1.0,
                    Ink::Cyan => 2.0,
                };
                *to = [s.y, s.y + s.height, s.shift, ink + if s.clears { 10.0 } else { 0.0 }];
            }
            for (to, block) in uniforms.list.iter_mut().zip(&cut.blocks) {
                *to = match *block {
                    Block::Stay => [0.0; 4],
                    Block::Land => [1.0, 0.0, 0.0, 0.0],
                    Block::Wipe => [2.0, 0.0, 0.0, 0.0],
                    Block::Drag(x, y) => [3.0, x, y, 0.0],
                };
            }
            queue.write_buffer(&slot.cut, 0, bytemuck::bytes_of(&uniforms));
            // One submission per beat: the buffer has one beat at a time.
            let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some(LABEL) });
            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some(LABEL),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &torn.views[1 - torn.now],
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });
                pass.set_pipeline(&p.cut);
                pass.set_bind_group(0, &torn.cut[torn.now], &[]);
                pass.draw(0..3, 0..1);
            }
            queue.submit([encoder.finish()]);
            torn.now = 1 - torn.now;
            torn.done = n + 1;
        }
        for (to, band) in uniforms.list.iter_mut().zip(mark.bands_of(mark.beats.len() - 1).iter().take(MAX_BANDS)) {
            *to = [band.until, band.shift, 0.0, 0.0];
        }
        queue.write_buffer(&slot.shown, 0, bytemuck::bytes_of(&uniforms));
    }

    fn draw(&self, p: &MarkPipeline, pass: &mut wgpu::RenderPass<'_>) -> bool {
        let which = self.mark.which;
        if let Some(slot) = p.latest.get(&which).and_then(|size| p.slots.get(&(which, *size))) {
            pass.set_pipeline(&p.show);
            pass.set_bind_group(0, slot.torn.as_ref().map_or(&slot.plain, |t| &t.show[t.now]), &[]);
            pass.draw(0..3, 0..1);
        }
        true
    }
}
