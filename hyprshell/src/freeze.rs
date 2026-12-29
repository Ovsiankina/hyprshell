//! The frozen screen under snip: its picture, the dim and the hole in one
//! shader. The picture is uploaded once, the first time it is drawn; what
//! moves with the pointer is a few numbers.

use crate::slats::{picture_layout, upload};
use crate::swirl::{build, module, premultiplied, slot, uniform_layout};
use hyprshell_core::Rgba;
use hyprshell_core::snip::{Frame, Rect, Shape, paint};
use iced::wgpu;
use iced::widget::shader::{self, Viewport};
use iced::{Rectangle, mouse};
use std::fmt;
use std::sync::{Arc, Mutex, Weak};

/// One output as it was when snip opened.
pub struct Frozen {
    pub frame: Frame,
    rgba: Vec<u8>,
    /// What was drawn on it since the last frame.
    drawn: Mutex<Option<Drawn>>,
}

struct Drawn {
    /// Only this part changed.
    part: Rect,
    shapes: Vec<Shape>,
    caret: bool,
}

impl Frozen {
    /// Slow for a whole screen: not on the UI thread.
    pub fn new(frame: Frame) -> Self {
        Self { rgba: frame.rgba(), frame, drawn: Mutex::default() }
    }

    /// Show these shapes. A mouse reports more often than a screen draws, so
    /// the pixels are made with the next frame.
    pub fn draw(&self, part: Rect, shapes: &[Shape], caret: bool) {
        let mut drawn = self.drawn.lock().unwrap_or_else(|e| e.into_inner());
        let part = drawn.as_ref().map_or(part, |d| d.part.around(part));
        *drawn = Some(Drawn { part, shapes: shapes.to_vec(), caret });
    }
}

/// Without the pixels: messages are printed.
impl fmt::Debug for Frozen {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Frozen({} x {})", self.frame.width, self.frame.height)
    }
}

#[derive(Debug, Clone)]
pub struct Freeze {
    pub frozen: Arc<Frozen>,
    /// In pixels of the frame.
    pub hole: Rect,
    pub scrim: Rgba,
}

impl<Message> shader::Program<Message> for Freeze {
    type State = ();
    type Primitive = Freeze;

    fn draw(&self, _state: &(), _cursor: mouse::Cursor, _bounds: Rectangle) -> Freeze {
        self.clone()
    }
}

/// Must match `struct Uniforms` in `freeze.wgsl`: three `vec4<f32>`.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniforms {
    rect: [f32; 4],
    hole: [f32; 4],
    scrim: [f32; 4],
}

struct Slot {
    /// Its picture is freed with the screen it belongs to.
    of: Weak<Frozen>,
    uniforms: wgpu::Buffer,
    group: wgpu::BindGroup,
    texture: wgpu::Texture,
    picture: wgpu::BindGroup,
}

pub struct FreezePipeline {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    picture_layout: wgpu::BindGroupLayout,
    slots: Vec<Slot>,
}

const LABEL: &str = "hyprshell.freeze";

impl shader::Pipeline for FreezePipeline {
    fn new(device: &wgpu::Device, _queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let layout = uniform_layout(device, LABEL);
        let picture_layout = picture_layout(device, LABEL);
        let module = module(device, LABEL, include_str!("shaders/freeze.wgsl"));
        let pipeline = build(device, LABEL, &module, "fs_main", &[&layout, &picture_layout], premultiplied(format));
        Self { pipeline, layout, picture_layout, slots: Vec::new() }
    }

    /// After every frame of any surface.
    fn trim(&mut self) {
        self.slots.retain(|s| s.of.strong_count() > 0);
    }
}

impl FreezePipeline {
    fn slot(&self, of: &Arc<Frozen>) -> Option<&Slot> {
        self.slots.iter().find(|s| std::ptr::eq(s.of.as_ptr(), Arc::as_ptr(of)))
    }

    fn upload(&self, device: &wgpu::Device, queue: &wgpu::Queue, of: &Arc<Frozen>) -> Slot {
        let (texture, picture) = upload(device, queue, &self.picture_layout, LABEL, (of.frame.width, of.frame.height), &of.rgba);
        let (uniforms, group) = slot::<Uniforms>(device, &self.layout);
        Slot { of: Arc::downgrade(of), uniforms, group, texture, picture }
    }
}

impl shader::Primitive for Freeze {
    type Pipeline = FreezePipeline;

    fn prepare(&self, p: &mut FreezePipeline, device: &wgpu::Device, queue: &wgpu::Queue, b: &Rectangle, viewport: &Viewport) {
        if p.slot(&self.frozen).is_none() {
            let new = p.upload(device, queue, &self.frozen);
            p.slots.push(new);
        }
        let Some(slot) = p.slot(&self.frozen) else { return };
        let drawn = self.frozen.drawn.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(Drawn { part, shapes, caret }) = drawn {
            let start = std::time::Instant::now();
            let rgba = paint(&self.frozen.frame, &shapes, caret, part);
            let (w, h) = (part.w as u32, part.h as u32);
            let to = wgpu::TexelCopyTextureInfo { origin: wgpu::Origin3d { x: part.x as u32, y: part.y as u32, z: 0 }, ..slot.texture.as_image_copy() };
            let rows = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4 * w), rows_per_image: None };
            queue.write_texture(to, &rgba, rows, wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 });
            tracing::debug!(target: "hyprshell::gpu", "drawn {w}x{h} in {:?}", start.elapsed());
        }
        let s = viewport.scale_factor();
        tracing::debug!(target: "hyprshell::gpu", "freeze {}x{} @{s}", b.width, b.height);
        let h = self.hole;
        let uniforms = Uniforms {
            rect: [b.x * s, b.y * s, b.width * s, b.height * s],
            hole: [h.x, h.y, h.right(), h.bottom()].map(|v| v as f32),
            scrim: self.scrim.premultiplied(),
        };
        queue.write_buffer(&slot.uniforms, 0, bytemuck::bytes_of(&uniforms));
    }

    fn draw(&self, p: &FreezePipeline, pass: &mut wgpu::RenderPass<'_>) -> bool {
        if let Some(slot) = p.slot(&self.frozen) {
            pass.set_pipeline(&p.pipeline);
            pass.set_bind_group(0, &slot.group, &[]);
            pass.set_bind_group(1, &slot.picture, &[]);
            pass.draw(0..3, 0..1);
        }
        true
    }
}
