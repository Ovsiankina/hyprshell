//! An answer as blocks: what the panel draws of markdown. The whole text is
//! parsed again for each piece that arrives; a block that did not change
//! comes out equal, so the widget that shows it keeps its shaped text.
//!
//! Html is never rendered: it comes out as the letters it is written in.

use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};

/// A run of letters in one style.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Span {
    pub text: String,
    pub strong: bool,
    pub code: bool,
    /// Where a press on it goes. Only http and https.
    pub link: Option<String>,
}

pub type Line = Vec<Span>;

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Block {
    /// 1 is the largest. Lowercase, as every header.
    Heading(u8, String),
    Text(Line),
    /// `lang` is `text` when the answer names none.
    Code { lang: String, code: String },
    /// With the number of its first item when it counts.
    List { start: Option<u64>, items: Vec<Vec<Block>> },
    Quote(Vec<Block>),
    Table { head: Vec<Line>, rows: Vec<Vec<Line>> },
    Rule,
}

/// Where blocks are collected while their end has not come.
enum Open {
    Blocks(Vec<Block>),
    List(Option<u64>, Vec<Vec<Block>>),
    Table { head: Vec<Line>, rows: Vec<Vec<Line>>, row: Vec<Line> },
}

#[derive(Default)]
struct Inline {
    line: Line,
    strong: u32,
    link: Option<String>,
}

impl Inline {
    fn push(&mut self, text: &str, code: bool) {
        let (strong, link) = (self.strong > 0 && !code, self.link.clone());
        match self.line.last_mut().filter(|s| s.strong == strong && s.code == code && s.link == link && !code) {
            Some(same) => same.text.push_str(text),
            None => self.line.push(Span { text: text.into(), strong, code, link }),
        }
    }

    fn take(&mut self) -> Line {
        std::mem::take(&mut self.line)
    }
}

/// Quotes, lists and items in one another. What lies deeper is shown at this
/// depth: a block is copied, compared, drawn and dropped by recursion.
const DEEP: usize = 16;

