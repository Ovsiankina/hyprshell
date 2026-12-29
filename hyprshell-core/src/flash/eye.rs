//! A picture of the windows of one workspace, through a connection that lives
//! only as long as the look. Only windows are in it: no wallpaper, no bar and
//! not the shade itself. What no window covers is transparent, and so is a
//! window that is still fading in, as far as it is.
//!
//! Not a picture of the one window, as run's previews take it with `grim -T`:
//! Hyprland gives none while a window changes its size, and one that has just
//! opened does. grim 1.5 crashes then.
// shortcut: Hyprland copies the whole workspace and every `STEP`th pixel is read
// here. Scaling it down on the graphics card first would need a buffer shared
// with it, which wgpu 27 cannot take in; when it can, the copy gets cheaper.

use super::{COLS, Picture, ROWS};
use crate::snip::Frame;
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::fs::{MemfdFlags, memfd_create};
use std::fs::File;
use std::os::fd::AsFd;
use std::os::unix::fs::FileExt;
use std::time::{Duration, Instant};
use wayland_client::globals::{BindError, GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_buffer::WlBuffer;
use wayland_client::protocol::wl_registry::{self, WlRegistry};
use wayland_client::protocol::wl_shm::{self, WlShm};
use wayland_client::protocol::wl_shm_pool::WlShmPool;
use wayland_client::{Connection, Dispatch, EventQueue, QueueHandle, delegate_noop, event_created_child};
use wayland_protocols::ext::image_capture_source::v1::client::ext_image_capture_source_v1::ExtImageCaptureSourceV1;
use wayland_protocols::ext::image_copy_capture::v1::client::ext_image_copy_capture_frame_v1::{self, ExtImageCopyCaptureFrameV1};
use wayland_protocols::ext::image_copy_capture::v1::client::ext_image_copy_capture_manager_v1::{ExtImageCopyCaptureManagerV1, Options};
use wayland_protocols::ext::image_copy_capture::v1::client::ext_image_copy_capture_session_v1::{self, ExtImageCopyCaptureSessionV1};
use wayland_protocols::ext::workspace::v1::client::ext_workspace_group_handle_v1::ExtWorkspaceGroupHandleV1;
use wayland_protocols::ext::workspace::v1::client::ext_workspace_handle_v1::{self, ExtWorkspaceHandleV1};
use wayland_protocols::ext::workspace::v1::client::ext_workspace_manager_v1::{self, ExtWorkspaceManagerV1};
use source::hyprland_workspace_image_capture_source_manager_v1::{CaptureMode, HyprlandWorkspaceImageCaptureSourceManagerV1};

/// Hyprland's own protocol, from hyprland-protocols.
#[allow(dead_code, non_camel_case_types, unused_imports, unused_variables, non_upper_case_globals, missing_docs, clippy::all)]
mod source {
    use wayland_client;
    use wayland_client::protocol::*;
    use wayland_protocols::ext::{image_capture_source::v1::client::*, workspace::v1::client::*};
    pub mod __interfaces {
        use wayland_client::protocol::__interfaces::*;
        use wayland_protocols::ext::{image_capture_source::v1::client::__interfaces::*, workspace::v1::client::__interfaces::*};
        wayland_scanner::generate_interfaces!("src/flash/hyprland-workspace-image-capture-source-v1.xml");
    }
    use self::__interfaces::*;
    wayland_scanner::generate_client_code!("src/flash/hyprland-workspace-image-capture-source-v1.xml");
}

/// Of the rows, and of the pixels in a row.
const STEP: u32 = 8;
/// An output that draws nothing gives no picture.
const PATIENCE: Duration = Duration::from_millis(500);

/// The windows of the workspace with this name. Blocking, until the output
/// draws its next frame.
pub fn look(workspace: &str) -> Result<Picture, String> {
    let (file, width, height) = take(workspace)?;
    read(&file, width, height).map_err(|e| e.to_string())
}

/// The same windows in full, for the assistant. As [`look`].
// shortcut: an open special workspace is not in it, nor is a panel of the
// shell; take them from grim when somebody misses them.
pub fn windows(workspace: &str) -> Result<Frame, String> {
    let (file, width, height) = take(workspace)?;
    pixels(&file, width, height)
}

/// The pixels as they come, with their size.
fn take(workspace: &str) -> Result<(File, u32, u32), String> {
    let connection = Connection::connect_to_env().map_err(|e| e.to_string())?;
    let (globals, mut queue) = registry_queue_init::<Seen>(&connection).map_err(|e| e.to_string())?;
    let qh = queue.handle();
    let missing = |e: BindError| e.to_string();
    let _spaces: ExtWorkspaceManagerV1 = globals.bind(&qh, 1..=1, ()).map_err(missing)?;
    let sources: HyprlandWorkspaceImageCaptureSourceManagerV1 = globals.bind(&qh, 1..=1, ()).map_err(missing)?;
    let copies: ExtImageCopyCaptureManagerV1 = globals.bind(&qh, 1..=1, ()).map_err(missing)?;
    let shm: WlShm = globals.bind(&qh, 1..=1, ()).map_err(missing)?;
    let end = Instant::now() + PATIENCE;
    let mut seen = Seen::default();
    wait(&mut queue, &mut seen, end, |s| s.listed)?;
    let space = seen.spaces.iter().find(|(_, name)| name == workspace).map(|(s, _)| s.clone()).ok_or("it is gone")?;
    let picture = sources.create_source(&space, CaptureMode::WindowsOnly, &qh, ());
    let session = copies.create_session(&picture, Options::empty(), &qh, ());
    wait(&mut queue, &mut seen, end, |s| s.told)?;
    let (width, height) = seen.size;
    let stride = width.checked_mul(4).filter(|s| *s > 0 && height > 0).ok_or("it has no size")?;
    let bytes = stride.checked_mul(height).and_then(|b| i32::try_from(b).ok()).ok_or("it is too large")?;
    let file = File::from(memfd_create("hyprshell-look", MemfdFlags::CLOEXEC).map_err(|e| e.to_string())?);
    file.set_len(bytes as u64).map_err(|e| e.to_string())?;
    let pool = shm.create_pool(file.as_fd(), bytes, &qh, ());
    // The one format Hyprland has for a workspace.
    let buffer = pool.create_buffer(0, width as i32, height as i32, stride as i32, wl_shm::Format::Argb8888, &qh, ());
    let frame = session.create_frame(&qh, ());
    frame.attach_buffer(&buffer);
    frame.damage_buffer(0, 0, width as i32, height as i32);
    frame.capture();
    wait(&mut queue, &mut seen, end, |s| s.taken.is_some())?;
    match seen.taken {
        Some(true) => Ok((file, width, height)),
        _ => Err("Hyprland gave no picture".into()),
    }
}

/// Read events until `done`, or give up at `end`.
fn wait(queue: &mut EventQueue<Seen>, seen: &mut Seen, end: Instant, done: impl Fn(&Seen) -> bool) -> Result<(), String> {
    loop {
        queue.dispatch_pending(seen).map_err(|e| e.to_string())?;
        if done(seen) {
            return Ok(());
        }
        queue.flush().map_err(|e| e.to_string())?;
        let left = end.checked_duration_since(Instant::now()).ok_or("it draws nothing")?;
        let Some(read) = queue.prepare_read() else { continue };
        let left = Timespec::try_from(left).map_err(|e| e.to_string())?;
        if poll(&mut [PollFd::new(&read.connection_fd(), PollFlags::IN)], Some(&left)).map_err(|e| e.to_string())? > 0 {
            read.read().map_err(|e| e.to_string())?;
        }
    }
}

/// Blue, green, red and alpha on black. An error when nothing is there.
fn pixels(file: &impl FileExt, width: u32, height: u32) -> Result<Frame, String> {
    let mut all = vec![0; width as usize * height as usize * 4];
    file.read_exact_at(&mut all, 0).map_err(|e| e.to_string())?;
    if all.iter().all(|b| *b == 0) {
        return Err("no window is there".into());
    }
    Ok(Frame { width, height, rgb: all.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0]]).collect() })
}

