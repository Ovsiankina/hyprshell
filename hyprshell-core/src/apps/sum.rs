//! Sums typed into run: `12*(3+4.5)`, and what only qalc can do:
//! `10 cm to inch`, `=sqrt(2)`.

use crate::control::Runner;

/// The value of `text` when it is a sum: numbers joined by `+ - * / ^`, with
/// parentheses, decimals and a leading minus. A lone number is not a sum, and
/// neither is anything that does not come out finite. Rounded to 12
/// significant digits, so `0.1+0.2` is `0.3`; show it with `to_string`.
pub fn sum(text: &str) -> Option<f64> {
    // The parser recurses on `(` and `-`; nobody types a sum this long.
    if text.len() > 256 {
        return None;
    }
    let mut p = Parser { text: text.trim().as_bytes(), at: 0, binary: false };
    let value = p.sum()?;
    if p.at != p.text.len() || !p.binary || !value.is_finite() {
        return None;
    }
    // `+ 0.0` turns a negative zero into zero.
    format!("{value:.11e}").parse::<f64>().ok().map(|rounded| rounded + 0.0)
}

/// Names of qalc's functions that run a program, touch a file or keep
/// something. It would do so while the line is still being typed.
const REACH_OUT: [&str; 7] = ["command", "export", "load", "message", "plot", "register", "save"];

/// What to ask qalc for this line: what follows `=`, or a line that starts
/// like a number. Nothing for a sum that [`sum`] can do.
pub fn question(line: &str) -> Option<&str> {
    let line = line.trim();
    let text = match line.strip_prefix('=') {
        Some(rest) => rest.trim(),
        None => Some(line).filter(|l| l.trim_start_matches(['(', '-', '.']).starts_with(|c: char| c.is_ascii_digit()))?,
    };
    let lower = text.to_lowercase();
    let asks = !text.is_empty() && text.len() <= 256 && sum(text).is_none() && !REACH_OUT.iter().any(|name| lower.contains(name));
    asks.then_some(text)
}

/// What qalc makes of it: units, currencies, functions. `None` when it does
/// not know a word of it, or only says it again. Blocking.
pub fn qalc(runner: &dyn Runner, text: &str) -> Option<String> {
    // It gives up by itself after a second. The rates of currencies are those
    // it has: it only fetches new ones when its own config says so.
    let said = runner.run(&["qalc", "-t", "-m", "1000", "--", text]).map_err(|e| tracing::debug!("qalc: {}", e.why)).ok()?;
    // Its minus is one that no program reads.
    let said = said.trim().replace('\u{2212}', "-");
    let bare = |s: &str| s.split_whitespace().collect::<String>();
    // shortcut: a result that does not fit in run's row is left out; shorten
    // it once the row has a way to say so.
    (!said.is_empty() && !said.contains('\n') && said.chars().count() <= 60 && bare(&said) != bare(text)).then_some(said)
}

struct Parser<'a> {
    text: &'a [u8],
    at: usize,
    /// Saw an operation between two values.
    binary: bool,
}

