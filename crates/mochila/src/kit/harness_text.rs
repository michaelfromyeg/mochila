//! Text in a Markdown file for some harnesses only, marked with HTML comments:
//!
//! ```md
//! <!-- mochila:only claude, codex -->
//! Text only Claude Code and Codex get.
//! <!-- mochila:end -->
//! ```
//!
//! `mochila:except` is the opposite. A marker may also sit inside a line. Markers in the
//! frontmatter are an error, and ones in code are left as they are, so a file can
//! document the syntax.

use std::borrow::Cow;
use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;

use crate::kit::frontmatter;
use crate::schema::defs::TARGETS;

static MARKER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"<!--\s*mochila:([\w-]*)([^>]*?)\s*-->").unwrap());

/// Whether a plugin file can hold harness-only text.
pub fn applies_to(path: &str) -> bool {
    path.ends_with(".md")
}

/// A Markdown file's bytes as `target` gets them. Bytes that aren't UTF-8 are kept.
pub fn for_target(contents: Vec<u8>, target: &str) -> Result<Vec<u8>, String> {
    match std::str::from_utf8(&contents) {
        Ok(text) => match render(text, target)? {
            Cow::Borrowed(_) => Ok(contents),
            Cow::Owned(text) => Ok(text.into_bytes()),
        },
        Err(_) => Ok(contents),
    }
}

/// What's wrong with a file's markers, if anything.
pub fn check(text: &str) -> Result<(), String> {
    render(text, "").map(|_| ())
}

/// `text` with its markers removed, and the text they keep from `target` with them.
/// Borrowed when there was nothing to remove.
pub fn render<'a>(text: &'a str, target: &str) -> Result<Cow<'a, str>, String> {
    if !MARKER.is_match(text) {
        return Ok(Cow::Borrowed(text));
    }
    let frontmatter_len = frontmatter::block_len(text);
    let mut out = String::with_capacity(text.len());
    let mut offset = 0;
    let mut fence: Option<Fence> = None;
    let mut open: Option<Open> = None;
    let mut found = false;
    // Set once a block on its own lines was left out, so that the blank lines on either
    // side of it don't both stay.
    let mut closing_gap = false;

    for (i, line) in text.split_inclusive('\n').enumerate() {
        let number = i + 1;
        let in_frontmatter = offset < frontmatter_len;
        offset += line.len();
        if in_frontmatter {
            if MARKER.is_match(line) {
                return Err(format!(
                    "line {number}: mochila: markers don't work in frontmatter"
                ));
            }
            out.push_str(line);
            continue;
        }
        let keep = open.as_ref().is_none_or(|o| o.keep);
        if let Some(f) = &fence {
            if f.is_closed_by(line) {
                fence = None;
            }
            if keep {
                out.push_str(line);
            }
            continue;
        }
        fence = Fence::opened_by(line);
        let code = code_spans(line);
        let markers: Vec<_> = MARKER
            .captures_iter(line)
            .filter(|c| {
                let at = c.get(0).unwrap().start();
                fence.is_none() && !code.iter().any(|r| r.contains(&at))
            })
            .collect();
        if markers.is_empty() {
            let blank = line.trim().is_empty();
            let joins_gap = closing_gap && blank && ends_blank(&out);
            closing_gap = false;
            if keep && !joins_gap {
                out.push_str(line);
            }
            continue;
        }

        found = true;
        let mut kept = String::new();
        let mut rest = 0;
        let mut only_markers = true;
        let mut dropped = false;
        for m in &markers {
            let whole = m.get(0).unwrap();
            let before = &line[rest..whole.start()];
            only_markers &= before.trim().is_empty();
            if open.as_ref().is_none_or(|o| o.keep) {
                kept.push_str(before);
            }
            rest = whole.end();
            dropped = open.as_ref().is_some_and(|o| !o.keep);
            open = next_open(open, &m[1], &m[2], number, target)?;
        }
        let tail = &line[rest..];
        only_markers &= tail.trim().is_empty();
        if only_markers {
            closing_gap = dropped && open.is_none();
            continue;
        }
        if open.as_ref().is_none_or(|o| o.keep) {
            kept.push_str(tail);
        } else if tail.ends_with('\n') {
            kept.push('\n');
        }
        out.push_str(&kept);
    }
    if let Some(o) = open {
        return Err(format!(
            "line {}: this mochila: block has no <!-- mochila:end -->",
            o.line
        ));
    }
    Ok(if found {
        Cow::Owned(out)
    } else {
        Cow::Borrowed(text)
    })
}

/// Whether the last line of `text` is blank, or there is none.
fn ends_blank(text: &str) -> bool {
    text.lines().next_back().is_none_or(|l| l.trim().is_empty())
}

/// A block whose `mochila:end` hasn't come yet.
struct Open {
    line: usize,
    keep: bool,
}

/// The open block after a marker.
fn next_open(
    open: Option<Open>,
    name: &str,
    args: &str,
    line: usize,
    target: &str,
) -> Result<Option<Open>, String> {
    match (name, open) {
        ("end", None) => Err(format!("line {line}: mochila:end closes nothing")),
        ("end", Some(_)) => Ok(None),
        ("only" | "except", Some(o)) => Err(format!(
            "line {line}: mochila:{name} inside the block opened on line {}; blocks don't nest",
            o.line
        )),
        ("only" | "except", None) => {
            let named: Vec<&str> = args
                .split([',', ' ', '\t'])
                .filter(|t| !t.is_empty())
                .collect();
            if named.is_empty() {
                return Err(format!("line {line}: mochila:{name} names no harness"));
            }
            if let Some(unknown) = named.iter().find(|t| !TARGETS.contains(t)) {
                return Err(format!(
                    "line {line}: mochila:{name} names \"{unknown}\", which isn't a harness (one of: {})",
                    TARGETS.join(", ")
                ));
            }
            Ok(Some(Open {
                line,
                keep: named.contains(&target) == (name == "only"),
            }))
        }
        _ => Err(format!(
            "line {line}: unknown marker mochila:{name} (one of: only, except, end)"
        )),
    }
}