/// Rows of blue, green, red and alpha, the colors already multiplied with it.
fn read(file: &impl FileExt, width: u32, height: u32) -> std::io::Result<Picture> {
    let mut row = vec![0; width as usize * 4];
    let mut cells = vec![(0.0, 0.0, 0u32); COLS * ROWS];
    for y in (0..height).step_by(STEP as usize) {
        file.read_exact_at(&mut row, u64::from(y) * u64::from(width) * 4)?;
        let line = y as usize * ROWS / height as usize * COLS;
        for (x, p) in row.chunks_exact(4).enumerate().step_by(STEP as usize) {
            let (light, alpha, count) = &mut cells[line + x * COLS / width as usize];
            *light += (0.2126 * f32::from(p[2]) + 0.7152 * f32::from(p[1]) + 0.0722 * f32::from(p[0])) / 255.0;
            *alpha += f32::from(p[3]) / 255.0;
            *count += 1;
        }
    }
    Ok(Picture(cells.into_iter().map(|(light, alpha, n)| (light / n.max(1) as f32, alpha / n.max(1) as f32)).collect()))
}

#[derive(Default)]
struct Seen {
    spaces: Vec<(ExtWorkspaceHandleV1, String)>,
    /// Every workspace has said its name.
    listed: bool,
    size: (u32, u32),
    /// The size is known.
    told: bool,
    /// The picture is there, or failed.
    taken: Option<bool>,
}

