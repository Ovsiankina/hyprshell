//! The paint swirl as an iced `shader` widget, cut to a window with elliptical
//! corners. Same structure as `clock.rs`, with one difference that matters:
//! a surface shows several swirls, and iced shares one `Pipeline` between all
//! of them. A single uniform buffer would give every window the values of the
//! last one, so each window has its own slot, found by `Swirl::slot`.

use hyprshell_core::color::Rgba;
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
    /// Origin of this window and the eye, logical px. Relative to the panel in
    /// `panel` mode, to the output in `screen` mode.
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
}

impl<Message> shader::Program<Message> for Swirl {
    type State = ();
    type Primitive = Swirl;

    fn draw(&self, _state: &(), _cursor: mouse::Cursor, _bounds: Rectangle) -> Swirl {
        self.clone()
    }
}

/// Must match `struct Uniforms` in `swirl.wgsl`: eleven `vec4<f32>`.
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
}

impl Uniforms {
    fn new(s: &Swirl, b: &Rectangle, scale: f32) -> Self {
        Self {
            rect: [b.x * scale, b.y * scale, b.width * scale, b.height * scale],
            place: [s.origin[0], s.origin[1], s.eye[0], s.eye[1]],
            time: [s.phase, s.diagonal / s.units, s.diagonal, scale],
            shape: [3.3, 0.42, 6.0, 302.2],
            radii_x: s.radii.map(|r| r[0]),
            radii_y: s.radii.map(|r| r[1]),
            inset: s.inset,
            inks: s.inks.map(|c| [c.r * s.dim, c.g * s.dim, c.b * s.dim, 1.0]),
        }
    }
}

pub struct SwirlPipeline {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    slots: HashMap<u32, (wgpu::Buffer, wgpu::BindGroup)>,
}

impl shader::Pipeline for SwirlPipeline {
    fn new(device: &wgpu::Device, _queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let (pipeline, layout) = pipeline(device, format, "hyprshell.swirl", include_str!("shaders/swirl.wgsl"));
        Self { pipeline, layout, slots: HashMap::new() }
    }
}

impl shader::Primitive for Swirl {
    type Pipeline = SwirlPipeline;

    fn prepare(
        &self,
        p: &mut SwirlPipeline,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        bounds: &Rectangle,
        viewport: &Viewport,
    ) {
        let layout = &p.layout;
        let (buffer, _) = p.slots.entry(self.slot).or_insert_with(|| slot::<Uniforms>(device, layout));
        queue.write_buffer(buffer, 0, bytemuck::bytes_of(&Uniforms::new(self, bounds, viewport.scale_factor())));
    }

    fn draw(&self, p: &SwirlPipeline, pass: &mut wgpu::RenderPass<'_>) -> bool {
        if let Some((_, group)) = p.slots.get(&self.slot) {
            pass.set_pipeline(&p.pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        }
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
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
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
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label),
        bind_group_layouts: &[&layout],
        push_constant_ranges: &[],
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs_main"),
            buffers: &[],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs_main"),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview: None,
        cache: None,
    });
    (pipeline, layout)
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
