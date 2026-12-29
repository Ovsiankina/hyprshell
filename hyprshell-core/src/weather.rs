//! The weather for the bar's cell and the readout above it: one question an
//! hour to a server that speaks Open-Meteo's `/v1/forecast`. Off until the
//! config says where, and then that goes to the config's server and nowhere
//! else, rounded to about a kilometre.
//!
//! When to ask is [`State::weather_due`]; nothing here keeps time. The last
//! answer is on disk, for a start without a network.

use crate::config::{Weather, state_dir, write_atomic};
use crate::control::Runner;
use crate::state::State;
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// From one question to the next, whether it was answered or not.
pub const EVERY: Duration = Duration::from_secs(60 * 60);
/// An answer older than this is none: its hours are over, and its time would
/// be read as today's.
const OLD: Duration = Duration::from_secs(24 * 60 * 60);
/// The graph: two columns an hour, the rows of the degrees and of the rain.
const HOURS: usize = 24;
const LINE: usize = 13;
const RAIN: usize = 5;
pub const PITCH: f32 = 7.0;
/// Between the degrees and the rain.
const APART: f32 = 8.0;
pub const GRAPH: (f32, f32) = (HOURS as f32 * 2.0 * PITCH, (LINE + RAIN) as f32 * PITCH + APART);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Sun,
    Moon,
    Cloud,
    Rain,
    Bolt,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Day {
    /// `tue`.
    pub name: String,
    pub icon: Icon,
    pub max: i32,
    pub min: i32,
}

/// What one answer says, as the readout writes it.
#[derive(Clone, PartialEq, Debug)]
pub struct Report {
    /// When it was asked, in seconds since 1970.
    asked: u64,
    /// When it was measured, `20:45`, on the clock of the place.
    pub when: String,
    pub degrees: i32,
    pub feels: i32,
    pub sky: &'static str,
    pub icon: Icon,
    pub facts: [(&'static str, String); 6],
    /// The next 24 hours: degrees, the chance of rain from 0 to 1, and the
    /// hour that every sixth of them is.
    pub hours: Vec<f32>,
    pub rain: Vec<f32>,
    pub labels: [String; 4],
    pub days: [Day; 4],
}

/// Open-Meteo's answer, the parts used. Times are `2026-12-29T20:45` on the
/// clock of the place, so they compare as text.
#[derive(Deserialize)]
struct Answer {
    current: Current,
    hourly: Hourly,
    daily: Daily,
}

#[derive(Deserialize)]
struct Current {
    time: String,
    temperature_2m: f32,
    apparent_temperature: f32,
    relative_humidity_2m: f32,
    is_day: u8,
    weather_code: u8,
    wind_speed_10m: f32,
    wind_direction_10m: f32,
    pressure_msl: f32,
}

#[derive(Deserialize)]
struct Hourly {
    time: Vec<String>,
    temperature_2m: Vec<f32>,
    /// Some models give none.
    precipitation_probability: Vec<Option<f32>>,
}

#[derive(Deserialize)]
struct Daily {
    time: Vec<String>,
    weather_code: Vec<u8>,
    temperature_2m_max: Vec<f32>,
    temperature_2m_min: Vec<f32>,
    sunrise: Vec<String>,
    sunset: Vec<String>,
    precipitation_sum: Vec<f32>,
}

/// A code of the WMO's table 4677, as Open-Meteo uses it.
// shortcut: snow is drawn as rain, the design has no icon for it; use one when it does.
fn sky(code: u8, day: bool) -> (&'static str, Icon) {
    let clear = if day { Icon::Sun } else { Icon::Moon };
    match code {
        0 => ("clear", clear),
        1 => ("mostly clear", clear),
        2 => ("partly cloudy", Icon::Cloud),
        45 | 48 => ("fog", Icon::Cloud),
        51..=57 => ("drizzle", Icon::Rain),
        61..=67 => ("rain", Icon::Rain),
        71..=77 | 85 | 86 => ("snow", Icon::Rain),
        80..=82 => ("showers", Icon::Rain),
        95..=99 => ("thunderstorm", Icon::Bolt),
        _ => ("cloudy", Icon::Cloud),
    }
}

/// Where the wind comes from.
fn wind(degrees: f32) -> &'static str {
    let eighth = (degrees.rem_euclid(360.0) / 45.0).round() as usize % 8;
    ["north", "north east", "east", "south east", "south", "south west", "west", "north west"][eighth]
}

impl Report {
    /// `None` when a part is missing: half an answer is none.
    fn read(answer: &str, asked: u64) -> Option<Report> {
        let Answer { current: now, hourly, daily } = serde_json::from_str(answer).ok()?;
        let today = now.time.get(..10)?;
        let clock = |time: &str| time.get(11..16).map(str::to_string);
        let whole = |v: f32| v.round() as i32;

        let next = hourly.time.iter().position(|t| *t > now.time)?;
        let ahead = next..next + HOURS;
        let label = |i: usize| hourly.time.get(next + i)?.get(11..13).map(str::to_string);
        let day = |i: usize| {
            Some(Day {
                name: daily.time.get(i)?.parse::<NaiveDate>().ok()?.format("%a").to_string().to_lowercase(),
                icon: sky(*daily.weather_code.get(i)?, true).1,
                max: whole(*daily.temperature_2m_max.get(i)?),
                min: whole(*daily.temperature_2m_min.get(i)?),
            })
        };
        let first = daily.time.iter().position(|d| d == today)?;
        let (words, icon) = sky(now.weather_code, now.is_day != 0);
        Some(Report {
            asked,
            when: clock(&now.time)?,
            degrees: whole(now.temperature_2m),
            feels: whole(now.apparent_temperature),
            sky: words,
            icon,
            facts: [
                ("wind", format!("{} km/h, {}", whole(now.wind_speed_10m), wind(now.wind_direction_10m))),
                ("rain today", format!("{:.1} mm", daily.precipitation_sum.get(first)?)),
                ("humidity", format!("{}%", whole(now.relative_humidity_2m))),
                ("sunrise", clock(daily.sunrise.get(first)?)?),
                ("pressure", format!("{} hPa", whole(now.pressure_msl))),
                ("sunset", clock(daily.sunset.get(first)?)?),
            ],
            hours: hourly.temperature_2m.get(ahead.clone())?.to_vec(),
            rain: hourly.precipitation_probability.get(ahead)?.iter().map(|p| p.unwrap_or(0.0) / 100.0).collect(),
            labels: [label(0)?, label(6)?, label(12)?, label(18)?],
            days: [day(first + 1)?, day(first + 2)?, day(first + 3)?, day(first + 4)?],
        })
    }

