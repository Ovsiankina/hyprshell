//! The slider of small dots, drawn (`hyprshell_core::grain` has the math):
//! one draw for all dots and necks of one, the grid in the fragment shader.
//!
//! A [`Grain`] says what one is. [`slider`] makes it a control that follows
//! the hand, [`bare`] only shows it, and a `Sheet` takes it with
//! `Sheet::grain`. Whichever draws it keeps the value on screen
//! ([`Seen`]) and asks for frames only while that moves.

use crate::options::NOTCH;
use crate::swirl::{pipeline, slot};
use hyprshell_core::Rgba;
use hyprshell_core::grain::{Grid, Seen};
use hyprshell_core::theme::Palette;
use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer;
use iced::advanced::widget::{Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell};
use iced::widget::shader::{self, Viewport};
use iced::{Element, Event, Length, Rectangle, Renderer, Size, Theme, mouse, wgpu, window};
use iced_wgpu::primitive::Renderer as _;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

/// The dots a uniform has room for: 256 columns of four.
// shortcut: a wider grid loses its right end, make the array longer when one is needed.
const ROOM: usize = 1024;
/// The value on screen moves at 60 frames a second.
const FRAME: Duration = Duration::from_micros(16_667);

/// `[motion] controls_ms` as a part of the design's, for every grain of the
/// process: 1 until somebody says otherwise.
static PACE: AtomicU32 = AtomicU32::new(1.0_f32.to_bits());

/// How fast the value on screen follows: `config.motion.pace().controls`.
/// Call it when the config was read.
pub fn set_pace(controls: f32) {
    PACE.store(controls.to_bits(), Ordering::Relaxed);
}

/// A time of the design's, in milliseconds, at the same pace.
pub fn pace(ms: u64) -> u64 {
    (ms as f32 * f32::from_bits(PACE.load(Ordering::Relaxed))) as u64
}

/// One more frame of the way to `to`. Answers when the next one is due.
pub fn step(seen: &mut Seen, to: f32, now: Instant) -> Option<Instant> {
    seen.step(to, now, f32::from_bits(PACE.load(Ordering::Relaxed))).then(|| now + FRAME)
}

/// One slider's dots: its grid, where it is heading and its inks.
#[derive(Debug, Clone, PartialEq)]
pub struct Grain {
    /// Unique among the grains of one surface, stable from frame to frame.
    pub slot: u32,
    pub grid: Grid,
    /// 0 to 1.
    pub value: f32,
    pub muted: bool,
    /// The bar, the middle of the gradient, the ground.
    inks: [Rgba; 3],
}

impl Grain {
    /// For an options row use `Grid::row(width)`.
    pub fn new(p: &Palette, slot: u32, grid: Grid, value: f32, muted: bool) -> Self {
        let bar = if muted { p.ink_2 } else { p.accent_fill };
        Self { slot, grid, value: value.clamp(0.0, 1.0), muted, inks: [bar, p.swirl[1], p.slit] }
    }

    /// What its dots take up.
    pub fn size(&self) -> Size {
        let (width, height) = self.grid.size();
        Size::new(width, height)
    }

    /// As it is drawn with this value on screen.
    pub fn seen(&self, seen: f32) -> Paint {
        Paint { grain: self.clone(), seen }
    }
}

/// A grain with the value that is on screen: what the GPU gets.
#[derive(Debug, Clone, PartialEq)]
pub struct Paint {
    grain: Grain,
    seen: f32,
}

/// Must match `struct Uniforms` in `grain.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniforms {
    rect: [f32; 4],
    grid: [f32; 4],
    inks: [[f32; 4]; 3],
    dots: [[u32; 4]; 256],
}

pub struct GrainPipeline {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    slots: HashMap<u32, (wgpu::Buffer, wgpu::BindGroup)>,
}

impl shader::Pipeline for GrainPipeline {
    fn new(device: &wgpu::Device, _queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let (pipeline, layout) = pipeline(device, format, "hyprshell.grain", include_str!("shaders/grain.wgsl"));
        Self { pipeline, layout, slots: HashMap::new() }
    }
}

impl shader::Primitive for Paint {
    type Pipeline = GrainPipeline;

    fn prepare(&self, p: &mut GrainPipeline, device: &wgpu::Device, queue: &wgpu::Queue, b: &Rectangle, viewport: &Viewport) {
        let (s, g) = (viewport.scale_factor(), &self.grain);
        tracing::trace!(target: "hyprshell::gpu", "grain {} {}", g.slot, self.seen);
        let mut dots = [[0; 4]; 256];
        for (i, dot) in g.grid.dots(self.seen, g.muted).iter().take(ROOM).enumerate() {
            let part = |v: f32| (v * 255.0).round() as u32;
            dots[i / 4][i % 4] = part(dot.scale) | part(dot.step) << 8 | u32::from(dot.right) << 16 | u32::from(dot.down) << 17;
        }
        let uniforms = Uniforms {
            rect: [b.x * s, b.y * s, b.width * s, b.height * s],
            grid: [g.grid.pitch, g.grid.rows as f32, g.grid.columns as f32, s],
            inks: g.inks.map(Rgba::premultiplied),
            dots,
        };
        let layout = &p.layout;
        let (buffer, _) = p.slots.entry(g.slot).or_insert_with(|| slot::<Uniforms>(device, layout));
        queue.write_buffer(buffer, 0, bytemuck::bytes_of(&uniforms));
    }

