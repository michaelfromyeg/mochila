//! `mochila fmt`: a source's Markdown without hard wrapping, and its JSON indented. Apply and
//! build copy or link a source's files, so tidying the source tidies every harness's copy.

use pulldown_cmark::{Event, Options, Parser};

use crate::kit::frontmatter;

/// A line this long or longer, with the next line's first word, was broken to fit a width.
/// A shorter one was ended on purpose.
const WIDTH: usize = 72;

/// A file's formatted contents, by its extension; None when there's nothing to change.
pub fn format_file(path: &str, contents: &[u8]) -> Option<Vec<u8>> {
    let text = std::str::from_utf8(contents).ok()?;
    let formatted = match crate::path::extname(path).as_str() {
        ".md" => unwrap_markdown(text),
        // Comments would be lost, so a file with any is left alone: it isn't plain JSON.
        ".json" => crate::json::to_pretty_file(&crate::json::parse(text).ok()?),
        _ => return None,
    };
    (formatted != text).then(|| formatted.into_bytes())
}

/// `text` with each hard-wrapped paragraph on one line. Everything else stays as written:
/// frontmatter, code, tables, and lines ended on purpose.
pub fn unwrap_markdown(text: &str) -> String {
    let (front, body) = text.split_at(frontmatter::block_len(text));
    let events: Vec<_> = parser(body).into_offset_iter().collect();
    let mut soft = Vec::new();
    let mut in_code = Vec::new();
    for (i, (event, range)) in events.iter().enumerate() {
        match event {
            Event::SoftBreak => {
                if let Some((_, next)) = events.get(i + 1) {
                    soft.push((range.start, next.start));
                }
            }
            Event::Code(_) => {
                for (at, _) in body[range.clone()].match_indices('\n') {
                    let start = range.start + at;
                    let indent = body[start..].len() - body[start..].trim_start().len();
                    in_code.push((start, start + indent));
                }
            }
            _ => {}
        }
    }
    let mut all = [soft.clone(), in_code].concat();
    all.sort_unstable();
    // A joined line could read differently from the two it was, as a code span does that
    // wraps inside a quote. Then fewer are joined, or none.
    let before = meaning(body);
    let joined = [all, soft].into_iter().map(|breaks| join(body, &breaks));
    match joined.into_iter().find(|out| meaning(out) == before) {
        Some(out) => format!("{front}{out}"),
        None => text.to_string(),
    }
}

/// `body` with a space for each break, from its start to where the text goes on, that is there
/// to fit a width.
fn join(body: &str, breaks: &[(usize, usize)]) -> String {
    let mut out = String::new();
    let mut end = 0;
    for &(start, next) in breaks {
        if start < end {
            continue;
        }
        // The line as joined so far, so that formatting twice changes nothing more.
        out.push_str(&body[end..start]);
        end = start;
        let line = out.rsplit('\n').next().unwrap_or_default();
        if was_wrapped(line, &body[next..]) {
            out.truncate(out.trim_end().len());
            out.push(' ');
            end = next;
        }
    }
    out.push_str(&body[end..]);
    out
}

fn parser(text: &str) -> Parser<'_> {
    let extensions = Options::ENABLE_TABLES
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_STRIKETHROUGH;
    Parser::new_ext(text, extensions)
}

fn was_wrapped(line: &str, rest: &str) -> bool {
    let next = rest.split_whitespace().next().unwrap_or_default();
    // `@file.md` imports a file only on a line of its own.
    let import = |s: &str| s.trim_start().starts_with('@');
    let width = line.trim_end().chars().count() + 1 + next.chars().count();
    width > WIDTH && !import(line) && !import(rest)
}

/// What Markdown makes of `text`, which takes a line break in a paragraph for a space.
fn meaning(text: &str) -> String {
    let mut out = String::new();
    for event in parser(text) {
        match event {
            Event::Text(t) => out.push_str(&t),
            Event::SoftBreak => out.push(' '),
            // By its text: how it's stored differs once its line break is gone.
            Event::Code(t) => out.push_str(&format!("\n`{t}`\n")),
            other => out.push_str(&format!("\n{other:?}\n")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const LONG: &str = "Read the whole diff before you comment on any part of it, because the";

    #[test]
    fn a_wrapped_paragraph_becomes_one_line() {
        assert_eq!(
            unwrap_markdown(&format!("{LONG}\nanswer is often further down.\n")),
            format!("{LONG} answer is often further down.\n")
        );
    }

    #[test]
    fn a_wrapped_list_item_and_quote_lose_their_indents() {
        assert_eq!(
            unwrap_markdown(&format!("- {LONG}\n  answer.\n\n> {LONG}\n> answer.\n")),
            format!("- {LONG} answer.\n\n> {LONG} answer.\n")
        );
    }

    #[test]
    fn short_lines_were_ended_on_purpose() {
        let text = "Name: review\nOwner: me\n";
        assert_eq!(unwrap_markdown(text), text);
    }

    #[test]
    fn formatting_twice_changes_nothing_more() {
        let once = unwrap_markdown(&format!("{LONG}\nanswer\nis below.\n"));
        assert_eq!(once, format!("{LONG} answer is below.\n"));
        assert_eq!(unwrap_markdown(&once), once);
    }

    #[test]
    fn hard_breaks_code_and_frontmatter_stay() {
        let text = format!(
            "---\ndescription: >-\n  {LONG}\n  answer.\n---\n{LONG}  \nanswer.\n\n```\n{LONG}\nanswer.\n```\n"
        );
        assert_eq!(unwrap_markdown(&text), text);
    }

    #[test]
    fn an_import_keeps_its_own_line() {
        let text = format!("{LONG} rest is here:\n@docs/rules.md\n");
        assert_eq!(unwrap_markdown(&text), text);
    }

    #[test]
    fn code_wrapped_in_the_middle_is_joined() {
        assert_eq!(
            unwrap_markdown(&format!("{LONG} `cargo\ntest` run.\n")),
            format!("{LONG} `cargo test` run.\n")
        );
    }

    #[test]
    fn a_code_span_that_wraps_in_a_quote_leaves_the_rest_joined() {
        assert_eq!(
            unwrap_markdown(&format!(
                "> {LONG} `cargo\n> test` run.\n\n{LONG}\nanswer.\n"
            )),
            format!("> {LONG} `cargo\n> test` run.\n\n{LONG} answer.\n")
        );
    }

    #[test]
    fn json_with_comments_is_left_alone() {
        assert_eq!(format_file("a.json", b"{ // why\n}"), None);
    }

    #[test]
    fn json_is_indented() {
        assert_eq!(
            format_file("a.json", b"{\"a\":[1]}"),
            Some(b"{\n  \"a\": [\n    1\n  ]\n}\n".to_vec())
        );
    }
}