/// An open fenced code block: its fence character and length.
struct Fence {
    mark: char,
    len: usize,
}

impl Fence {
    fn opened_by(line: &str) -> Option<Fence> {
        let line = line.trim_start();
        let mark = line.chars().next().filter(|c| matches!(c, '`' | '~'))?;
        let len = line.chars().take_while(|c| *c == mark).count();
        let inline_code = mark == '`' && line[len..].contains('`');
        (len >= 3 && !inline_code).then_some(Fence { mark, len })
    }

    fn is_closed_by(&self, line: &str) -> bool {
        let line = line.trim();
        line.len() >= self.len && line.chars().all(|c| c == self.mark)
    }
}

/// The byte ranges of a line's inline code: a run of backticks up to the next run as long.
fn code_spans(line: &str) -> Vec<Range<usize>> {
    let mut runs: Vec<Range<usize>> = Vec::new();
    for (i, _) in line.match_indices('`') {
        match runs.last_mut() {
            Some(r) if r.end == i => r.end = i + 1,
            _ => runs.push(i..i + 1),
        }
    }
    let mut spans = Vec::new();
    let mut i = 0;
    while i < runs.len() {
        match (i + 1..runs.len()).find(|&j| runs[j].len() == runs[i].len()) {
            Some(j) => {
                spans.push(runs[i].start..runs[j].end);
                i = j + 1;
            }
            None => i += 1,
        }
    }
    spans
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOC: &str = "Use tabs.\n\n<!-- mochila:only claude, codex -->\nAsk first.\n<!-- mochila:end -->\n\nRun the tests.\n";

    #[test]
    fn a_named_harness_gets_the_block_without_its_markers() {
        assert_eq!(
            render(DOC, "codex").unwrap(),
            "Use tabs.\n\nAsk first.\n\nRun the tests.\n"
        );
    }

    #[test]
    fn another_harness_gets_neither_the_block_nor_a_gap() {
        assert_eq!(
            render(DOC, "cursor").unwrap(),
            "Use tabs.\n\nRun the tests.\n"
        );
    }

    #[test]
    fn windows_line_endings_leave_no_gap_either() {
        assert_eq!(
            render(&DOC.replace('\n', "\r\n"), "cursor").unwrap(),
            "Use tabs.\r\n\r\nRun the tests.\r\n"
        );
    }

    #[test]
    fn except_leaves_out_the_named_harness() {
        let doc = "<!-- mochila:except claude -->\nNo sub-agents.\n<!-- mochila:end -->\n";
        assert_eq!(render(doc, "claude").unwrap(), "");
        assert_eq!(render(doc, "pi").unwrap(), "No sub-agents.\n");
    }

    #[test]
    fn markers_work_inside_a_line() {
        let doc = "Use <!-- mochila:only claude -->the Task tool<!-- mochila:end --><!-- mochila:except claude -->a sub-agent<!-- mochila:end -->.\n";
        assert_eq!(render(doc, "claude").unwrap(), "Use the Task tool.\n");
        assert_eq!(render(doc, "codex").unwrap(), "Use a sub-agent.\n");
    }

    #[test]
    fn markers_in_code_are_text() {
        let doc = "Write `<!-- mochila:only pi -->`:\n\n```md\n<!-- mochila:only claude -->\n```\n";
        assert_eq!(render(doc, "codex").unwrap(), doc);
    }

    #[test]
    fn a_block_can_hold_code() {
        let doc = "<!-- mochila:only pi -->\n```sh\nls\n```\n<!-- mochila:end -->\nEnd.\n";
        assert_eq!(render(doc, "pi").unwrap(), "```sh\nls\n```\nEnd.\n");
        assert_eq!(render(doc, "codex").unwrap(), "End.\n");
    }

    #[test]
    fn a_mistyped_harness_is_an_error() {
        let error =
            check("Hi.\n<!-- mochila:only cluade -->\nX\n<!-- mochila:end -->\n").unwrap_err();
        assert!(
            error.starts_with("line 2: mochila:only names \"cluade\", which isn't a harness"),
            "{error}"
        );
    }

    #[test]
    fn an_unclosed_block_is_an_error() {
        assert_eq!(
            check("<!-- mochila:only pi -->\nX\n").unwrap_err(),
            "line 1: this mochila: block has no <!-- mochila:end -->"
        );
    }

    #[test]
    fn nested_blocks_are_an_error() {
        assert_eq!(
            check("<!-- mochila:only pi -->\n<!-- mochila:only omp -->\n").unwrap_err(),
            "line 2: mochila:only inside the block opened on line 1; blocks don't nest"
        );
    }

    #[test]
    fn a_stray_end_is_an_error() {
        assert_eq!(
            check("<!-- mochila:end -->\n").unwrap_err(),
            "line 1: mochila:end closes nothing"
        );
    }

    #[test]
    fn a_marker_in_frontmatter_is_an_error() {
        assert_eq!(
            check("---\n<!-- mochila:only pi -->\nname: x\n---\nHi.\n").unwrap_err(),
            "line 2: mochila: markers don't work in frontmatter"
        );
    }
}