    fn age(&self, now: SystemTime) -> Duration {
        now.duration_since(UNIX_EPOCH + Duration::from_secs(self.asked)).unwrap_or_default()
    }

    /// The next 24 hours as dots: a line of the degrees and the chance of rain
    /// standing under it, on a grid of points.
    pub fn graph(&self) -> Vec<Dot> {
        let (low, high) = self.hours.iter().fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(*v), h.max(*v)));
        let range = if high > low { high - low } else { 1.0 };
        let row = |i| ((1.0 - (between(&self.hours, i) - low) / range) * (LINE - 1) as f32).round() as usize;
        let mut dots = Vec::new();
        let mut before = row(0);
        for i in 0..2 * HOURS {
            let (at, from) = (row(i), before);
            before = at;
            let mut dot = |on: bool, j: usize, y: f32, mark: Mark| {
                if on || i % 2 == 0 && j % 2 == 0 {
                    dots.push(Dot { x: (i as f32 + 0.5) * PITCH, y, mark: if on { mark } else { Mark::Empty } });
                }
            };
            for j in 0..LINE {
                let on = j == at || j > at.min(from) && j < at.max(from);
                dot(on, j, (j as f32 + 0.5) * PITCH, Mark::Degrees);
            }
            let wet = (between(&self.rain, i) * RAIN as f32).round() as usize;
            for j in 0..RAIN {
                dot(j < wet, j, GRAPH.1 - (j as f32 + 0.5) * PITCH, Mark::Rain);
            }
        }
        dots
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mark {
    Degrees,
    Rain,
    /// A point of the grid.
    Empty,
}

/// One dot of the graph, by its middle.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Dot {
    pub x: f32,
    pub y: f32,
    pub mark: Mark,
}

