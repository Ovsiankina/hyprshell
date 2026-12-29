//! Prints this month, the to do list, the timer and the colors the shell would
//! use. Reads only. `cargo run -p hyprshell-core --example agenda_probe`.

use hyprshell_core::agenda::{self, Agenda, DayKind, Month, WEEKDAYS};
use hyprshell_core::{Config, theme::Palette, wheel::Wheel};

fn main() {
    let month = Month::default().view(chrono::Local::now().date_naive());
    println!("{}\n {}", month.title, WEEKDAYS.join("  "));
    for week in month.weeks {
        let cell = |d: agenda::Day| match d.kind {
            DayKind::Today => format!("[{:2}]", d.number),
            DayKind::In => format!(" {:2} ", d.number),
            DayKind::Out => "  . ".to_string(),
        };
        println!("{}", week.map(cell).concat());
    }
    let agenda = Agenda::load(&agenda::path());
    println!("{}: {:?}", agenda::path().display(), agenda.tasks);
    println!("timer {} running={}", agenda.pomodoro.timer.face(std::time::SystemTime::now()), agenda.pomodoro.timer.running());

    let path = Config::default_path();
    match Config::load(&path) {
        Ok(config) => {
            let p = Palette::of(&config.colors);
            println!("{}: {:?}", path.display(), config.colors);
            println!("ink {} accent {} fill {}", p.ink.hex(), p.accent.hex(), p.accent_fill.hex());
            println!("swirl {:?}", Wheel::new(&config.colors).dots().iter().map(|d| d.color.hex()).collect::<Vec<_>>());
        }
        Err(e) => println!("{e}"),
    }
}
