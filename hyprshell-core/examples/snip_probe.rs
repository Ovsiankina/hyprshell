//! Prints what snip could pick on the running Hyprland, by app name, never a
//! title. Takes no picture and starts nothing. Run with
//! `cargo run -p hyprshell-core --example snip_probe`.

use hyprshell_core::hypr;
use hyprshell_core::snip::{Runner, Screen, System, pointer};

fn main() {
    let monitors = hypr::monitors().expect("monitors");
    let clients = hypr::clients().expect("clients");
    let layers = hypr::layers().expect("layers");
    println!("pointer: {:?}", pointer());
    for m in &monitors {
        let s = Screen::new(m, &clients, &layers, 0, &[]);
        println!("{} at {:?}, {:?} logical, {:?} pixels", s.name, s.origin, s.size, s.pixels);
        for t in &s.targets {
            println!("  {} {:?} {}{}", t.name, t.rect, s.size_text(t.rect), if t.offered { "" } else { " (content only)" });
        }
    }
    for program in ["grim", "wl-copy", "swappy", "gpu-screen-recorder", "wf-recorder", "pactl"] {
        println!("{program}: {}", if System.has(program) { "installed" } else { "missing" });
    }
}
