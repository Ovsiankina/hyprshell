//! The mark on a window that gets the focus (`hyprshell_core::star` has the
//! shapes and the times): one quad, the shape and its dither in the shader.

use crate::swirl::{pipeline, slot};
use hyprshell_core::star::{MAX_CORNERS, StarView};
use iced::widget::shader::{self, Viewport};
use iced::{Element, Length, Rectangle, mouse, wgpu};

/// The white line, and a cell of the dither, in logical pixels.
const LINE: f32 = 1.25;
const CELL: f32 = 2.0;

#[derive(Debug, Clone)]
pub struct Needles(StarView);

pub fn view<'a, Message: 'a>(v: &StarView) -> Element<'a, Message> {
    iced::widget::shader(Needles(v.clone())).width(Length::Fill).height(Length::Fill).into()
}

impl<Message> shader::Program<Message> for Needles {
    type State = ();
    type Primitive = Needles;

    fn draw(&self, _state: &(), _cursor: mouse::Cursor, _bounds: Rectangle) -> Needles {
        self.clone()
    }
}

/// Must match `struct Uniforms` in `star.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct Uniforms {
    rect: [f32; 4],
    fill: [f32; 4],
    line: [f32; 4],
    info: [f32; 4],
    corners: [[f32; 4]; MAX_CORNERS],
}

pub struct NeedlesPipeline {
    pipeline: wgpu::RenderPipeline,
    // One slot: there is one mark, on a surface of its own.
    slot: (wgpu::Buffer, wgpu::BindGroup),
}

impl shader::Pipeline for NeedlesPipeline {
    fn new(device: &wgpu::Device, _queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let (pipeline, layout) = pipeline(device, format, "hyprshell.star", include_str!("shaders/star.wgsl"));
        Self { pipeline, slot: slot::<Uniforms>(device, &layout) }
    }
}

impl shader::Primitive for Needles {
    type Pipeline = NeedlesPipeline;

    fn prepare(&self, p: &mut NeedlesPipeline, _device: &wgpu::Device, queue: &wgpu::Queue, b: &Rectangle, viewport: &Viewport) {
        let s = viewport.scale_factor();
        let v = &self.0;
        let mut corners = [[0.0; 4]; MAX_CORNERS];
        for (to, [x, y]) in corners.iter_mut().zip(v.corners) {
            *to = [*x, *y, 0.0, 0.0];
        }
        let uniforms = Uniforms {
            rect: [b.x * s, b.y * s, b.width * s, b.height * s],
            fill: v.fill.premultiplied(),
            line: v.line.premultiplied(),
            info: [v.corners.len() as f32, LINE * s, (CELL * s).round().max(1.0), v.gone],
            corners,
        };
        queue.write_buffer(&p.slot.0, 0, bytemuck::bytes_of(&uniforms));
    }

    fn draw(&self, p: &NeedlesPipeline, pass: &mut wgpu::RenderPass<'_>) -> bool {
        pass.set_pipeline(&p.pipeline);
        pass.set_bind_group(0, &p.slot.1, &[]);
        pass.draw(0..3, 0..1);
        true
    }
}
