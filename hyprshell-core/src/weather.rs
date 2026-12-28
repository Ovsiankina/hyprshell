//! The temperature outside, for the bar's cell: one line of text from a
//! server that speaks wttr.in's format. Off until the config names a place,
//! and then the place goes to that server and nowhere else.
//!
//! When to ask is [`State::weather_due`](crate::state::State::weather_due);
//! nothing here keeps time.

use crate::config::Weather;
use std::io::Read;
use std::time::Duration;

/// From one question to the next, whether it was answered or not.
pub const EVERY: Duration = Duration::from_secs(30 * 60);
/// Seconds.
const TIMEOUT: u64 = 10;
/// An answer is a few bytes; more than this is not one.
const MOST: u64 = 256;

/// `+5°C` as the cell writes it, `5 °C`. `None` for anything that is not a
/// temperature: an error page, or a place the server does not know.
fn temperature(answer: &str) -> Option<String> {
    let (number, unit) = answer.trim().split_once('°')?;
    let degrees: i32 = number.trim().parse().ok()?;
    matches!(unit, "C" | "F").then(|| format!("{degrees} °{unit}"))
}

/// Where to ask for a place.
fn address(weather: &Weather) -> String {
    let mut to = weather.url.trim_end_matches('/').to_string() + "/";
    for byte in weather.place.trim().bytes() {
        match byte {
            // `+` and `,` as they are: wttr.in reads `new+york` and `48.8,2.3`.
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'+' | b',' => to.push(byte.into()),
            _ => to += &format!("%{byte:02X}"),
        }
    }
    // `%25` is a `%`: the format is `%t`, the temperature alone.
    to + "?format=%25t"
}

/// Ask once. Blocking, up to ten seconds.
// shortcut: no tls, so the place can be read on its way; turn on minreq's
// `https-rustls` when that matters or a server answers https only.
pub fn ask(weather: &Weather) -> Option<String> {
    let reply = minreq::get(address(weather)).with_timeout(TIMEOUT).with_follow_redirects(false).send_lazy();
    let reply = reply.map_err(|e| tracing::warn!("weather: {e}")).ok()?;
    let status = reply.status_code;
    let bytes: Vec<u8> = reply.take(MOST).bytes().map_while(Result::ok).collect();
    let found = (status == 200).then(|| temperature(&String::from_utf8_lossy(&bytes))).flatten();
    if found.is_none() {
        tracing::warn!("weather: no temperature in the answer (status {status})");
    }
    found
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
        assert_eq!(address(&at("http://h", "bern")), "http://h/bern?format=%25t");
        assert_eq!(address(&at("http://h/", " new york ")), "http://h/new%20york?format=%25t");
        assert_eq!(address(&at("http://h", "a/b?c#d&é")), "http://h/a%2Fb%3Fc%23d%26%C3%A9?format=%25t");
        assert_eq!(address(&at("http://h", "48.8,2.3")), "http://h/48.8,2.3?format=%25t");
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
}