/// The value in column `i`, eased from one hour to the next.
fn between(hours: &[f32], i: usize) -> f32 {
    let last = hours.len() - 1;
    let x = (i as f32 / 2.0 - 0.25).clamp(0.0, last as f32);
    let (k, t) = (x as usize, x.fract());
    hours[k] + (hours[(k + 1).min(last)] - hours[k]) * t * t * (3.0 - 2.0 * t)
}

/// What is asked. Two decimals are about a kilometre, finer than any model.
fn address(w: &Weather) -> String {
    format!(
        "{}/v1/forecast?latitude={:.2}&longitude={:.2}&timezone=auto&forecast_days=6\
         &current=temperature_2m,apparent_temperature,relative_humidity_2m,is_day,weather_code,wind_speed_10m,wind_direction_10m,pressure_msl\
         &hourly=temperature_2m,precipitation_probability\
         &daily=weather_code,temperature_2m_max,temperature_2m_min,sunrise,sunset,precipitation_sum",
        w.url.trim_end_matches('/'),
        w.at[0],
        w.at[1],
    )
}

/// The last answer, as it is on disk.
#[derive(Serialize, Deserialize)]
struct Kept {
    at: [f64; 2],
    asked: u64,
    answer: String,
}

pub fn path() -> Option<PathBuf> {
    Some(state_dir()?.join("weather.json"))
}

/// The answer of before the restart, if it was for this place.
pub fn load(path: &Path, w: &Weather) -> Option<Report> {
    let kept: Kept = serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()?;
    Report::read(&kept.answer, kept.asked).filter(|_| kept.at == w.at)
}

/// Ask once, and keep the answer in `path`. Blocking, up to ten seconds.
/// With `curl`, as the covers: it has the encryption that a place needs.
/// A redirect is not followed.
pub fn ask(runner: &dyn Runner, w: &Weather, path: Option<&Path>) -> Option<Report> {
    let url = address(w);
    let curl = ["curl", "--silent", "--show-error", "--fail", "--globoff", "--proto", "=http,https", "--max-time", "10", "--max-filesize", "1000000", "--url", &url];
    // Without the command: the place is in it.
    let answer = runner.run(&curl).map_err(|e| tracing::warn!("weather: {}", e.why)).ok()?;
    let asked = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs();
    let Some(report) = Report::read(&answer, asked) else {
        tracing::warn!("weather: the answer is not what it should be");
        return None;
    };
    if let Some(path) = path {
        let text = serde_json::to_string(&Kept { at: w.at, asked, answer }).ok()?;
        if let Err(e) = write_atomic(path, &text) {
            tracing::warn!("{}: {e}", path.display());
        }
    }
    Some(report)
}

impl State {
    /// When the weather is to be asked for, if ever.
    pub fn weather_at(&self) -> Option<Duration> {
        (self.bar_seen() && self.config.weather.on()).then_some(self.weather_next)
    }

    /// Ask for it again now.
    pub fn weather_again(&mut self) {
        self.weather_in(Duration::ZERO);
    }

    fn weather_in(&mut self, wait: Duration) {
        (self.weather_next, self.weather_hour) = (self.now + wait, self.unix + wait);
    }

    /// It is time to ask. The next time is set here and not by the answer, so
    /// no failure and no hiding makes the shell ask more often.
    pub fn weather_due(&mut self) -> Option<Weather> {
        self.weather_at().filter(|at| *at <= self.now || self.weather_hour <= self.unix)?;
        self.weather_in(EVERY);
        Some(self.config.weather.clone())
    }

    /// The answer to a question, unless the config asks another one by now.
    /// Without one the last stays, and its time says how old it is.
    pub fn weather_came(&mut self, asked: &Weather, answer: Option<Report>) {
        if asked.asks_the_same(&self.config.weather) && let Some(report) = answer {
            self.weather = Some(Arc::new(report));
        }
        let now = self.unix;
        self.weather.take_if(|r| r.age(now) >= OLD);
        self.settle_readout();
    }

