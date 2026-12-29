//! The ground of the lock while it arrives: dots that grow into a flat sheet.
//! One quad over the whole surface; the time is the only thing that changes.

use crate::swirl::{pipeline, slot};
use hyprshell_core::Rgba;
use iced::widget::shader::{self, Viewport};
use iced::{Rectangle, mouse, wgpu};

#[derive(Debug, Clone, PartialEq)]
pub struct Dots {
    pub ground: Rgba,
    /// Of the design's 640 ms.
    pub t_ms: f32,
    /// How much its left and its right edge closed in on the way out, and how
    /// far it was lifted, in logical pixels.
    pub away: [f32; 3],
}

/// With this time the sheet is flat.
pub const FLAT: f32 = 640.0;

impl<Message> shader::Program<Message> for Dots {
    type State = ();
    type Primitive = Dots;

    fn draw(&self, _state: &(), _cursor: mouse::Cursor, _bounds: Rectangle) -> Dots {
        self.clone()
    }
}

/// Must match `struct Dots` in `dots.wgsl`: three `vec4<f32>`.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniforms {
    ground: [f32; 4],
    rect: [f32; 4],
    time: [f32; 4],
}

pub struct DotsPipeline {
    pipeline: wgpu::RenderPipeline,
    // One slot: every surface is prepared, drawn and submitted before the next.
    slot: (wgpu::Buffer, wgpu::BindGroup),
}

impl shader::Pipeline for DotsPipeline {
    fn new(device: &wgpu::Device, _queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let (pipeline, layout) = pipeline(device, format, "hyprshell.dots", include_str!("../shaders/dots.wgsl"));
        Self { pipeline, slot: slot::<Uniforms>(device, &layout) }
    }
}

/// A frame with the dots was built: the lock's time may run.
pub static DRAWN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

impl shader::Primitive for Dots {
    type Pipeline = DotsPipeline;

    fn prepare(&self, p: &mut DotsPipeline, _device: &wgpu::Device, queue: &wgpu::Queue, b: &Rectangle, viewport: &Viewport) {
        let s = viewport.scale_factor();
        tracing::debug!(target: "hyprshell::gpu", "dots {} ms", self.t_ms);
        DRAWN.store(true, std::sync::atomic::Ordering::Relaxed);
        let uniforms = Uniforms {
            ground: self.ground.premultiplied(),
            rect: [b.x * s, b.y * s, b.width * s, b.height * s],
            time: [self.t_ms, self.away[0] * s, self.away[1] * s, self.away[2] * s],
        };
        queue.write_buffer(&p.slot.0, 0, bytemuck::bytes_of(&uniforms));
    }

    fn draw(&self, p: &DotsPipeline, pass: &mut wgpu::RenderPass<'_>) -> bool {
        pass.set_pipeline(&p.pipeline);
        pass.set_bind_group(0, &p.slot.1, &[]);
        pass.draw(0..3, 0..1);
        true
    }
}