pub fn parse(text: &str) -> Vec<Block> {
    let mut open = vec![Open::Blocks(Vec::new())];
    let mut inline = Inline::default();
    let mut code: Option<(String, String)> = None;
    let mut heading = 0;
    // Open ones that lie too deep to be blocks of their own.
    let mut deeper = 0;

    fn add(open: &mut [Open], block: Block) {
        match open.last_mut() {
            Some(Open::Blocks(blocks)) => blocks.push(block),
            // A block where none belongs: it is not lost.
            Some(Open::List(_, items)) => items.push(vec![block]),
            Some(Open::Table { .. }) | None => {}
        }
    }
    // The text of a tight list's item has no paragraph around it.
    fn flush(open: &mut [Open], inline: &mut Inline) {
        if !inline.line.is_empty() {
            add(open, Block::Text(inline.take()));
        }
    }

    for event in Parser::new_ext(text, Options::ENABLE_TABLES) {
        match event {
            Event::Start(Tag::BlockQuote(_) | Tag::List(_) | Tag::Item | Tag::Table(_)) if deeper > 0 || open.len() > DEEP => {
                flush(&mut open, &mut inline);
                deeper += 1;
            }
            Event::End(TagEnd::BlockQuote(_) | TagEnd::List(_) | TagEnd::Item | TagEnd::Table) if deeper > 0 => {
                flush(&mut open, &mut inline);
                deeper -= 1;
            }
            Event::Start(tag) => match tag {
                Tag::Paragraph => flush(&mut open, &mut inline),
                Tag::Heading { level, .. } => {
                    flush(&mut open, &mut inline);
                    heading = level as u8;
                }
                Tag::BlockQuote(_) | Tag::Item => {
                    flush(&mut open, &mut inline);
                    open.push(Open::Blocks(Vec::new()));
                }
                Tag::CodeBlock(kind) => {
                    flush(&mut open, &mut inline);
                    let lang = match &kind {
                        CodeBlockKind::Fenced(info) => info.split_whitespace().next().unwrap_or_default(),
                        CodeBlockKind::Indented => "",
                    };
                    code = Some((if lang.is_empty() { "text".into() } else { lang.to_lowercase() }, String::new()));
                }
                Tag::List(start) => {
                    flush(&mut open, &mut inline);
                    open.push(Open::List(start, Vec::new()));
                }
                Tag::Table(_) => {
                    flush(&mut open, &mut inline);
                    open.push(Open::Table { head: Vec::new(), rows: Vec::new(), row: Vec::new() });
                }
                Tag::Strong => inline.strong += 1,
                Tag::Link { dest_url, .. } => {
                    inline.link = Some(dest_url.to_string()).filter(|url| url.starts_with("http://") || url.starts_with("https://"));
                }
                _ => {}
            },
            Event::End(end) => match end {
                TagEnd::Paragraph => flush(&mut open, &mut inline),
                TagEnd::Heading(_) => {
                    let words: String = inline.take().into_iter().map(|s| s.text).collect();
                    add(&mut open, Block::Heading(heading, words.to_lowercase()));
                }
                TagEnd::BlockQuote(_) => {
                    flush(&mut open, &mut inline);
                    if let Some(Open::Blocks(blocks)) = open.pop() {
                        add(&mut open, Block::Quote(blocks));
                    }
                }
                TagEnd::Item => {
                    flush(&mut open, &mut inline);
                    if let (Some(Open::Blocks(blocks)), Some(Open::List(_, items))) = (open.pop(), open.last_mut()) {
                        items.push(blocks);
                    }
                }
                TagEnd::List(_) => {
                    if let Some(Open::List(start, items)) = open.pop() {
                        add(&mut open, Block::List { start, items });
                    }
                }
                TagEnd::CodeBlock => {
                    if let Some((lang, mut text)) = code.take() {
                        if text.ends_with('\n') {
                            text.pop();
                        }
                        add(&mut open, Block::Code { lang, code: text });
                    }
                }
                TagEnd::TableCell => match open.last_mut() {
                    Some(Open::Table { row, .. }) => row.push(inline.take()),
                    _ => flush(&mut open, &mut inline),
                },
                TagEnd::TableHead => {
                    if let Some(Open::Table { head, row, .. }) = open.last_mut() {
                        *head = std::mem::take(row);
                    }
                }
                TagEnd::TableRow => {
                    if let Some(Open::Table { rows, row, .. }) = open.last_mut() {
                        rows.push(std::mem::take(row));
                    }
                }
                TagEnd::Table => {
                    if let Some(Open::Table { head, rows, .. }) = open.pop() {
                        add(&mut open, Block::Table { head, rows });
                    }
                }
                TagEnd::Strong => inline.strong = inline.strong.saturating_sub(1),
                TagEnd::Link => inline.link = None,
                _ => {}
            },
            Event::Text(text) => match &mut code {
                Some((_, all)) => all.push_str(&text),
                None => inline.push(&text, false),
            },
            Event::Code(text) => inline.push(&text, true),
            // As it is written, never as what it means.
            Event::Html(text) | Event::InlineHtml(text) => inline.push(&text, false),
            Event::SoftBreak => inline.push(" ", false),
            Event::HardBreak => inline.push("\n", false),
            Event::Rule => {
                flush(&mut open, &mut inline);
                add(&mut open, Block::Rule);
            }
            _ => {}
        }
    }
    flush(&mut open, &mut inline);
    match open.into_iter().next() {
        Some(Open::Blocks(blocks)) => blocks,
        _ => Vec::new(),
    }
}

/// A text that markdown would read into, as its plain letters, to stand
/// inside a line.
pub fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\n' | '\r' => out.push(' '),
            '\\' | '*' | '_' | '`' | '[' | ']' | '<' | '>' | '#' | '|' | '~' | '&' => out.extend(['\\', c]),
            c => out.push(c),
        }
    }
    out
}

