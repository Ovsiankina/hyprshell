//! The temperature outside, for the bar's cell: one line of text from a
//! server that speaks wttr.in's format. Off until the config names a place,
//! and then the place goes to that server and nowhere else.
//!
//! When to ask is [`State::weather_due`](crate::state::State::weather_due);
//! nothing here keeps time.

use crate::config::Weather;
use serde::Deserialize;
use std::collections::HashMap;
use std::io::Read;
use std::time::Duration;

/// From one question to the next, whether it was answered or not.
pub const EVERY: Duration = Duration::from_secs(30 * 60);
/// Seconds.
const TIMEOUT: u64 = 10;
/// An answer is a few bytes; more than this is not one.
const MOST: u64 = 256;
/// The longer one is about 50 kB.
const MOST_MORE: u64 = 512 * 1024;

/// `+5°C` as the cell writes it, `5 °C`. `None` for anything that is not a
/// temperature: an error page, or a place the server does not know.
fn temperature(answer: &str) -> Option<String> {
    let (number, unit) = answer.trim().split_once('°')?;
    let degrees: i32 = number.trim().parse().ok()?;
    matches!(unit, "C" | "F").then(|| format!("{degrees} °{unit}"))
}

/// Something shows [`More`]. Nothing does until its popup is designed, and
/// until then it is not asked for.
pub fn more_shown() -> bool {
    false
}

/// What Quickshell's popup says, in the metric units it uses.
#[derive(Clone, PartialEq, Debug)]
pub struct More {
    /// As the server names the place, so in any case.
    pub place: String,
    pub degrees: i32,
    pub feels_like: i32,
    pub uv: u32,
    /// Percent.
    pub humidity: u32,
    /// `WSW`.
    pub wind_from: String,
    pub wind_kmh: u32,
    pub rain_mm: f32,
    pub visibility_km: u32,
    pub pressure_hpa: u32,
    /// `08:14`.
    pub sunrise: String,
    pub sunset: String,
    /// Of the World Weather Online table: 113 is clear.
    pub code: u32,
    /// When it was asked, `11:39`.
    pub asked: String,
}

/// wttr.in's `j1`, the parts used. Every number is text.
#[derive(Deserialize)]
struct Answer {
    current_condition: Vec<HashMap<String, serde_json::Value>>,
    nearest_area: Vec<Area>,
    weather: Vec<Day>,
}

#[derive(Deserialize)]
struct Area {
    #[serde(rename = "areaName")]
    name: Vec<Named>,
}

#[derive(Deserialize)]
struct Named {
    value: String,
}

#[derive(Deserialize)]
struct Day {
    astronomy: Vec<Sun>,
}

#[derive(Deserialize)]
struct Sun {
    sunrise: String,
    sunset: String,
}

impl More {
    /// `None` when a part is missing: half an answer is none.
    fn of(answer: &str, asked: String) -> Option<More> {
        let answer: Answer = serde_json::from_str(answer).ok()?;
        let now = answer.current_condition.first()?;
        let text = |key: &str| now.get(key)?.as_str();
        fn number<T: std::str::FromStr>(text: Option<&str>) -> Option<T> {
            text?.trim().parse().ok()
        }
        let sun = answer.weather.first()?.astronomy.first()?;
        // `08:14 AM`, or words where the sun does not rise.
        let time = |t: &str| chrono::NaiveTime::parse_from_str(t, "%I:%M %p").map_or(t.to_lowercase(), |t| t.format("%H:%M").to_string());
        Some(More {
            place: answer.nearest_area.first()?.name.first()?.value.clone(),
            degrees: number(text("temp_C"))?,
            feels_like: number(text("FeelsLikeC"))?,
            uv: number(text("uvIndex"))?,
            humidity: number(text("humidity"))?,
            wind_from: text("winddir16Point")?.to_string(),
            wind_kmh: number(text("windspeedKmph"))?,
            rain_mm: number(text("precipMM"))?,
            visibility_km: number(text("visibility"))?,
            pressure_hpa: number(text("pressure"))?,
            sunrise: time(&sun.sunrise),
            sunset: time(&sun.sunset),
            code: number(text("weatherCode"))?,
            asked,
        })
    }
}

/// Where to ask for a place.
fn address(weather: &Weather, format: &str) -> String {
    let mut to = weather.url.trim_end_matches('/').to_string() + "/";
    for byte in weather.place.trim().bytes() {
        match byte {
            // `+` and `,` as they are: wttr.in reads `new+york` and `48.8,2.3`.
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'+' | b',' => to.push(byte.into()),
            _ => to += &format!("%{byte:02X}"),
        }
    }
    to + "?format=" + format
}

/// Ask once. Blocking, up to ten seconds.
pub fn ask(weather: &Weather) -> Option<String> {
    // `%25` is a `%`: the format is `%t`, the temperature alone.
    let found = get(address(weather, "%25t"), MOST).as_deref().and_then(temperature);
    if found.is_none() {
        tracing::warn!("weather: no temperature in the answer");
    }
    found
}

/// Ask for the rest. Blocking, up to ten seconds.
pub fn ask_more(weather: &Weather) -> Option<More> {
    let found = get(address(weather, "j1"), MOST_MORE).and_then(|a| More::of(&a, chrono::Local::now().format("%H:%M").to_string()));
    if found.is_none() {
        tracing::warn!("weather: the longer answer is not what it should be");
    }
    found
}

