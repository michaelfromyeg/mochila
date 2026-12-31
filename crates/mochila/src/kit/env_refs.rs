//! `${NAME}` in an MCP server's config: an environment variable the harness reads when it
//! starts the server, so a key stays out of `server.json`. Harnesses spell the reference
//! differently, and some can't make one; each adapter says which (`EnvSyntax`).

use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;

use super::config::McpLaunch;

/// How a harness's MCP config refers to an environment variable.
pub enum EnvSyntax {
    /// Written this way in any string.
    Everywhere(fn(&str) -> String),
    /// Written this way, but read only in `env` and `headers` values.
    EnvAndHeaders(fn(&str) -> String),
    /// The adapter's own fields hold them; this says why a server can't be written so.
    Fields(fn(&McpLaunch) -> Option<String>),
    /// The harness takes values as they are.
    Unsupported,
}

/// `${NAME}`, as Claude Code, pi and oh-my-pi write it.
pub fn braces(name: &str) -> String {
    format!("${{{name}}}")
}

static REFERENCE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\$\{([A-Za-z_][A-Za-z0-9_]*)\}").unwrap());

/// Set by the harness for a server it runs, not by the user.
const HARNESS_VARS: [&str; 3] = [
    "CLAUDE_PLUGIN_ROOT",
    "CLAUDE_PLUGIN_DATA",
    "CLAUDE_PROJECT_DIR",
];

/// The variables `text` refers to, in order.
pub fn names_in(text: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for caps in REFERENCE.captures_iter(text) {
        let name = &caps[1];
        if !HARNESS_VARS.contains(&name) && !names.iter().any(|n| n == name) {
            names.push(name.to_string());
        }
    }
    names
}

/// The variables a server's launch refers to, in order.
pub fn names(launch: &McpLaunch) -> Vec<String> {
    let mut names = names_in(&command_line(launch).join("\0"));
    for value in named_values(launch).filter_map(Value::as_str) {
        for name in names_in(value) {
            if !names.contains(&name) {
                names.push(name);
            }
        }
    }
    names
}

/// The strings that say what runs or where: everything but `env` and `headers`.
pub fn command_line(launch: &McpLaunch) -> Vec<&str> {
    match launch {
        McpLaunch::Stdio { command, args, .. } => std::iter::once(command.as_str())
            .chain(args.iter().filter_map(Value::as_str))
            .collect(),
        McpLaunch::Remote { url, .. } => vec![url],
    }
}

fn named_values(launch: &McpLaunch) -> impl Iterator<Item = &Value> {
    match launch {
        McpLaunch::Stdio { env, .. } => env.values(),
        McpLaunch::Remote { headers, .. } => headers.values(),
    }
}

/// `launch` with its references in the harness's syntax, or why it has none for them.
pub fn translate(launch: &McpLaunch, syntax: &EnvSyntax) -> Result<McpLaunch, String> {
    let used = names(launch);
    if used.is_empty() {
        return Ok(launch.clone());
    }
    let write = match syntax {
        EnvSyntax::Everywhere(write) => write,
        EnvSyntax::EnvAndHeaders(write) => {
            let outside = names_in(&command_line(launch).join("\0"));
            if !outside.is_empty() {
                return Err(format!(
                    "it reads {} outside env and headers, the only places this harness looks",
                    outside.join(", ")
                ));
            }
            write
        }
        EnvSyntax::Fields(problem) => {
            return problem(launch).map_or_else(|| Ok(launch.clone()), Err);
        }
        EnvSyntax::Unsupported => return Err(unsupported(&used)),
    };
    let text = |s: &str| {
        REFERENCE
            .replace_all(s, |caps: &regex::Captures| {
                if HARNESS_VARS.contains(&&caps[1]) {
                    caps[0].to_string()
                } else {
                    write(&caps[1])
                }
            })
            .into_owned()
    };
    let value = |v: &mut Value| {
        if let Value::String(s) = v {
            *s = text(s);
        }
    };
    let mut out = launch.clone();
    match &mut out {
        McpLaunch::Stdio { command, args, env } => {
            *command = text(command);
            args.iter_mut().for_each(value);
            env.values_mut().for_each(value);
        }
        McpLaunch::Remote { url, headers, .. } => {
            *url = text(url);
            headers.values_mut().for_each(value);
        }
    }
    Ok(out)
}

/// Why a server that refers to `names` is left out of a harness with no references.
pub fn unsupported(names: &[String]) -> String {
    format!(
        "it reads {} from the environment, which this harness's MCP config can't do",
        names.join(", ")
    )
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn stdio(args: Value, env: Value) -> McpLaunch {
        McpLaunch::Stdio {
            command: "srv".into(),
            args: args.as_array().cloned().unwrap(),
            env: env.as_object().cloned().unwrap(),
        }
    }

    #[test]
    fn a_reference_is_written_in_the_harness_syntax() {
        let launch = stdio(json!(["--key", "${KEY}"]), json!({ "A": "x-${KEY}" }));
        let opencode = EnvSyntax::Everywhere(|n| format!("{{env:{n}}}"));
        assert_eq!(
            translate(&launch, &opencode),
            Ok(stdio(
                json!(["--key", "{env:KEY}"]),
                json!({ "A": "x-{env:KEY}" })
            ))
        );
    }

    #[test]
    fn a_reference_in_the_arguments_is_refused_where_only_env_is_read() {
        let launch = stdio(json!(["${KEY}"]), json!({}));
        assert_eq!(
            translate(&launch, &EnvSyntax::EnvAndHeaders(braces)),
            Err("it reads KEY outside env and headers, the only places this harness looks".into())
        );
    }

    #[test]
    fn a_harness_without_references_refuses_the_server() {
        let launch = stdio(json!([]), json!({ "A": "${KEY}" }));
        assert_eq!(
            translate(&launch, &EnvSyntax::Unsupported),
            Err(
                "it reads KEY from the environment, which this harness's MCP config can't do"
                    .into()
            )
        );
    }

    #[test]
    fn a_variable_the_harness_sets_is_left_alone() {
        let launch = stdio(json!(["${CLAUDE_PROJECT_DIR}/x"]), json!({}));
        assert_eq!(translate(&launch, &EnvSyntax::Unsupported), Ok(launch));
    }
}
