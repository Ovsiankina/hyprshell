//! A dot matrix: a graph of the system panel, one column a second, or a
//! heartbeat. One draw for thousands of dots, because the surface is painted
//! with every frame of a swirl or a pen.

use crate::swirl::{pipeline, slot};
use hyprshell_core::color::Rgba;
use hyprshell_core::game::Dots;
use hyprshell_core::vitals::trace::{Grid, Trace};
use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer;
use iced::advanced::widget::{Tree, Widget};
use iced::{Element, Length, Rectangle, Size, mouse};
use iced_wgpu::primitive::Renderer as _;
use iced::wgpu;
use iced::widget::shader::{self, Viewport};
use std::collections::HashMap;

/// As many as `graph.wgsl` takes: one reading of the lock on a screen 2160 high.
const COLUMNS: usize = 1024;

/// Logical pixels from one dot of the system panel to the next.
pub const PITCH: f32 = 8.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Graph {
    /// Unique among the graphs of one surface, stable from frame to frame.
    pub slot: u32,
    /// At most `COLUMNS`, each packed as `graph.wgsl` reads it.
    columns: Vec<u32>,
    pitch: f32,
    pub rows: usize,
    /// The columns hang from the top.
    pub down: bool,
    pub lit: Rgba,
    pub hot: Rgba,
    pub unlit: Rgba,
}

impl Graph {
    /// Columns that stand on the bottom, the critical ones in `hot`.
    pub fn history(slot: u32, columns: &[Dots], rows: usize, lit: Rgba, hot: Rgba, unlit: Rgba) -> Self {
        let columns = columns.iter().map(|(n, hot)| u32::from(*n) << 8 | 255 << 16 | u32::from(*hot) << 24).collect();
        Self { slot, columns, pitch: PITCH, rows, down: false, lit, hot, unlit }
    }

    /// A heartbeat on the matrix it was made for.
    pub fn beat(slot: u32, trace: &Trace, grid: Grid, lit: Rgba, unlit: Rgba) -> Self {
        // The rows of a trace count from the top.
        let column = |(top, bottom, scale): (usize, usize, f32)| top as u32 | (bottom as u32 + 1) << 8 | ((scale * 255.0) as u32) << 16;
        let columns = (0..trace.cols()).map(|i| trace.column(i).map_or(0, column)).collect();
        Self { slot, columns, pitch: grid.pitch as f32, rows: trace.rows(), down: true, lit, hot: lit, unlit }
    }

    pub fn size(&self) -> Size {
        Size::new(self.columns.len() as f32 * self.pitch, self.rows as f32 * self.pitch)
    }
}

impl<Message, Theme> Widget<Message, Theme, iced::Renderer> for Graph {
    fn size(&self) -> Size<Length> {
        let Size { width, height } = self.size();
        Size::new(Length::Fixed(width), Length::Fixed(height))
    }

    fn layout(&mut self, _tree: &mut Tree, _renderer: &iced::Renderer, _limits: &layout::Limits) -> layout::Node {
        layout::Node::new(Graph::size(self))
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut iced::Renderer,
        _theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        renderer.draw_primitive(layout.bounds(), self.clone());
    }
}

impl<'a, Message, Theme> From<Graph> for Element<'a, Message, Theme, iced::Renderer> {
    fn from(graph: Graph) -> Self {
        Element::new(graph)
    }
}

/// Must match `struct Uniforms` in `graph.wgsl`: 5 `vec4` and the columns.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniforms {
    rect: [f32; 4],
    grid: [f32; 4],
    lit: [f32; 4],
    hot: [f32; 4],
    unlit: [f32; 4],
    columns: [[u32; 4]; COLUMNS / 4],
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
        let mut columns = [[0; 4]; COLUMNS / 4];
        for (i, column) in self.columns.iter().take(COLUMNS).enumerate() {
            columns[i / 4][i % 4] = *column;
        }
        let uniforms = Uniforms {
            rect: [b.x * s, b.y * s, b.width * s, b.height * s],
            grid: [self.pitch, self.rows as f32, if self.down { 1.0 } else { 0.0 }, s],
            lit: self.lit.premultiplied(),
            hot: self.hot.premultiplied(),
            unlit: self.unlit.premultiplied(),
            columns,
        };
        let layout = &p.layout;
        let (buffer, _) = p.slots.entry(self.slot).or_insert_with(|| slot::<Uniforms>(device, layout));
        // Only the columns there are.
        let used = std::mem::offset_of!(Uniforms, columns) + 16 * self.columns.len().min(COLUMNS).div_ceil(4);
        queue.write_buffer(buffer, 0, &bytemuck::bytes_of(&uniforms)[..used]);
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
