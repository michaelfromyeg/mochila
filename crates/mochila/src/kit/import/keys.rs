//! Keys in the MCP servers of a setup being imported. A harness's own config holds them as
//! they are; what `mochila import` writes may be committed, so each becomes a `${NAME}`
//! reference (see `env_refs`) the user sets.

use std::sync::LazyLock;

use regex::{Captures, Regex};
use serde_json::Value;

use crate::kit::env_refs::braces;

/// A variable the user sets before applying, and the server that reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NeededKey {
    pub name: String,
    pub server: String,
}

/// The keys taken out so far. Values stay here, to tell apart two servers' keys that share
/// a name; they are never written or printed.
#[derive(Default)]
pub struct Keys {
    taken: Vec<(String, String)>,
    pub needed: Vec<NeededKey>,
}

fn regex(pattern: &str) -> Regex {
    Regex::new(pattern).expect("a valid pattern")
}

static SECRET_NAME: LazyLock<Regex> = LazyLock::new(|| {
    regex(r"(?i)key|token|secret|passw|pwd|credential|auth|cookie|session|dsn|(^|[_-])pat$|^sig")
});
/// What issuers start their keys with.
static ISSUED: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r"^(sk|pk|rk|gh[pousr]|github_pat|glpat|xox[a-z]|npm|lin_api|ntn|secret|hf|whsec|dapi|AKIA|AIza|ya29|eyJ)[-_.A-Za-z0-9]{12,}",
    )
});
static URL_PASSWORD: LazyLock<Regex> = LazyLock::new(|| regex(r"://[^/\s:@]*:[^/\s@]+@"));
static LONG_WORD: LazyLock<Regex> = LazyLock::new(|| regex(r"[A-Za-z0-9_]{24,}"));
static SCHEME: LazyLock<Regex> = LazyLock::new(|| regex(r"(?i)^((?:bearer|basic|token)\s+)(.+)$"));
static QUERY: LazyLock<Regex> = LazyLock::new(|| regex(r"([?&])([^=&#]+)=([^&#]+)"));
static ASSIGNMENT: LazyLock<Regex> = LazyLock::new(|| regex(r"^(-{0,2})([A-Za-z][\w-]*)=(.+)$"));
static HEADER: LazyLock<Regex> = LazyLock::new(|| regex(r"^([A-Za-z][\w-]*):\s*(.+)$"));

/// Whether a value looks like a key wherever it is: an issuer's prefix, a password in a
/// URL, or a long run of letters and digits.
fn is_secret_value(value: &str) -> bool {
    let random = |word: &str| {
        word.bytes().any(|b| b.is_ascii_digit()) && word.bytes().any(|b| b.is_ascii_alphabetic())
    };
    ISSUED.is_match(value)
        || URL_PASSWORD.is_match(value)
        || LONG_WORD.find_iter(value).any(|w| random(w.as_str()))
}

/// Whether `name`'s value is a key: its name says so and it isn't a flag, a number, a path
/// or a plain address, or the value itself looks like one.
fn is_secret(name: &str, value: &str) -> bool {
    let plain = value.is_empty()
        || matches!(value, "true" | "false")
        || value.parse::<f64>().is_ok_and(|_| value.len() < 6)
        || ["/", "~", "./", "http://", "https://"]
            .iter()
            .any(|p| value.starts_with(p));
    is_secret_value(value) || (SECRET_NAME.is_match(name) && !plain)
}

fn is_reference(value: &str) -> bool {
    value.contains("${")
}

/// `GITHUB_TOKEN` from words in any case and punctuation.
fn variable(words: &[&str]) -> String {
    let joined = words.join("_").to_uppercase();
    let name: String = joined
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    let name = name.trim_matches('_');
    if name.starts_with(|c: char| c.is_ascii_digit()) || name.is_empty() {
        format!("MCP_{name}")
    } else {
        name.to_string()
    }
}

impl Keys {
    /// A reference in place of `value`, named `name` unless another value has that name.
    fn take(&mut self, server: &str, name: &str, value: &str) -> String {
        let mut candidate = name.to_string();
        let mut n = 2;
        while self
            .taken
            .iter()
            .any(|(k, v)| *k == candidate && v != value)
        {
            candidate = format!("{name}_{n}");
            n += 1;
        }
        if !self.taken.iter().any(|(k, _)| *k == candidate) {
            self.taken.push((candidate.clone(), value.to_string()));
        }
        let key = NeededKey {
            name: candidate.clone(),
            server: server.to_string(),
        };
        if !self.needed.contains(&key) {
            self.needed.push(key);
        }
        braces(&candidate)
    }

