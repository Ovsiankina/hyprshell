//! What other programs send, made safe to draw: plain text on one line, of a
//! known length, and never a remote image.

use super::Icon;

/// The tags the notification spec allows in a body, and three that programs
/// send anyway. Anything else in angle brackets is text.
const TAGS: [&str; 8] = ["b", "i", "u", "a", "img", "br", "p", "span"];

/// `raw` without markup, entities decoded, whitespace collapsed, at most
/// `max` characters with `…` as the last one when it was cut.
pub fn text(raw: &str, max: usize) -> String {
    let (mut out, mut count, mut space) = (String::new(), 0, false);
    let mut rest = raw;
    while let Some(first) = rest.chars().next() {
        if let Some((len, breaks)) = tag(rest) {
            rest = &rest[len..];
            space |= breaks;
            continue;
        }
        let (c, len) = entity(rest).unwrap_or((first, first.len_utf8()));
        rest = &rest[len..];
        if c.is_whitespace() {
            space = true;
            continue;
        }
        // Direction overrides can make a text read as something else.
        if c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}') {
            continue;
        }
        if space && !out.is_empty() {
            out.push(' ');
            count += 1;
        }
        space = false;
        out.push(c);
        count += 1;
        if count > max {
            let cut: String = out.chars().take(max.saturating_sub(1)).collect();
            return format!("{}…", cut.trim_end());
        }
    }
    out
}

/// The length of the tag `s` starts with, and whether it separates words.
fn tag(s: &str) -> Option<(usize, bool)> {
    let inner = s.strip_prefix('<')?;
    let inner = inner.strip_prefix('/').unwrap_or(inner);
    let end = inner.find(|c: char| !c.is_ascii_alphanumeric())?;
    let name = TAGS.into_iter().find(|t| t.eq_ignore_ascii_case(&inner[..end]))?;
    if !inner[end..].starts_with(|c: char| c == '>' || c == '/' || c.is_whitespace()) {
        return None;
    }
    // Bounded, so a body full of `<b ` cannot make this quadratic.
    let close = s.bytes().take(4096).position(|b| b == b'>')?;
    Some((close + 1, matches!(name, "br" | "p")))
}

/// The character of the entity `s` starts with, and the entity's length.
fn entity(s: &str) -> Option<(char, usize)> {
    let end = s.strip_prefix('&')?.bytes().take(10).position(|b| b == b';')? + 1;
    let c = match &s[1..end] {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => ' ',
        name => {
            let digits = name.strip_prefix('#')?;
            let code = match digits.strip_prefix(['x', 'X']) {
                Some(hex) => u32::from_str_radix(hex, 16),
                None => digits.parse(),
            };
            char::from_u32(code.ok()?)?
        }
    };
    Some((c, end + 1))
}

/// An icon name or an absolute local path; everything else is dropped.
pub fn icon(raw: &str) -> Option<Icon> {
    let path = raw.strip_prefix("file://").unwrap_or(raw);
    if path.starts_with('/') {
        // shortcut: a file:// uri with %20 in it is kept as written and will
        // not open, decode it once a view draws icons.
        return (path.len() < 4096 && !path.contains('\0')).then(|| Icon::Path(path.into()));
    }
    let name = |c: char| c.is_ascii_alphanumeric() || "._-+".contains(c);
    (raw.starts_with(|c: char| c.is_ascii_alphanumeric()) && raw.len() < 256 && raw.chars().all(name))
        .then(|| Icon::Name(raw.into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markup_goes_and_its_text_stays() {
        assert_eq!(text("<b>new</b> <i>mail</i> from <a href=\"https://x.test/?a=1\">ann</a>", 99), "new mail from ann");
        assert_eq!(text("<IMG src=\"http://x.test/t.png\" alt=\"t\"/>photo", 99), "photo");
        assert_eq!(text("one<br/>two<p>three</p>", 99), "one two three");
    }

    #[test]
    fn what_only_looks_like_markup_stays() {
        assert_eq!(text("a < b and <c> > d", 99), "a < b and <c> > d");
        assert_eq!(text("i <3 you, <bold", 99), "i <3 you, <bold");
        assert_eq!(text("cut off <b", 99), "cut off <b");
    }

    #[test]
    fn entities_are_decoded_once() {
        assert_eq!(text("a &amp; b &lt;b&gt; &quot;c&quot; &apos;d&#39; &#xe9;", 99), "a & b <b> \"c\" 'd' \u{e9}");
        assert_eq!(text("&amp;lt;", 99), "&lt;");
        assert_eq!(text("AT&T &nope; &#xD800; &", 99), "AT&T &nope; &#xD800; &");
    }

    #[test]
    fn whitespace_collapses_and_control_characters_go() {
        assert_eq!(text("  a\n\n\tb \u{a0} c  ", 99), "a b c");
        assert_eq!(text("a\u{1b}[31mb\u{0}\u{202e}c", 99), "a[31mbc");
        assert_eq!(text("a&#10;&#0;b", 99), "a b");
        assert_eq!(text(" <b> </b> ", 99), "");
    }

    #[test]
    fn long_text_is_cut_with_a_mark() {
        assert_eq!(text("abcdef", 6), "abcdef");
        assert_eq!(text("abcdefg", 6), "abcde…");
        assert_eq!(text("éééé", 3), "éé…");
        assert_eq!(text("abc def", 5), "abc…");
        assert_eq!(text(&"<".repeat(1_000_000), 10).chars().count(), 10);
    }

    #[test]
    fn an_icon_is_a_name_or_a_local_file() {
        assert_eq!(icon("firefox"), Some(Icon::Name("firefox".into())));
        assert_eq!(icon("org.kde.dolphin-2"), Some(Icon::Name("org.kde.dolphin-2".into())));
        assert_eq!(icon("/usr/share/x.png"), Some(Icon::Path("/usr/share/x.png".into())));
        assert_eq!(icon("file:///tmp/a.png"), Some(Icon::Path("/tmp/a.png".into())));
    }

    #[test]
    fn a_remote_or_odd_icon_is_dropped() {
        for bad in ["", "https://x.test/a.png", "file://host/a.png", "data:image/png;base64,AA", "../a.png", "smb://h/a"] {
            assert_eq!(icon(bad), None, "{bad}");
        }
        assert_eq!(icon(&format!("/{}", "a".repeat(5000))), None);
    }
}
