//! The frozen screen under snip: its picture, the dim and the hole in one
//! shader. The picture is uploaded once, the first time it is drawn; what
//! moves with the pointer is a few numbers.

use crate::swirl::{build, module, premultiplied, slot, uniform_layout};
use hyprshell_core::Rgba;
use hyprshell_core::snip::{Frame, Rect};
use iced::wgpu;
use iced::widget::shader::{self, Viewport};
use iced::{Rectangle, mouse};
use std::fmt;
use std::sync::{Arc, Weak};

/// One output as it was when snip opened.
pub struct Frozen {
    pub frame: Frame,
    rgba: Vec<u8>,
}

impl Frozen {
    /// Slow for a whole screen: not on the UI thread.
    pub fn new(frame: Frame) -> Self {
        Self { rgba: frame.rgba(), frame }
    }

    /// A picture that is drawn as it is and never cut: its pixels are here
    /// once.
    pub fn picture(width: u32, height: u32, rgba: Vec<u8>) -> Self {
        Self { frame: Frame { width, height, rgb: Vec::new() }, rgba }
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
        let picture_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some(LABEL),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });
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
        let (width, height) = (of.frame.width, of.frame.height);
        tracing::debug!(target: "hyprshell::gpu", "upload {width}x{height}");
        let size = wgpu::Extent3d { width, height, depth_or_array_layers: 1 };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(LABEL),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            // As the surface: the values go through as they are.
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let rows = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4 * width), rows_per_image: None };
        queue.write_texture(texture.as_image_copy(), &of.rgba, rows, size);
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let picture = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(LABEL),
            layout: &self.picture_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) }],
        });
        let (uniforms, group) = slot::<Uniforms>(device, &self.layout);
        Slot { of: Arc::downgrade(of), uniforms, group, picture }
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
