//! A graph of the system panel: a dot matrix, one column a second. One draw
//! for a thousand dots, because the surface is painted with every swirl frame.

use crate::swirl::{pipeline, slot};
use hyprshell_core::color::Rgba;
use hyprshell_core::game::Dots;
use iced::Rectangle;
use iced::wgpu;
use iced::widget::shader::{self, Viewport};
use std::collections::HashMap;

/// Logical pixels from one dot to the next.
pub const PITCH: f32 = 8.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Graph {
    /// Unique among the graphs of one surface, stable from frame to frame.
    pub slot: u32,
    /// At most 80.
    pub columns: Vec<Dots>,
    pub rows: usize,
    /// The columns hang from the top.
    pub down: bool,
    pub lit: Rgba,
    pub hot: Rgba,
    pub unlit: Rgba,
}

/// Must match `struct Uniforms` in `graph.wgsl`: 25 `vec4`.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniforms {
    rect: [f32; 4],
    grid: [f32; 4],
    lit: [f32; 4],
    hot: [f32; 4],
    unlit: [f32; 4],
    columns: [[u32; 4]; 20],
}

pub struct GraphPipeline {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    slots: HashMap<u32, (wgpu::Buffer, wgpu::BindGroup)>,
}

impl shader::Pipeline for GraphPipeline {
    fn new(device: &wgpu::Device, _queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let (pipeline, layout) = pipeline(device, format, "hyprshell.graph", include_str!("shaders/graph.wgsl"));
        Self { pipeline, layout, slots: HashMap::new() }
    }
}

impl shader::Primitive for Graph {
    type Pipeline = GraphPipeline;

    fn prepare(&self, p: &mut GraphPipeline, device: &wgpu::Device, queue: &wgpu::Queue, b: &Rectangle, viewport: &Viewport) {
        let s = viewport.scale_factor();
        let mut columns = [[0; 4]; 20];
        for (i, (n, hot)) in self.columns.iter().take(80).enumerate() {
            columns[i / 4][i % 4] = u32::from(*n) + if *hot { 256 } else { 0 };
        }
        let uniforms = Uniforms {
            rect: [b.x * s, b.y * s, b.width * s, b.height * s],
            grid: [PITCH, self.rows as f32, if self.down { 1.0 } else { 0.0 }, s],
            lit: self.lit.premultiplied(),
            hot: self.hot.premultiplied(),
            unlit: self.unlit.premultiplied(),
            columns,
        };
        let layout = &p.layout;
        let (buffer, _) = p.slots.entry(self.slot).or_insert_with(|| slot::<Uniforms>(device, layout));
        queue.write_buffer(buffer, 0, bytemuck::bytes_of(&uniforms));
    }

    fn draw(&self, p: &GraphPipeline, pass: &mut wgpu::RenderPass<'_>) -> bool {
        if let Some((_, group)) = p.slots.get(&self.slot) {
            pass.set_pipeline(&p.pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        }
        true
    }
}
