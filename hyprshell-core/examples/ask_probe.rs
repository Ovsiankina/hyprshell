//! Prints whether an assistant answers on this machine and which models it
//! has. Asks nothing and loads no model. Run with
//! `cargo run -p hyprshell-core --example ask_probe`.

use hyprshell_core::ask::Ollama;

fn main() {
    let ollama = Ollama::default();
    match ollama.models() {
        Ok(models) => println!("{}: {models:?}", ollama.url),
        Err(e) => println!("{e}"),
    }
}