/// What somebody typed: code between two backticks, and nothing else of
/// markdown.
pub fn typed(text: &str) -> Line {
    let mut inline = Inline::default();
    let mut rest = text;
    while let Some(at) = rest.find('`') {
        let after = rest[at..].trim_start_matches('`');
        let ticks = rest.len() - at - after.len();
        let code = after.split(['`', '\n']).next().unwrap_or_default();
        let closed = ticks == 1 && !code.trim().is_empty() && after[code.len()..].starts_with('`') && !after[code.len()..].starts_with("``");
        inline.push(&rest[..if closed { at } else { at + ticks }], false);
        rest = after;
        if closed {
            inline.push(code, true);
            rest = &after[code.len() + 1..];
        }
    }
    inline.push(rest, false);
    inline.line.retain(|s| !s.text.is_empty());
    inline.line
}

/// A block in this language can be handed to a shell: it gets `run`.
pub fn runs(lang: &str) -> bool {
    matches!(lang, "sh" | "bash" | "zsh" | "fish")
}

/// The four inks of code, and the rest.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ink {
    Plain,
    /// A keyword.
    Word,
    /// A command or a function.
    Name,
    /// A string or a number.
    Text,
    /// A comment.
    Note,
}

const WORDS: [&str; 32] = [
    "use", "fn", "let", "mut", "pub", "if", "else", "for", "while", "match", "return", "struct", "enum", "impl", "mod", "const", "import", "from", "def",
    "class", "function", "var", "in", "do", "done", "then", "fi", "sudo", "bind", "true", "false", "null",
];