    /// The answer of before the restart. It counts for the hour it was for.
    pub fn weather_was(&mut self, report: Report) {
        let age = report.age(self.unix);
        if age < OLD {
            self.weather_in(EVERY.saturating_sub(age));
            self.weather = Some(Arc::new(report));
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::control::RunError;
    use std::sync::Mutex;

    /// The shape of Open-Meteo's answer, with invented values.
    pub fn answer(time: &str) -> String {
        let days = ["2026-12-28", "2026-12-29", "2026-12-30", "2026-12-31", "2027-01-01", "2027-01-02"];
        let hours: Vec<String> = days.iter().flat_map(|d| (0..24).map(move |h| format!("{d}T{h:02}:00"))).collect();
        let degrees: Vec<f32> = (0..hours.len()).map(|i| i as f32 / 10.0).collect();
        let mut rain: Vec<Option<f32>> = (0..hours.len()).map(|i| Some(i as f32 % 100.0)).collect();
        rain[22] = None;
        serde_json::json!({
            "current": {
                "time": time, "interval": 900, "temperature_2m": -0.4, "apparent_temperature": -3.5, "relative_humidity_2m": 81,
                "is_day": 0, "weather_code": 3, "wind_speed_10m": 14.4, "wind_direction_10m": 268, "pressure_msl": 1011.6
            },
            "hourly": { "time": hours, "temperature_2m": degrees, "precipitation_probability": rain },
            "daily": {
                "time": days, "weather_code": [61, 0, 73, 95, 2, 3],
                "temperature_2m_max": [5.0, 7.4, 6.0, 5.0, 3.0, 1.0], "temperature_2m_min": [1.0, 0.6, 3.0, 2.0, -2.2, 0.0],
                "sunrise": days.map(|d| format!("{d}T08:14")), "sunset": days.map(|d| format!("{d}T16:47")),
                "precipitation_sum": [2.4, 0.0, 1.0, 1.0, 1.0, 1.0]
            }
        })
        .to_string()
    }

    pub fn report() -> Report {
        Report::read(&answer("2026-12-28T20:45"), 1_798_490_000).unwrap()
    }

    fn at(url: &str) -> Weather {
        Weather { url: url.into(), at: [12.345678, -98.765432], place: "home".into() }
    }

    #[test]
    fn an_answer_is_read_as_the_readout_writes_it() {
        let r = report();
        assert_eq!((r.when.as_str(), r.degrees, r.feels, r.sky, r.icon), ("20:45", 0, -4, "cloudy", Icon::Cloud));
        let fact = |name| r.facts.iter().find(|(n, _)| *n == name).unwrap().1.as_str();
        assert_eq!((fact("wind"), fact("rain today"), fact("humidity")), ("14 km/h, west", "2.4 mm", "81%"));
        assert_eq!((fact("sunrise"), fact("pressure"), fact("sunset")), ("08:14", "1012 hPa", "16:47"));
        assert_eq!((r.hours.len(), r.hours[0], r.hours[23]), (24, 2.1, 4.4), "from the next full hour on");
        assert_eq!((r.rain[0], r.rain[1]), (0.21, 0.0), "no chance given is none");
        assert_eq!(r.labels, ["21", "03", "09", "15"]);
        let days: Vec<_> = r.days.iter().map(|d| (d.name.as_str(), d.icon, d.max, d.min)).collect();
        assert_eq!(days, [("tue", Icon::Sun, 7, 1), ("wed", Icon::Rain, 6, 3), ("thu", Icon::Bolt, 5, 2), ("fri", Icon::Cloud, 3, -2)]);
        assert_eq!(Report::read(&answer("2026-12-28T21:00"), 0).unwrap().labels[0], "22", "this hour is now");
        assert_eq!(Report::read(&answer("2026-12-28T23:15"), 0).unwrap().labels[0], "00");
    }

    #[test]
    fn half_an_answer_is_none() {
        let whole = answer("2026-12-28T20:45");
        for bad in [
            whole.replace("pressure_msl", "x"),
            whole.replace("precipitation_sum", "x"),
            whole.replace("2026-12-28T20:45", "now"),
            whole.replace("2026-12-28T20:45", "ééééééééééé"),
            // Too few hours, then too few days.
            answer("2027-01-02T05:00"),
            answer("2026-12-31T05:00"),
            "{\"error\":true}".into(),
            whole[..400].into(),
            String::new(),
        ] {
            assert_eq!(Report::read(&bad, 0), None, "{}", &bad[..bad.len().min(80)]);
        }
    }

    #[test]
    fn the_moon_is_there_at_night_and_a_wind_has_a_name() {
        assert_eq!((sky(0, true).1, sky(1, false).1, sky(2, false).1), (Icon::Sun, Icon::Moon, Icon::Cloud));
        assert_eq!([0.0, 22.0, 23.0, 200.0, 337.0, 338.0, 360.0].map(wind), ["north", "north", "north east", "south", "north west", "north", "north"]);
    }

    /// The design's invented day, against what its prototype draws of it
    /// (`hours` in `10-bar-parts.js`, run by hand): the first column of dots
    /// and how many there are of each kind.
    #[test]
    fn the_graph_is_the_prototypes() {
        let mut r = report();
        r.hours = [5, 5, 4, 4, 3, 3, 2, 2, 2, 1, 1, 2, 3, 5, 6, 7, 7, 7, 6, 5, 4, 4, 3, 3].map(|v| v as f32).to_vec();
        r.rain = vec![0.1, 0.1, 0.2, 0.4, 0.6, 0.7, 0.6, 0.4, 0.2, 0.1, 0., 0., 0., 0., 0., 0.1, 0.1, 0.2, 0.3, 0.3, 0.2, 0.1, 0.1, 0.];
        let dots = r.graph();
        let rows = |mark, i: usize| -> Vec<f32> { dots.iter().filter(|d| d.mark == mark && d.x == (i as f32 + 0.5) * PITCH).map(|d| d.y).collect() };
        let line: Vec<usize> = (0..48).map(|i| rows(Mark::Degrees, i).len()).collect();
        assert_eq!(PROTOTYPE.0, line[..]);
        let rain: Vec<usize> = (0..48).map(|i| rows(Mark::Rain, i).len()).collect();
        assert_eq!(PROTOTYPE.1, rain[..]);
        assert_eq!((rows(Mark::Degrees, 0), rows(Mark::Rain, 0)), (vec![31.5], vec![130.5]));
        assert_eq!(dots.len(), 308);
        r.hours = vec![3.0; 24];
        assert!(r.graph().iter().all(|d| d.y.is_finite()), "a day without a change");
    }
    const PROTOTYPE: ([usize; 48], [usize; 48]) = (
        [1, 1, 1, 1, 2, 1, 1, 1, 2, 1, 1, 1, 2, 1, 1, 1, 1, 1, 2, 1, 1, 1, 2, 1, 2, 1, 2, 1, 2, 1, 2, 1, 1, 1, 1, 1, 2, 1, 2, 1, 2, 1, 1, 1, 2, 1, 1, 1],
        [1, 1, 1, 1, 1, 1, 2, 2, 3, 3, 3, 3, 3, 3, 2, 2, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 2, 2, 1, 1, 1, 1, 1, 1, 0, 0, 0],
    );

    struct Web(Mutex<Vec<String>>, Result<String, String>);

    impl Runner for Web {
        fn run(&self, argv: &[&str]) -> Result<String, RunError> {
            self.0.lock().unwrap().push(argv.join(" "));
            self.1.clone().map_err(|why| RunError { command: "curl".into(), why })
        }

        fn start(&self, _: &[&str]) -> Result<(), RunError> {
            unreachable!()
        }
    }

    #[test]
    fn a_server_is_asked_about_a_rounded_place_and_the_answer_is_kept() {
        let dir = std::env::temp_dir().join(format!("hyprshell-weather-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join("weather.json");
        let web = Web(Mutex::default(), Ok(answer("2026-12-28T20:45")));
        let home = at("http://127.0.0.1:9/");
        let report = ask(&web, &home, Some(&file)).unwrap();
        let asked = web.0.lock().unwrap().remove(0);
        assert!(asked.contains("--url http://127.0.0.1:9/v1/forecast?latitude=12.35&longitude=-98.77&timezone=auto"), "{asked}");
        assert!(!asked.contains("home") && !asked.contains("--location"), "{asked}");
        assert_eq!(load(&file, &home), Some(report.clone()));
        assert_eq!(load(&file, &Weather { place: "work".into(), ..home.clone() }), Some(report), "the name is only a name");
        assert_eq!(load(&file, &Weather { at: [1.0, 1.0], ..home.clone() }), None);
        // What fails or makes no sense does not take the last one's place.
        for bad in [Err("404".into()), Ok("ok".into())] {
            assert_eq!(ask(&Web(Mutex::default(), bad), &home, Some(&file)), None);
        }
        assert!(load(&file, &home).is_some());
        std::fs::write(&file, "{").unwrap();
        assert_eq!(load(&file, &home), None);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(load(&file, &home), None);
    }
}
