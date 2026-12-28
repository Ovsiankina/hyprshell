//! Sums typed into run: `12*(3+4.5)`.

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