impl Parser<'_> {
    fn eat(&mut self, c: u8) -> bool {
        let rest = &self.text[self.at..];
        let blanks = rest.iter().take_while(|b| b.is_ascii_whitespace()).count();
        let found = rest.get(blanks) == Some(&c);
        if found {
            self.at += blanks + 1;
        }
        found
    }

    fn sum(&mut self) -> Option<f64> {
        let mut a = self.product()?;
        loop {
            if self.eat(b'+') {
                a += self.product()?;
            } else if self.eat(b'-') {
                a -= self.product()?;
            } else {
                return Some(a);
            }
            self.binary = true;
        }
    }

    fn product(&mut self) -> Option<f64> {
        let mut a = self.signed()?;
        loop {
            if self.eat(b'*') {
                a *= self.signed()?;
            } else if self.eat(b'/') {
                a /= self.signed()?;
            } else {
                return Some(a);
            }
            self.binary = true;
        }
    }

    /// `-2^2` is `-(2^2)`, and `2^-1` works because the exponent is signed.
    fn signed(&mut self) -> Option<f64> {
        if self.eat(b'-') {
            return Some(-self.signed()?);
        }
        let a = self.atom()?;
        if !self.eat(b'^') {
            return Some(a);
        }
        self.binary = true;
        Some(a.powf(self.signed()?))
    }

    fn atom(&mut self) -> Option<f64> {
        if self.eat(b'(') {
            let inner = self.sum()?;
            return self.eat(b')').then_some(inner);
        }
        // `eat` left the blanks in front of a number where they were.
        let rest = &self.text[self.at..];
        let start = rest.iter().take_while(|b| b.is_ascii_whitespace()).count();
        let len = rest[start..].iter().take_while(|b| b.is_ascii_digit() || **b == b'.').count();
        self.at += start + len;
        std::str::from_utf8(&rest[start..start + len]).ok()?.parse().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::control::RunError;

    #[test]
    fn qalc_is_asked_for_what_the_sums_here_cannot_do() {
        assert_eq!(question(" 10 cm to inch "), Some("10 cm to inch"));
        assert_eq!(question("= sqrt(2)"), Some("sqrt(2)"));
        assert_eq!(question("-5 cm to inch"), Some("-5 cm to inch"));
        assert_eq!(question("(2 m)^2"), Some("(2 m)^2"));
        for line in ["", "=", "2+3", "=2+3", "sqrt(2)", "kitty", "?5 usd", "=Command(touch, x)", "2 + export(1, x)"] {
            assert_eq!(question(line), None, "{line}");
        }
    }

    struct Fake(Option<&'static str>);

    impl Runner for Fake {
        fn run(&self, argv: &[&str]) -> Result<String, RunError> {
            assert_eq!(argv[..5], ["qalc", "-t", "-m", "1000", "--"], "a line that starts with - is no option");
            self.0.map(String::from).ok_or(RunError { command: "qalc".into(), why: "exit status: 1".into() })
        }
        fn start(&self, _: &[&str]) -> Result<(), RunError> {
            unreachable!()
        }
    }

    #[test]
    fn what_qalc_says_is_taken_when_it_says_something() {
        let ask = |text: &str, said| qalc(&Fake(said), text);
        assert_eq!(ask("10 cm to inch", Some("3.937007874 in\n")).as_deref(), Some("3.937007874 in"));
        assert_eq!(ask("-5 cm to inch", Some("\u{2212}1.968503937 in\n")).as_deref(), Some("-1.968503937 in"));
        assert_eq!(ask("3kg", Some("3 kg\n")), None, "it says it again");
        assert_eq!(ask("7up", None), None, "it does not know the word");
        assert_eq!(ask("1", Some("")), None);
    }


    #[test]
    fn the_sum_of_the_spec() {
        assert_eq!(sum("12*(3+4.5)"), Some(90.0));
    }

    #[test]
    fn the_four_operations_bind_as_in_school() {
        assert_eq!(sum("2+3*4"), Some(14.0));
        assert_eq!(sum("(2+3)*4"), Some(20.0));
        assert_eq!(sum("10-4-3"), Some(3.0));
        assert_eq!(sum("8/4/2"), Some(1.0));
        assert_eq!(sum("10/4"), Some(2.5));
    }

    #[test]
    fn power_binds_tightest_and_to_the_right() {
        assert_eq!(sum("2^3^2"), Some(512.0));
        assert_eq!(sum("2*3^2"), Some(18.0));
        assert_eq!(sum("-2^2"), Some(-4.0));
        assert_eq!(sum("2^-1"), Some(0.5));
        assert_eq!(sum("(-2)^2"), Some(4.0));
    }

    #[test]
    fn minus_in_front_of_anything() {
        assert_eq!(sum("2*-3"), Some(-6.0));
        assert_eq!(sum("-(1+2)"), Some(-3.0));
        assert_eq!(sum("3--2"), Some(5.0));
    }

    #[test]
    fn decimals_and_blanks() {
        assert_eq!(sum(" 1.5 + .5 "), Some(2.0));
        assert_eq!(sum("( 1 + 2 ) * 3"), Some(9.0));
    }

    #[test]
    fn the_result_is_rounded_to_twelve_digits() {
        assert_eq!(sum("0.1+0.2").map(|r| r.to_string()).as_deref(), Some("0.3"));
        assert_eq!(sum("1/3").map(|r| r.to_string()).as_deref(), Some("0.333333333333"));
        assert_eq!(sum("12*(3+4.5)").map(|r| r.to_string()).as_deref(), Some("90"));
        assert_eq!(sum("0*-1").map(|r| r.to_string()).as_deref(), Some("0"));
    }

    #[test]
    fn a_lone_number_is_not_a_sum() {
        for text in ["12", "-5", "(3)", "4.5", "--1", ""] {
            assert_eq!(sum(text), None, "{text:?}");
        }
    }

    #[test]
    fn anything_else_is_not_a_sum() {
        for text in [
            "kitty", "1+", "+1", "1++2", "*2", "2(3)", "(1+2", "1+2)", "()", "1.2.3+1", "1 2+3", "7%2", "1e3+1", "2**3", "1+a", "1+.", "½+1",
        ] {
            assert_eq!(sum(text), None, "{text:?}");
        }
    }

    #[test]
    fn what_has_no_finite_value_is_not_a_sum() {
        assert_eq!(sum("1/0"), None);
        assert_eq!(sum("0/0"), None);
        assert_eq!(sum("(-8)^0.5"), None);
        assert_eq!(sum("10^400"), None);
    }

    #[test]
    fn a_very_long_text_is_not_tried() {
        assert_eq!(sum(&format!("{}1+1", "(".repeat(100_000))), None);
        assert_eq!(sum(&format!("{}1+1", "-".repeat(100_000))), None);
    }
}
