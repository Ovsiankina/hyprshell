//! A picture on the wallpaper, on its way or whole. It is uploaded once, at the
//! first frame that shows it; its texture goes when nothing holds the
//! [`Picture`] any more, with the next frame of any surface.

use crate::swirl::{build, module, premultiplied, slot, uniform_layout};
use hyprshell_core::theme::size::{CORNER_X, CORNER_Y};
use hyprshell_core::wall::{SLAT, SLAT_MS, SLATS_MS};
use iced::wgpu;
use iced::widget::shader::{self, Viewport};
use iced::{Rectangle, mouse};
use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex, Weak};

/// The pixels of an image as it covers one size of output.
pub struct Picture {
    size: (u32, u32),
    /// Until they are uploaded: a 4K screen has 32 MB of them.
    rgba: Mutex<Vec<u8>>,
}

impl Picture {
    /// The colors are multiplied by their alpha.
    pub fn new(size: (u32, u32), rgba: Vec<u8>) -> Self {
        Self { size, rgba: Mutex::new(rgba) }
    }
}

/// Without the pixels: messages are printed.
impl fmt::Debug for Picture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Picture({} x {})", self.size.0, self.size.1)
    }
}

/// What a picture is seen through, in logical pixels of the output.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Window {
    pub rect: Rectangle,
    /// Its slats start this much later.
    pub late: f32,
    /// Its top and its bottom corners are round.
    pub round: [bool; 2],
}

/// Lay it over the whole output.
#[derive(Debug, Clone)]
pub struct Slats {
    /// Unique among the pictures of one surface.
    pub slot: u32,
    pub picture: Arc<Picture>,
    pub windows: [Option<Window>; 2],
    /// Since they started; any large number for a picture that stands.
    pub ms: f32,
}

impl<Message> shader::Program<Message> for Slats {
    type State = ();
    type Primitive = Slats;

    fn draw(&self, _state: &(), _cursor: mouse::Cursor, _bounds: Rectangle) -> Slats {
        self.clone()
    }
}

/// Must match `struct Uniforms` in `slats.wgsl`: seven `vec4<f32>`.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniforms {
    rect: [f32; 4],
    time: [f32; 4],
    windows: [[f32; 4]; 2],
    shape: [[f32; 4]; 2],
    corner: [f32; 4],
}

pub struct SlatsPipeline {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    picture_layout: wgpu::BindGroupLayout,
    slots: HashMap<u32, (wgpu::Buffer, wgpu::BindGroup)>,
    pictures: Vec<(Weak<Picture>, wgpu::BindGroup)>,
}

const LABEL: &str = "hyprshell.slats";

impl shader::Pipeline for SlatsPipeline {
    fn new(device: &wgpu::Device, _queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let layout = uniform_layout(device, LABEL);
        let picture_layout = picture_layout(device, LABEL);
        let module = module(device, LABEL, include_str!("shaders/slats.wgsl"));
        let pipeline = build(device, LABEL, &module, "fs_main", &[&layout, &picture_layout], premultiplied(format));
        Self { pipeline, layout, picture_layout, slots: HashMap::new(), pictures: Vec::new() }
    }

    /// After every frame of any surface.
    fn trim(&mut self) {
        let before = self.pictures.len();
        self.pictures.retain(|(of, _)| of.strong_count() > 0);
        if self.pictures.len() < before {
            tracing::debug!(target: "hyprshell::gpu", "wallpaper pictures freed, {} left", self.pictures.len());
        }
    }
}

/// One texture that is read texel by texel. Shared with `freeze.rs`.
pub(crate) fn picture_layout(device: &wgpu::Device, label: &str) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(label),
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
    })
}

/// Shared with `freeze.rs`.
pub(crate) fn upload(device: &wgpu::Device, queue: &wgpu::Queue, layout: &wgpu::BindGroupLayout, label: &str, (width, height): (u32, u32), rgba: &[u8]) -> (wgpu::Texture, wgpu::BindGroup) {
    tracing::debug!(target: "hyprshell::gpu", "upload {width}x{height}");
    let size = wgpu::Extent3d { width, height, depth_or_array_layers: 1 };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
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
    queue.write_texture(texture.as_image_copy(), rgba, rows, size);
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout,
        entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) }],
    });
    (texture, group)
}

impl SlatsPipeline {
    fn picture(&self, of: &Arc<Picture>) -> Option<&wgpu::BindGroup> {
        self.pictures.iter().find(|(p, _)| std::ptr::eq(p.as_ptr(), Arc::as_ptr(of))).map(|(_, group)| group)
    }
}

impl shader::Primitive for Slats {
    type Pipeline = SlatsPipeline;

    fn prepare(&self, p: &mut SlatsPipeline, device: &wgpu::Device, queue: &wgpu::Queue, b: &Rectangle, viewport: &Viewport) {
        if p.picture(&self.picture).is_none() {
            let rgba = std::mem::take(&mut *self.picture.rgba.lock().unwrap_or_else(|e| e.into_inner()));
            if rgba.is_empty() {
                return;
            }
            let (_, group) = upload(device, queue, &p.picture_layout, LABEL, self.picture.size, &rgba);
            p.pictures.push((Arc::downgrade(&self.picture), group));
        }
        let s = viewport.scale_factor();
        tracing::debug!(target: "hyprshell::gpu", "picture {} {}x{} @{s} {} ms", self.slot, b.width, b.height, self.ms);
        let shape = |w: Window| [(w.rect.width / SLAT).round().max(1.0), w.late, w.round[0] as u8 as f32, w.round[1] as u8 as f32];
        let uniforms = Uniforms {
            rect: [b.x * s, b.y * s, b.width * s, b.height * s],
            time: [s, self.ms.min(1e6), SLAT_MS, SLATS_MS],
            windows: self.windows.map(|w| w.map_or([0.0; 4], |w| [w.rect.x, w.rect.y, w.rect.width, w.rect.height])),
            shape: self.windows.map(|w| w.map_or([1.0, 0.0, 0.0, 0.0], shape)),
            corner: [CORNER_X, CORNER_Y, 0.0, 0.0],
        };
        let layout = &p.layout;
        let (buffer, _) = p.slots.entry(self.slot).or_insert_with(|| slot::<Uniforms>(device, layout));
        queue.write_buffer(buffer, 0, bytemuck::bytes_of(&uniforms));
    }

    fn draw(&self, p: &SlatsPipeline, pass: &mut wgpu::RenderPass<'_>) -> bool {
        if let (Some((_, group)), Some(picture)) = (p.slots.get(&self.slot), p.picture(&self.picture)) {
            pass.set_pipeline(&p.pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.set_bind_group(1, picture, &[]);
            pass.draw(0..3, 0..1);
        }
        true
    }
}
