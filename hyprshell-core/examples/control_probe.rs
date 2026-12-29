//! Prints what the control menu would read from this machine. Changes
//! nothing. Run with `cargo run -p hyprshell-core --example control_probe`;
//! `--events` follows the sound server.

use hyprshell_core::control::{AudioReader, Night, System, light};
use hyprshell_core::hypr;

fn main() {
    let outputs: Vec<String> = hypr::monitors().unwrap_or_default().into_iter().map(|m| m.name).collect();
    let lights = light::find(&System, &outputs);
    for output in &outputs {
        match lights.iter().find(|l| l.output == *output) {
            Some(l) => println!("light {output}: {} {l:?}", l.value()),
            None => println!("light {output}: cannot be dimmed"),
        }
    }
    println!("night: {:?}", Night::read(&System));
    for audio in AudioReader::connect(Box::new(System), true).expect("pactl") {
        println!("audio: {audio:#?}");
        if !std::env::args().any(|a| a == "--events") {
            break;
        }
    }
}