    /// An environment variable's value. The reference keeps the variable's own name, the
    /// only one Codex can pass on.
    pub fn env(&mut self, server: &str, name: &str, value: &str) -> String {
        if is_reference(value) || !is_secret(name, value) {
            return value.to_string();
        }
        self.take(server, &variable(&[name]), value)
    }

    /// A header's value, its scheme (`Bearer`) left in place.
    pub fn header(&mut self, server: &str, name: &str, value: &str) -> String {
        if is_reference(value) || !is_secret(name, value) {
            return value.to_string();
        }
        if let Some(caps) = SCHEME.captures(value) {
            let token = self.take(server, &variable(&[server, "token"]), &caps[2]);
            return format!("{}{token}", &caps[1]);
        }
        self.take(server, &variable(&[server, name]), value)
    }

    /// An address: its query parameters that are keys, or all of it when the key is
    /// elsewhere (a password, a secret path).
    pub fn url(&mut self, server: &str, url: &str) -> String {
        if is_reference(url) {
            return url.to_string();
        }
        let before = self.needed.len();
        let out = QUERY.replace_all(url, |c: &Captures| {
            let value = if is_secret(&c[2], &c[3]) {
                self.take(server, &variable(&[server, &c[2]]), &c[3])
            } else {
                c[3].to_string()
            };
            format!("{}{}={value}", &c[1], &c[2])
        });
        let rest = QUERY.replace_all(url, "");
        if is_secret_value(&rest) {
            // The parameters' keys are inside this one.
            self.needed.truncate(before);
            return self.take(server, &variable(&[server, "url"]), url);
        }
        out.into_owned()
    }

    /// A command's arguments: `--api-key VALUE`, `--api-key=VALUE`, `-e NAME=VALUE`,
    /// `--header "Name: VALUE"`, an address, or a value that looks like a key by itself.
    pub fn args(&mut self, server: &str, args: &[Value]) -> Vec<Value> {
        let mut out = Vec::new();
        let mut flag: Option<&str> = None;
        for arg in args {
            let Some(text) = arg.as_str() else {
                out.push(arg.clone());
                flag = None;
                continue;
            };
            out.push(self.arg(server, flag, text).into());
            flag = text
                .starts_with('-')
                .then(|| text.trim_start_matches('-'))
                .filter(|f| !f.contains('='));
        }
        out
    }

    fn arg(&mut self, server: &str, flag: Option<&str>, text: &str) -> String {
        if is_reference(text) {
            return text.to_string();
        }
        if text.contains("://") && !text.starts_with('-') && ASSIGNMENT.captures(text).is_none() {
            return self.url(server, text);
        }
        if let Some(c) = ASSIGNMENT.captures(text) {
            if !is_secret(&c[2], &c[3]) {
                return text.to_string();
            }
            let name = if c[1].is_empty() {
                variable(&[&c[2]])
            } else {
                variable(&[server, &c[2]])
            };
            return format!("{}{}={}", &c[1], &c[2], self.take(server, &name, &c[3]));
        }
        if let Some(c) = HEADER.captures(text)
            && is_secret(&c[1], &c[2])
        {
            return format!("{}: {}", &c[1], self.header(server, &c[1], &c[2]));
        }
        let secret_flag = flag.filter(|f| !text.starts_with('-') && is_secret(f, text));
        if secret_flag.is_some() || is_secret_value(text) {
            let name = variable(&[server, secret_flag.unwrap_or("key")]);
            return self.take(server, &name, text);
        }
        text.to_string()
    }
}