// shortcut: no tls, so the place can be read on its way; turn on minreq's
// `https-rustls` when that matters or a server answers https only.
fn get(address: String, most: u64) -> Option<String> {
    let reply = minreq::get(address).with_timeout(TIMEOUT).with_follow_redirects(false).send_lazy();
    let reply = reply.map_err(|e| tracing::warn!("weather: {e}")).ok()?;
    if reply.status_code != 200 {
        tracing::warn!("weather: status {}", reply.status_code);
        return None;
    }
    let bytes: Vec<u8> = reply.take(most).bytes().map_while(Result::ok).collect();
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;

    fn at(url: &str, place: &str) -> Weather {
        Weather { url: url.into(), place: place.into() }
    }

    #[test]
    fn a_temperature_is_written_as_in_the_design() {
        for (answer, cell) in [("+5°C", "5 °C"), ("-3°C\n", "-3 °C"), ("+0°C", "0 °C"), ("-0°C", "0 °C"), ("+41°F", "41 °F")] {
            assert_eq!(temperature(answer).as_deref(), Some(cell));
        }
    }

    #[test]
    fn anything_else_is_no_temperature() {
        for answer in ["", "°C", "+5", "warm°C", "+5°Celsius", "Unknown location; please try ~46.5,6.6", "<html>5°C</html>"] {
            assert_eq!(temperature(answer), None, "{answer}");
        }
    }

    #[test]
    fn the_place_cannot_leave_its_part_of_the_address() {
        assert_eq!(address(&at("http://h", "bern"), "%25t"), "http://h/bern?format=%25t");
        assert_eq!(address(&at("http://h/", " new york "), "%25t"), "http://h/new%20york?format=%25t");
        assert_eq!(address(&at("http://h", "a/b?c#d&é"), "%25t"), "http://h/a%2Fb%3Fc%23d%26%C3%A9?format=%25t");
        assert_eq!(address(&at("http://h", "48.8,2.3"), "%25t"), "http://h/48.8,2.3?format=%25t");
    }

    /// Answers one request on a loopback port of the test's own.
    fn serve(reply: String) -> (String, std::thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(socket.try_clone().unwrap());
            let (mut first, mut line) = (String::new(), String::new());
            reader.read_line(&mut first).unwrap();
            while line != "\r\n" {
                line.clear();
                assert_ne!(reader.read_line(&mut line).unwrap(), 0);
            }
            // The client may hang up before a long answer ends.
            let _ = socket.write_all(reply.as_bytes());
            first
        });
        (url, server)
    }

    fn reply(status: &str, body: &str) -> String {
        format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\n\r\n{body}", body.len())
    }

    #[test]
    fn a_server_is_asked_for_the_temperature_of_the_place() {
        let (url, server) = serve(reply("200 OK", "+5°C"));
        assert_eq!(ask(&at(&url, "bern")).as_deref(), Some("5 °C"));
        assert_eq!(server.join().unwrap(), "GET /bern?format=%25t HTTP/1.1\r\n");
    }

    #[test]
    fn no_usable_answer_is_none() {
        for answer in [
            reply("404 Not Found", "+5°C"),
            reply("200 OK", "Unknown location"),
            reply("200 OK", &"x".repeat(100_000)),
            // Not followed: the place goes to the configured server only.
            "HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:1/\r\nContent-Length: 0\r\n\r\n".into(),
        ] {
            let (url, _server) = serve(answer);
            assert_eq!(ask(&at(&url, "bern")), None);
        }
        let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        assert_eq!(ask(&at(&format!("http://127.0.0.1:{port}"), "bern")), None);
    }

    /// The shape of wttr.in's answer, with values of its own.
    const J1: &str = r#"{"current_condition":[{"FeelsLikeC":"-3","FeelsLikeF":"27","humidity":"81","precipMM":"0.4","pressure":"1021","temp_C":"1","temp_F":"34","uvIndex":"1","visibility":"10","weatherCode":"116","weatherDesc":[{"value":"Partly cloudy"}],"winddir16Point":"WSW","windspeedKmph":"14"}],"nearest_area":[{"areaName":[{"value":"Bern"}]}],"request":[],"weather":[{"astronomy":[{"moonrise":"No moonrise","sunrise":"08:14 AM","sunset":"04:48 PM"}],"date":"2026-12-28","hourly":[]}]}"#;

    #[test]
    fn the_longer_answer_is_read_from_its_parts() {
        let (url, server) = serve(reply("200 OK", J1));
        let more = ask_more(&at(&url, "bern")).unwrap();
        assert_eq!(server.join().unwrap(), "GET /bern?format=j1 HTTP/1.1\r\n");
        assert_eq!((more.place.as_str(), more.degrees, more.feels_like, more.uv, more.humidity), ("Bern", 1, -3, 1, 81));
        assert_eq!((more.wind_from.as_str(), more.wind_kmh, more.rain_mm, more.visibility_km, more.pressure_hpa), ("WSW", 14, 0.4, 10, 1021));
        assert_eq!((more.sunrise.as_str(), more.sunset.as_str(), more.code), ("08:14", "16:48", 116));
    }

    #[test]
    fn half_a_longer_answer_is_none() {
        for answer in [J1.replace("temp_C", "x"), J1.replace("\"81\"", "\"wet\""), J1.replace("areaName", "x"), "{}".into(), J1[..200].into()] {
            assert_eq!(More::of(&answer, String::new()), None);
        }
        assert_eq!(More::of(&J1.replace("08:14 AM", "No sunrise"), String::new()).unwrap().sunrise, "no sunrise");
    }
}
