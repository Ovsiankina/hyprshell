//! What the readout above the temperature shows: now, the next 24 hours as
//! dots, six facts and four days.

use crate::bar::bold;
use crate::icons;
use crate::lettering::{ink, known_width, words};
use crate::quads::Quads;
use crate::readout::{SIDE, TOP, WIDE};
use hyprshell_core::theme::{Palette, text as type_};
use hyprshell_core::weather::{Day, GRAPH, Icon, Mark, Report};
use iced::alignment::{Horizontal, Vertical};
use iced::widget::{Space, column, container, pin, row, stack};
use iced::{Background, Color, Element, Length, Rectangle, Size};

pub const HEIGHT: f32 = 433.0;

const NUMBER: (f32, f32) = (50.0, 56.0);
/// The facts: how wide a pair is, where the second column begins, their first
/// line and the way to the next.
const FACT: f32 = 155.0;
const SECOND: f32 = 199.0;
const FACTS: (f32, f32) = (292.0, 23.0);
/// The rule above the days.
const RULE: (f32, f32) = (368.0, 3.0);

pub fn icon(icon: Icon) -> &'static [u8] {
    match icon {
        Icon::Sun => icons::SUN,
        Icon::Moon => icons::MOON,
        Icon::Cloud => icons::CLOUD,
        Icon::Rain => icons::RAIN,
        Icon::Bolt => icons::BOLT,
    }
}

pub fn view<'a, Message: 'a>(place: &str, r: &Report, p: &Palette) -> Element<'a, Message> {
    let (loud, quiet, accent) = (ink(p.ink), ink(p.ink_2), ink(p.accent));
    let small = |text: String, color: Color| words(text, type_::TEXT, type_::SMALL, color);
    // From the left padding to the right one, at its end.
    let end = |text: String, color: Color| container(small(text, color)).width(WIDE - 2.0 * SIDE).align_x(Horizontal::Right);

    let dots = r.graph().into_iter().map(|dot| {
        let (r, color) = match dot.mark {
            Mark::Degrees => (2.7, accent),
            Mark::Rain => (2.4, loud),
            Mark::Empty => (1.0, ink(p.slit)),
        };
        (Rectangle { x: dot.x - r, y: dot.y - r, width: 2.0 * r, height: 2.0 * r }, r, color)
    });
    let graph = Quads { size: Size::new(GRAPH.0, GRAPH.1), shapes: dots.collect() };

    let number = r.degrees.to_string();
    let after = 84.0 + known_width(&number, type_::LETTERING, NUMBER.0) + 10.0;
    let ground = ink(p.ground);
    let rule = container(Space::new()).width(WIDE).height(RULE.1).style(move |_| container::Style { background: Some(Background::Color(ground)), ..Default::default() });
    let day = |d: &Day| {
        let name = row![small(d.name.clone(), quiet), crate::lettering::icon(icon(d.icon), 20.0, accent)].spacing(8.0).align_y(Vertical::Center);
        column![name, row![small(d.max.to_string(), loud).font(bold()), small(format!(" / {}", d.min), loud)]]
    };
    let apart = || Space::new().width(Length::Fill);
    let [a, b, c, d] = &r.days;
    let days = row![day(a), apart(), day(b), apart(), day(c), apart(), day(d)].width(WIDE - 2.0 * SIDE);

    let mut all = stack![
        Space::new().width(WIDE).height(HEIGHT),
        pin(words("weather".into(), type_::LETTERING, type_::TITLE, loud)).x(SIDE).y(TOP - 1.0),
        pin(end(format!("{}, {}", place.to_lowercase(), r.when), quiet)).x(SIDE).y(23.0),
        pin(crate::lettering::icon(icon(r.icon), 56.0, accent)).x(TOP).y(54.0),
        pin(words(number, type_::LETTERING, NUMBER, loud)).x(84.0).y(54.0),
        pin(words(format!("°C, {}", r.sky), type_::TEXT, type_::OPTION, loud)).x(after).y(71.0),
        pin(end(format!("feels like {} °C", r.feels), quiet)).x(SIDE).y(78.0),
        pin(graph).x(SIDE).y(122.0),
        pin(rule).y(RULE.0),
        pin(days).x(SIDE).y(RULE.0 + 13.0),
    ];
    for (i, hour) in r.labels.iter().enumerate() {
        all = all.push(pin(small(hour.clone(), quiet)).x(SIDE + i as f32 * GRAPH.0 / 4.0).y(262.0));
    }
    for (i, (name, value)) in r.facts.iter().enumerate() {
        let value = container(small(value.clone(), loud)).width(Length::Fill).align_x(Horizontal::Right);
        let x = if i % 2 == 0 { SIDE } else { SECOND };
        all = all.push(pin(row![small((*name).into(), quiet), value].width(FACT)).x(x).y(FACTS.0 + (i / 2) as f32 * FACTS.1));
    }
    all.into()
}