    fn draw(&self, p: &GrainPipeline, pass: &mut wgpu::RenderPass<'_>) -> bool {
        if let Some((_, group)) = p.slots.get(&self.grain.slot) {
            pass.set_pipeline(&p.pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        }
        true
    }
}

/// The dots alone. Nothing answers the pointer. For the lock screen and the
/// timer.
#[allow(dead_code)]
pub fn bare<'a, Message: 'a>(grain: Grain) -> Element<'a, Message> {
    let height = grain.size().height;
    Element::new(Slider { grain, height, hands: None })
}

/// The dots as a control, `height` tall with the dots in its middle. A press
/// or a drag says where along the dots the hand is, 0 to 1; the wheel says
/// how many steps, up being more. The edge of the bar is the knob.
pub fn slider<'a, Message: 'a>(
    grain: Grain,
    height: f32,
    on_slide: impl Fn(f32) -> Message + 'a,
    on_step: impl Fn(f32) -> Message + 'a,
) -> Element<'a, Message> {
    Element::new(Slider { grain, height, hands: Some((Box::new(on_slide), Box::new(on_step))) })
}

type Tell<'a, Message> = Box<dyn Fn(f32) -> Message + 'a>;

struct Slider<'a, Message> {
    grain: Grain,
    height: f32,
    /// What a slide and a step of the wheel say.
    hands: Option<(Tell<'a, Message>, Tell<'a, Message>)>,
}

struct Hand {
    /// Whose dots they were: another slider in this place starts anew.
    slot: u32,
    down: bool,
    /// Scrolled so far towards the next step.
    scrolled: f32,
    seen: Seen,
}

impl<Message> Widget<Message, Theme, Renderer> for Slider<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Hand>()
    }

    /// One that appears is where it is: only a change moves.
    fn state(&self) -> tree::State {
        tree::State::new(Hand { slot: self.grain.slot, down: false, scrolled: 0.0, seen: Seen::at(self.grain.value) })
    }

    fn diff(&self, tree: &mut Tree) {
        if tree.state.downcast_ref::<Hand>().slot != self.grain.slot {
            tree.state = Widget::<Message, Theme, Renderer>::state(self);
        }
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(self.grain.size().width), Length::Fixed(self.height))
    }

    fn layout(&mut self, _tree: &mut Tree, _renderer: &Renderer, _limits: &layout::Limits) -> layout::Node {
        layout::Node::new(Size::new(self.grain.size().width, self.height))
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        let hand = tree.state.downcast_mut::<Hand>();
        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            if let Some(next) = step(&mut hand.seen, self.grain.value, *now) {
                shell.request_redraw_at(next);
            }
            return;
        }
        let (Event::Mouse(event), Some((on_slide, on_step))) = (event, &self.hands) else { return };
        let bounds = layout.bounds();
        let over = cursor.is_over(bounds);
        // The hand holds it until it lets go, wherever it moves.
        let along = cursor.position().map(|at| ((at.x - bounds.x) / bounds.width).clamp(0.0, 1.0));
        match (event, along) {
            (mouse::Event::ButtonPressed(mouse::Button::Left), Some(to)) if over => {
                hand.down = true;
                shell.publish(on_slide(to));
            }
            (mouse::Event::CursorMoved { .. }, Some(to)) if hand.down => shell.publish(on_slide(to)),
            (mouse::Event::ButtonReleased(mouse::Button::Left), _) if hand.down => hand.down = false,
            (mouse::Event::WheelScrolled { delta }, _) if over => {
                hand.scrolled += match delta {
                    mouse::ScrollDelta::Lines { y, .. } => *y,
                    mouse::ScrollDelta::Pixels { y, .. } => y / NOTCH,
                };
                let steps = hand.scrolled.trunc();
                hand.scrolled -= steps;
                if steps != 0.0 {
                    shell.publish(on_step(steps));
                }
            }
            _ => return,
        }
        shell.capture_event();
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        let held = cursor.is_over(layout.bounds()) || tree.state.downcast_ref::<Hand>().down;
        match self.hands.is_some() && held {
            true => mouse::Interaction::ResizingHorizontally,
            false => mouse::Interaction::None,
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        _theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let (b, size) = (layout.bounds(), self.grain.size());
        let dots = Rectangle::new(iced::Point::new(b.x, b.y + (b.height - size.height) / 2.0), size);
        renderer.draw_primitive(dots, self.grain.seen(tree.state.downcast_ref::<Hand>().seen.value()));
    }
}