/// Whether a shell command has a key written in it: `TOKEN=abc`, `--token abc`,
/// `Authorization: Bearer abc`, or a word that looks like one.
pub fn text_holds_key(command: &str) -> bool {
    static NAMED: LazyLock<Regex> = LazyLock::new(|| {
        regex(r#"([A-Za-z][\w-]*)(?:=|:\s*(?:(?i:bearer|basic|token)\s+)?|\s+)["']?([^\s"'$]+)"#)
    });
    let words = command.split(|c: char| c.is_whitespace() || "\"'=".contains(c));
    let named = NAMED.captures_iter(command).any(|c| {
        let assigned = !c[0][c[1].len()..].starts_with(char::is_whitespace);
        let flag = command[..c.get(1).map_or(0, |m| m.start())].ends_with('-');
        // `Bearer $TOKEN` stops at the scheme, since the key itself isn't there.
        let scheme = ["bearer", "basic", "token"].contains(&c[2].to_lowercase().as_str());
        (assigned || flag) && !scheme && is_secret(&c[1], &c[2])
    });
    // A script's path can be as long as a key, so only an issuer's prefix counts in one.
    let secret_word = |word: &str| {
        let path = word.contains(['/', '.']) && !word.contains("://");
        if path {
            ISSUED.is_match(word)
        } else {
            is_secret_value(word)
        }
    };
    named || words.into_iter().any(secret_word)
}

/// Whether a config value holds a key anywhere, for settings kept as they are.
pub fn holds_key(name: &str, value: &Value) -> bool {
    match value {
        Value::String(s) => !is_reference(s) && is_secret(name, s),
        Value::Array(items) => items.iter().any(|v| holds_key(name, v)),
        Value::Object(map) => map.iter().any(|(k, v)| holds_key(k, v)),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_secret_variable_keeps_its_own_name() {
        let mut keys = Keys::default();
        assert_eq!(keys.env("gh", "GITHUB_TOKEN", "abc"), "${GITHUB_TOKEN}");
    }

    #[test]
    fn an_ordinary_variable_stays() {
        assert_eq!(Keys::default().env("gh", "LOG_LEVEL", "debug"), "debug");
    }

    #[test]
    fn a_path_to_a_key_stays() {
        assert_eq!(
            Keys::default().env("gh", "KEY_FILE", "/etc/key.pem"),
            "/etc/key.pem"
        );
    }

    #[test]
    fn a_password_in_an_address_is_found_whatever_its_name() {
        assert_eq!(
            Keys::default().env("db", "DATABASE_URL", "postgres://me:pw@h/db"),
            "${DATABASE_URL}"
        );
    }

    #[test]
    fn a_bearer_token_keeps_its_scheme() {
        assert_eq!(
            Keys::default().header("github", "Authorization", "Bearer abc"),
            "Bearer ${GITHUB_TOKEN}"
        );
    }

    #[test]
    fn two_values_under_one_name_get_two_names() {
        let mut keys = Keys::default();
        keys.env("a", "API_KEY", "one");
        assert_eq!(keys.env("b", "API_KEY", "two"), "${API_KEY_2}");
    }

    #[test]
    fn a_reference_stays() {
        assert_eq!(Keys::default().env("a", "API_KEY", "${MINE}"), "${MINE}");
    }

    #[test]
    fn only_the_secret_parameter_of_an_address_is_replaced() {
        assert_eq!(
            Keys::default().url("exa", "https://x.test/mcp?team=a&apiKey=b1"),
            "https://x.test/mcp?team=a&apiKey=${EXA_APIKEY}"
        );
    }

    #[test]
    fn a_secret_path_takes_the_whole_address() {
        let mut keys = Keys::default();
        let url = keys.url(
            "home",
            "https://x.test/s/a1b2c3d4e5f6a7b8c9d0e1f2/mcp?key=k",
        );
        assert_eq!((url.as_str(), keys.needed.len()), ("${HOME_URL}", 1));
    }

    #[test]
    fn a_command_with_a_key_assigned_holds_one() {
        assert!(text_holds_key("API_TOKEN=abc ./notify.sh"));
    }

    #[test]
    fn a_command_with_a_key_in_a_header_holds_one() {
        assert!(text_holds_key(
            r#"curl -H "Authorization: Bearer abc" https://x.test"#
        ));
    }

    #[test]
    fn a_command_that_reads_its_key_from_the_environment_holds_none() {
        assert!(!text_holds_key(
            r#"curl -H "Authorization: Bearer $TOKEN" https://x.test"#
        ));
    }

    #[test]
    fn a_long_script_name_is_not_a_key() {
        assert!(!text_holds_key(
            "node ~/.claude/hooks/run_lint_and_typecheck_v2.js"
        ));
    }

    #[test]
    fn a_command_that_runs_a_script_holds_none() {
        assert!(!text_holds_key(
            "$HOME/.claude/hooks/token-guard.sh --auth-mode"
        ));
    }

    #[test]
    fn keys_in_arguments_are_found_in_every_form() {
        let args = json!([
            "-y",
            "@acme/server@1.2.3",
            "--api-key",
            "abc",
            "--token=def",
            "-e",
            "DB_PASSWORD=ghi",
            "--header",
            "Authorization: Bearer jkl",
            "--dir",
            "/tmp"
        ]);
        assert_eq!(
            Value::from(Keys::default().args("acme", args.as_array().unwrap())),
            json!([
                "-y",
                "@acme/server@1.2.3",
                "--api-key",
                "${ACME_API_KEY}",
                "--token=${ACME_TOKEN}",
                "-e",
                "DB_PASSWORD=${DB_PASSWORD}",
                "--header",
                "Authorization: Bearer ${ACME_TOKEN_2}",
                "--dir",
                "/tmp"
            ])
        );
    }
}