/// One line of code in its inks: the prototype's `lights`, for any language.
pub fn lights(line: &str) -> Vec<(Ink, &str)> {
    let mut out: Vec<(Ink, &str)> = Vec::new();
    let bytes = line.as_bytes();
    let word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let mut at = 0;
    let mut plain_from = 0;
    while at < line.len() {
        let rest = &line[at..];
        let b = bytes[at];
        let found = if (b == b'#' && !matches!(bytes.get(at + 1), Some(b'!' | b'[' | b'{'))) || rest.starts_with("//") {
            Some((Ink::Note, rest.len()))
        } else if b == b'"' || b == b'\'' {
            // Only one that closes on this line.
            let mut end = None;
            let mut skip = false;
            for (i, c) in rest.char_indices().skip(1) {
                match c {
                    _ if skip => skip = false,
                    '\\' => skip = true,
                    c if c as u32 == b as u32 => {
                        end = Some(i + 1);
                        break;
                    }
                    _ => {}
                }
            }
            end.map(|end| (Ink::Text, end))
        } else if b.is_ascii_digit() && (at == 0 || !word(bytes[at - 1])) {
            Some((Ink::Text, rest.bytes().take_while(|b| word(*b) || *b == b'.').count()))
        } else if b.is_ascii_alphabetic() || b == b'_' {
            let len = rest.bytes().take_while(|b| word(*b) || *b == b'-').count();
            let next = bytes.get(at + len);
            let first = line[..at].trim().is_empty() && b.is_ascii_lowercase() && next == Some(&b' ');
            let ink = match &rest[..len] {
                name if WORDS.contains(&name) => Ink::Word,
                _ if next == Some(&b'(') || first => Ink::Name,
                _ => Ink::Plain,
            };
            // Plain, but taken whole: its digits are no number.
            Some((ink, len))
        } else {
            None
        };
        match found {
            Some((Ink::Plain, len)) => at += len,
            Some((ink, len)) => {
                if plain_from < at {
                    out.push((Ink::Plain, &line[plain_from..at]));
                }
                out.push((ink, &line[at..at + len]));
                at += len;
                plain_from = at;
            }
            None => at += rest.chars().next().map_or(1, char::len_utf8),
        }
    }
    if plain_from < line.len() {
        out.push((Ink::Plain, &line[plain_from..]));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(text: &str) -> Span {
        Span { text: text.into(), ..Span::default() }
    }

    fn text(words: &str) -> Block {
        Block::Text(vec![plain(words)])
    }

    #[test]
    fn the_answer_of_the_design_comes_out_as_its_blocks() {
        let blocks = parse(
            "one line in `~/.config/hypr/keys.conf`:\n```bash\n# super and v float the window\nbind = SUPER, V, togglefloating\n```\n1. add the line\n2. save the file, hyprland reads it at once\n\n> a floating window keeps its size when you put it back.",
        );
        assert_eq!(
            blocks,
            [
                Block::Text(vec![plain("one line in "), Span { text: "~/.config/hypr/keys.conf".into(), code: true, ..Span::default() }, plain(":")]),
                Block::Code { lang: "bash".into(), code: "# super and v float the window\nbind = SUPER, V, togglefloating".into() },
                Block::List { start: Some(1), items: vec![vec![text("add the line")], vec![text("save the file, hyprland reads it at once")]] },
                Block::Quote(vec![text("a floating window keeps its size when you put it back.")]),
            ]
        );
    }

    #[test]
    fn a_table_grows_row_by_row() {
        let whole = "| part | load |\n|---|---|\n| cpu | **36%** |\n| gpu | 30% |";
        let Block::Table { head, rows } = &parse(whole)[0] else { panic!() };
        assert_eq!(head, &[vec![plain("part")], vec![plain("load")]]);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0][1], [Span { text: "36%".into(), strong: true, ..Span::default() }]);
        // Before its second line it is a line of text, then a table without rows.
        assert!(matches!(parse("| part | load |")[0], Block::Text(_)));
        assert!(matches!(&parse("| part | load |\n|---|---|")[0], Block::Table { rows, .. } if rows.is_empty()));
        let Block::Table { rows, .. } = &parse("| part | load |\n|---|---|\n| cpu | 36% |\n| gp")[0] else { panic!() };
        assert_eq!((rows.len(), rows[1][0].clone()), (2, vec![plain("gp")]));
    }

    #[test]
    fn what_is_still_open_while_it_arrives() {
        // An open code block is code until it closes.
        assert_eq!(parse("so:\n```sh\npacman -Qu"), [text("so:"), Block::Code { lang: "sh".into(), code: "pacman -Qu".into() }]);
        assert_eq!(parse("```\nx\n```"), [Block::Code { lang: "text".into(), code: "x".into() }]);
        // An open ** is plain text.
        assert_eq!(parse("the cpu is at **36"), [text("the cpu is at **36")]);
        assert_eq!(parse("at **36%** now"), [Block::Text(vec![plain("at "), Span { text: "36%".into(), strong: true, ..Span::default() }, plain(" now")])]);
    }

    #[test]
    fn a_block_that_did_not_change_comes_out_equal() {
        let before = parse("first.\n\n- a\n- b\n\nsec");
        let after = parse("first.\n\n- a\n- b\n\nsecond, and **more**.\n\n## Third");
        assert_eq!(before[..2], after[..2]);
        assert_eq!(after[3], Block::Heading(2, "third".into()));
    }

    #[test]
    fn html_is_shown_as_it_is_written_and_links_only_go_to_the_web() {
        let Block::Text(line) = &parse("a <b onclick=x>bold</b> [site](https://example.org) [file](file:///etc/passwd) [js](javascript:alert(1))")[0] else {
            panic!()
        };
        let all: String = line.iter().map(|s| s.text.as_str()).collect();
        assert_eq!(all, "a <b onclick=x>bold</b> site file js");
        let links: Vec<_> = line.iter().filter_map(|s| s.link.as_deref()).collect();
        assert_eq!(links, ["https://example.org"]);
        assert!(line.iter().all(|s| !s.strong));
        assert_eq!(parse("<script>alert(1)</script>"), [text("<script>alert(1)</script>")]);
    }

    #[test]
    fn lists_nest_and_rules_and_loose_items_hold() {
        let blocks = parse("- a\n  - b\n- c\n\n---\n\n3. x\n\n4. y");
        let Block::List { start: None, items } = &blocks[0] else { panic!("{blocks:?}") };
        assert_eq!(items[0], [text("a"), Block::List { start: None, items: vec![vec![text("b")]] }]);
        assert_eq!(items[1], [text("c")]);
        assert_eq!(blocks[1], Block::Rule);
        assert_eq!(blocks[2], Block::List { start: Some(3), items: vec![vec![text("x")], vec![text("y")]] });
    }

    #[test]
    fn a_text_of_somebody_else_stays_what_it_says() {
        for text in ["# not a *header*", "a | b\n---|---", "1. `x` <b> [l](http://x) &amp; \\ ~~del~~ __", "plain words: été."] {
            let line = format!("said {}", text.replace('\n', " "));
            assert_eq!(parse(&format!("said {}", super::plain(text))), [Block::Text(vec![Span { text: line, ..Span::default() }])], "{text}");
        }
        assert!(runs("bash") && !runs("toml") && !runs("text"));
    }

    #[test]
    fn code_is_lit_as_in_the_design() {
        use Ink::*;
        assert_eq!(lights("# super and v float the window"), [(Note, "# super and v float the window")]);
        assert_eq!(lights("bind = SUPER, V, togglefloating"), [(Word, "bind"), (Plain, " = SUPER, V, togglefloating")]);
        assert_eq!(lights("paccache -rk1"), [(Name, "paccache"), (Plain, " -rk1")]);
        assert_eq!(lights("  echo \"a \\\" b\" 12 x9 'c' // no"), [
            (Plain, "  "),
            (Name, "echo"),
            (Plain, " "),
            (Text, "\"a \\\" b\""),
            (Plain, " "),
            (Text, "12"),
            (Plain, " x9 "),
            (Text, "'c'"),
            (Plain, " "),
            (Note, "// no"),
        ]);
        assert_eq!(lights("let x = f(1.5);"), [(Word, "let"), (Plain, " x = "), (Name, "f"), (Plain, "("), (Text, "1.5"), (Plain, ");")]);
        // A shebang and an attribute are no comment; an open quote is no string.
        assert_eq!(lights("#!/bin/sh"), [(Plain, "#!/bin/sh")]);
        assert_eq!(lights("it's é"), [(Plain, "it's é")]);
        assert_eq!(lights(""), []);
    }

    #[test]
    fn an_answer_nested_without_end_is_still_an_answer() {
        fn deep(blocks: &[Block]) -> usize {
            let inner = |b: &Block| match b {
                Block::Quote(blocks) => 1 + deep(blocks),
                Block::List { items, .. } => 1 + items.iter().map(|i| deep(i)).max().unwrap_or(0),
                _ => 0,
            };
            blocks.iter().map(inner).max().unwrap_or(0)
        }
        let list: String = (0..200).map(|n| format!("{}- a\n", "  ".repeat(n))).collect();
        let table = format!("{} |a|b|\n{} |-|-|\n{} |c|d|", ">".repeat(40), ">".repeat(40), ">".repeat(40));
        for text in [format!("{} end", ">".repeat(100_000)), list, table.clone(), format!("{}end", "> - ".repeat(500))] {
            let blocks = parse(&text);
            assert!(deep(&blocks) <= DEEP, "{}", deep(&blocks));
            assert_eq!(blocks, blocks.clone());
        }
        // Nothing of it is lost, and what comes after it is as ever.
        let all = format!("{:?}", parse(&format!("{} end\n\n- after", ">".repeat(100))));
        assert!(all.contains("end") && parse("> a\n\n- after").last() == parse(&format!("{} end\n\n- after", ">".repeat(100))).last());
        assert!(["a", "b", "c", "d"].iter().all(|cell| format!("{:?}", parse(&table)).contains(cell)));
    }

    #[test]
    fn what_was_typed_has_code_and_nothing_else_of_markdown() {
        let parts = |text: &str| typed(text).into_iter().map(|s| (s.text, s.code)).collect::<Vec<_>>();
        let plain = |t: &str| (t.to_string(), false);
        let code = |t: &str| (t.to_string(), true);
        assert_eq!(parts("what does your `pwd` prints ?"), [plain("what does your "), code("pwd"), plain(" prints ?")]);
        assert_eq!(parts("`a` `b`"), [code("a"), plain(" "), code("b")]);
        for text in ["**no** _no_ # no [a](http://b)", "one ` alone", "`over\ntwo lines`", "``", "```sh\nls\n```", "``ls``", "` `", ""] {
            assert_eq!(typed(text).iter().map(|s| s.text.as_str()).collect::<String>(), text);
            assert!(typed(text).iter().all(|s| !s.code), "{text}");
        }
    }
}