impl Dispatch<ExtWorkspaceManagerV1, ()> for Seen {
    fn event(seen: &mut Self, _: &ExtWorkspaceManagerV1, event: ext_workspace_manager_v1::Event, (): &(), _: &Connection, _: &QueueHandle<Self>) {
        seen.listed |= matches!(event, ext_workspace_manager_v1::Event::Done);
    }
    event_created_child!(Seen, ExtWorkspaceManagerV1, [
        ext_workspace_manager_v1::EVT_WORKSPACE_GROUP_OPCODE => (ExtWorkspaceGroupHandleV1, ()),
        ext_workspace_manager_v1::EVT_WORKSPACE_OPCODE => (ExtWorkspaceHandleV1, ()),
    ]);
}

impl Dispatch<ExtWorkspaceHandleV1, ()> for Seen {
    fn event(seen: &mut Self, space: &ExtWorkspaceHandleV1, event: ext_workspace_handle_v1::Event, (): &(), _: &Connection, _: &QueueHandle<Self>) {
        if let ext_workspace_handle_v1::Event::Name { name } = event {
            seen.spaces.push((space.clone(), name));
        }
    }
}

impl Dispatch<ExtImageCopyCaptureSessionV1, ()> for Seen {
    fn event(seen: &mut Self, _: &ExtImageCopyCaptureSessionV1, event: ext_image_copy_capture_session_v1::Event, (): &(), _: &Connection, _: &QueueHandle<Self>) {
        match event {
            ext_image_copy_capture_session_v1::Event::BufferSize { width, height } => seen.size = (width, height),
            ext_image_copy_capture_session_v1::Event::Done => seen.told = true,
            _ => {}
        }
    }
}

impl Dispatch<ExtImageCopyCaptureFrameV1, ()> for Seen {
    fn event(seen: &mut Self, _: &ExtImageCopyCaptureFrameV1, event: ext_image_copy_capture_frame_v1::Event, (): &(), _: &Connection, _: &QueueHandle<Self>) {
        match event {
            ext_image_copy_capture_frame_v1::Event::Ready => seen.taken = Some(true),
            ext_image_copy_capture_frame_v1::Event::Failed { .. } => seen.taken = Some(false),
            _ => {}
        }
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for Seen {
    fn event(_: &mut Self, _: &WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}

delegate_noop!(Seen: ignore WlShm);
delegate_noop!(Seen: ignore WlShmPool);
delegate_noop!(Seen: ignore WlBuffer);
delegate_noop!(Seen: ignore ExtWorkspaceGroupHandleV1);
delegate_noop!(Seen: ignore HyprlandWorkspaceImageCaptureSourceManagerV1);
delegate_noop!(Seen: ignore ExtImageCaptureSourceV1);
delegate_noop!(Seen: ignore ExtImageCopyCaptureManagerV1);

#[cfg(test)]
mod tests {
    use super::*;

    fn picture((w, h): (u32, u32), pixel: impl Fn(u32, u32) -> [u8; 4]) -> Picture {
        let file = File::from(memfd_create("test", MemfdFlags::CLOEXEC).unwrap());
        let bytes: Vec<u8> = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).flat_map(|(x, y)| pixel(x, y)).collect();
        file.write_all_at(&bytes, 0).unwrap();
        read(&file, w, h).unwrap()
    }

    #[test]
    fn every_cell_has_the_light_of_its_part_of_the_screen() {
        // The left half is white, the right half nothing, on a size that no
        // cell divides evenly.
        let Picture(cells) = picture((1366, 769), |x, _| if x < 683 { [255; 4] } else { [0; 4] });
        assert_eq!(cells.len(), COLS * ROWS);
        for (i, cell) in cells.iter().enumerate() {
            match i % COLS {
                x if x < COLS / 2 - 1 => assert_eq!(*cell, (1.0, 1.0), "{i}"),
                x if x > COLS / 2 => assert_eq!(*cell, (0.0, 0.0), "{i}"),
                _ => {}
            }
        }
    }

    #[test]
    fn the_pixels_of_a_look_lie_on_black_and_nothing_is_no_picture() {
        let file = File::from(memfd_create("test", MemfdFlags::CLOEXEC).unwrap());
        file.write_all_at(&[1, 2, 3, 255, 0, 0, 100, 100], 0).unwrap();
        assert_eq!(pixels(&file, 2, 1).unwrap().rgb, [3, 2, 1, 100, 0, 0]);
        file.write_all_at(&[0; 8], 0).unwrap();
        assert_eq!(pixels(&file, 2, 1).unwrap_err(), "no window is there");
    }

    #[test]
    fn green_is_lighter_than_blue() {
        let of = |pixel| picture((640, 360), |_, _| pixel).0[0].0;
        assert!((of([255, 0, 0, 255]) - 0.0722).abs() < 1e-3, "blue");
        assert!((of([0, 255, 0, 255]) - 0.7152).abs() < 1e-3, "green");
        assert!((of([0, 0, 255, 255]) - 0.2126).abs() < 1e-3, "red");
    }
}
