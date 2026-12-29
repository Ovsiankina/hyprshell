//! The living dot field, drawn (`hyprshell_core::living` has the motion): one
//! quad over the field, the dots and their necks in the fragment shader.

use crate::swirl::{pipeline, slot};
use hyprshell_core::Rgba;
use hyprshell_core::living::{Drawn, ROOM};
use iced::widget::shader::{self, Viewport};
use iced::{Element, Rectangle, mouse, wgpu};
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq)]
pub struct Living {
    drawn: Arc<Drawn>,
    color: Rgba,
    pitch: f32,
}

/// How large it is at this pitch.
pub fn size(drawn: &Drawn, pitch: f32) -> (f32, f32) {
    (drawn.size.0 as f32 * pitch, drawn.size.1 as f32 * pitch)
}

pub fn view<'a, Message: 'a>(drawn: Arc<Drawn>, color: Rgba, pitch: f32) -> Element<'a, Message> {
    let (w, h) = size(&drawn, pitch);
    iced::widget::shader(Living { drawn, color, pitch }).width(w).height(h).into()
}

impl<Message> shader::Program<Message> for Living {
    type State = ();
    type Primitive = Living;

    fn draw(&self, _state: &(), _cursor: mouse::Cursor, _bounds: Rectangle) -> Living {
        self.clone()
    }
}

/// Must match `struct Uniforms` in `living.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct Uniforms {
    rect: [f32; 4],
    color: [f32; 4],
    info: [f32; 4],
    dots: [[f32; 4]; ROOM],
    link_a: [[f32; 4]; ROOM],
    link_b: [[f32; 4]; ROOM],
}

pub struct LivingPipeline {
    pipeline: wgpu::RenderPipeline,
    // One slot: a surface has one field, and every surface is prepared, drawn
    // and submitted before the next.
    slot: (wgpu::Buffer, wgpu::BindGroup),
}

impl shader::Pipeline for LivingPipeline {
    fn new(device: &wgpu::Device, _queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let (pipeline, layout) = pipeline(device, format, "hyprshell.living", include_str!("shaders/living.wgsl"));
        Self { pipeline, slot: slot::<Uniforms>(device, &layout) }
    }
}

impl shader::Primitive for Living {
    type Pipeline = LivingPipeline;

    fn prepare(&self, p: &mut LivingPipeline, _device: &wgpu::Device, queue: &wgpu::Queue, b: &Rectangle, viewport: &Viewport) {
        let s = viewport.scale_factor();
        let (mut dots, mut link_a, mut link_b) = ([[0.0; 4]; ROOM], [[0.0; 4]; ROOM], [[0.0; 4]; ROOM]);
        for (to, [x, y]) in dots.iter_mut().zip(&self.drawn.dots) {
            *to = [*x, *y, 0.0, 0.0];
        }
        for ((a, b), l) in link_a.iter_mut().zip(&mut link_b).zip(&self.drawn.links) {
            *a = [l.middle[0], l.middle[1], l.along[0], l.along[1]];
            *b = [l.half, l.height, l.radius, 0.0];
        }
        let uniforms = Uniforms {
            rect: [b.x * s, b.y * s, b.width * s, b.height * s],
            color: self.color.premultiplied(),
            info: [self.pitch * s, self.drawn.dots.len().min(ROOM) as f32, self.drawn.links.len().min(ROOM) as f32, 0.0],
            dots,
            link_a,
            link_b,
        };
        queue.write_buffer(&p.slot.0, 0, bytemuck::bytes_of(&uniforms));
    }

    fn draw(&self, p: &LivingPipeline, pass: &mut wgpu::RenderPass<'_>) -> bool {
        pass.set_pipeline(&p.pipeline);
        pass.set_bind_group(0, &p.slot.1, &[]);
        pass.draw(0..3, 0..1);
        true
    }
}
