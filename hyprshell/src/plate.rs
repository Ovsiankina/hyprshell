//! One flat piece of the sheet with elliptical corners and up to two slits.
//! iced borders take one radius per corner, so they cannot draw these.
//! Stack a `Plate` under the content: `stack![shader(plate), content]`.

use crate::swirl::{pipeline, slot};
use hyprshell_core::color::Rgba;
use iced::wgpu;
use iced::widget::shader::{self, Viewport};
use iced::{Rectangle, mouse};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
pub struct Plate {
    /// Unique among the plates of one surface, stable from frame to frame.
    pub slot: u32,
    pub color: Rgba,
    /// Corner radii (x, y): top left, top right, bottom right, bottom left.
    pub radii: [[f32; 2]; 4],
    /// Cut from the top, right, bottom and left.
    pub inset: [f32; 4],
    /// x and width of each slit; width 0 for none.
    pub slits: [[f32; 2]; 2],
    /// The width of the outline, for a plate that is only its edge; 0 for a
    /// filled one.
    pub ring: f32,
}

impl<Message> shader::Program<Message> for Plate {
    type State = ();
    type Primitive = Plate;

    fn draw(&self, _state: &(), _cursor: mouse::Cursor, _bounds: Rectangle) -> Plate {
        self.clone()
    }
}

/// A plate that is only there while the pointer is over it. Put it under
/// what it lights up.
pub struct Hover(pub Plate);

impl<Message> shader::Program<Message> for Hover {
    type State = bool;
    type Primitive = Plate;

    fn update(&self, over: &mut bool, _event: &iced::Event, bounds: Rectangle, cursor: mouse::Cursor) -> Option<shader::Action<Message>> {
        let is = cursor.is_over(bounds);
        (std::mem::replace(over, is) != is).then(shader::Action::request_redraw)
    }

    fn draw(&self, _over: &bool, cursor: mouse::Cursor, bounds: Rectangle) -> Plate {
        let mut plate = self.0.clone();
        if !cursor.is_over(bounds) {
            plate.color.a = 0.0;
        }
        plate
    }
}

/// Must match `struct Uniforms` in `plate.wgsl`: seven `vec4<f32>`.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniforms {
    rect: [f32; 4],
    color: [f32; 4],
    radii_x: [f32; 4],
    radii_y: [f32; 4],
    inset: [f32; 4],
    slits: [f32; 4],
    scale: [f32; 4],
}

pub struct PlatePipeline {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    slots: HashMap<u32, (wgpu::Buffer, wgpu::BindGroup)>,
}

impl shader::Pipeline for PlatePipeline {
    fn new(device: &wgpu::Device, _queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let (pipeline, layout) = pipeline(device, format, "hyprshell.plate", include_str!("shaders/plate.wgsl"));
        Self { pipeline, layout, slots: HashMap::new() }
    }
}

impl shader::Primitive for Plate {
    type Pipeline = PlatePipeline;

    fn prepare(
        &self,
        p: &mut PlatePipeline,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        b: &Rectangle,
        viewport: &Viewport,
    ) {
        let s = viewport.scale_factor();
        tracing::trace!(target: "hyprshell::gpu", "plate {} {}x{}", self.slot, b.width, b.height);
        let [a, c] = self.slits;
        let uniforms = Uniforms {
            rect: [b.x * s, b.y * s, b.width * s, b.height * s],
            color: self.color.premultiplied(),
            radii_x: self.radii.map(|r| r[0]),
            radii_y: self.radii.map(|r| r[1]),
            inset: self.inset,
            slits: [a[0], a[1], c[0], c[1]],
            scale: [s, self.ring, 0.0, 0.0],
        };
        let layout = &p.layout;
        let (buffer, _) = p.slots.entry(self.slot).or_insert_with(|| slot::<Uniforms>(device, layout));
        queue.write_buffer(buffer, 0, bytemuck::bytes_of(&uniforms));
    }

    fn draw(&self, p: &PlatePipeline, pass: &mut wgpu::RenderPass<'_>) -> bool {
        if let Some((_, group)) = p.slots.get(&self.slot) {
            pass.set_pipeline(&p.pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        }
        true
    }
}
