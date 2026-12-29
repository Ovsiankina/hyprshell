//! Types through the on-screen keyboard into the window that has the focus,
//! as a finger would, for the nested compositor only.
//!
//! `osk_bench [word]...`: a word is what a key shows at that moment (`a`,
//! `shift`, `enter`) or `#30`, its code (`#57` is space); `hold:MS` lengthens the next touch,
//! `wait:MS` waits, `die` leaves with the next key
//! down and without a word, `leave` in good order. Alone it prints the keys.
//! `OSK_LAYOUT` and `OSK_OPTIONS` stand in for the layout of the bench.

use hyprshell_core::config::SwirlMode;
use hyprshell_core::motion::Pace;
use hyprshell_core::osk::{Board, Door, Hand, Osk};
use hyprshell_core::theme::DAY;
use std::time::{Duration, Instant};

fn main() -> Result<(), String> {
    if std::env::var_os("HYPRSHELL_DRY_RUN").is_none() {
        return Err("HYPRSHELL_DRY_RUN is not set: this would type into the session in use".into());
    }
    let mut rules = hyprshell_core::hypr::keyboard().map_err(|e| e.to_string())?.ok_or("no keyboard")?;
    if let Ok(layout) = std::env::var("OSK_LAYOUT") {
        rules.layout = layout;
        rules.options = std::env::var("OSK_OPTIONS").unwrap_or_default();
    }
    println!("{rules:?}");
    let board = Board::of(&rules)?;
    let mut osk = Osk::new(String::new(), board.clone(), Duration::ZERO, Pace::DESIGN);
    let words: Vec<String> = std::env::args().skip(1).collect();
    if words.is_empty() {
        for row in &board.rows {
            println!("{}", row.iter().map(|k| k.labels[..4].join("")).collect::<Vec<_>>().join("  "));
        }
        return Ok(());
    }
    let start = Instant::now();
    let door = Door::open(board.keymap)?;
    println!("open after {:?}", start.elapsed());
    let sleep = |ms| std::thread::sleep(Duration::from_millis(ms));
    let (mut hold, mut die, mut leave) = (20, false, false);
    for word in words {
        if let Some(ms) = word.strip_prefix("hold:") {
            hold = ms.parse().map_err(|_| word.clone())?;
            continue;
        }
        if let Some(ms) = word.strip_prefix("wait:") {
            sleep(ms.parse().map_err(|_| word.clone())?);
            continue;
        }
        if word == "die" || word == "leave" {
            (die, leave) = (word == "die", word == "leave");
            continue;
        }
        let view = osk.view(DAY, SwirlMode::Still, 0.0, (0, 0), 0.0, start.elapsed());
        let code = view.rows.iter().flatten().find(|k| k.label == word || format!("#{}", k.code) == word);
        let code = code.ok_or_else(|| format!("no key shows {word:?} now"))?.code;
        door.send(osk.hand(Hand::Down(code), start.elapsed(), Pace::DESIGN));
        sleep(hold);
        if die {
            std::process::exit(0);
        }
        if leave {
            drop(door);
            sleep(50);
            return Ok(());
        }
        door.send(osk.hand(Hand::Up, start.elapsed(), Pace::DESIGN));
        sleep(20);
        hold = 20;
    }
    Ok(())
}
