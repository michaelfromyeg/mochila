//! One server in an Agent Plugins `mcp.json`, from an MCP-standard `server.json`. The
//! format is strict (spec 1.0.0, section 7.2): a server with an unknown field, a shell-style
//! command or an unsafe URL is skipped by the client, so mochila leaves those out and says so.
//! Only `${PLUGIN_ROOT}` and `${PLUGIN_DATA}` are expanded, and only in `args`, `env` and
//! `cwd`, so there is no way to refer to a key the user sets.

use serde_json::{Map, Value, json};

use crate::kit::config::replace_variable;
use crate::kit::mcp;
use crate::path;

const ROOT: &str = "${PLUGIN_ROOT}";

/// How a server runs, and the `env` and `headers` names left out because their values come
/// from the user's environment; or why the format can't hold the server.
pub fn run_config(server: &Value) -> Result<(Value, Vec<String>), String> {
    let mut config = mcp::run_config(server, |remote, url| {
        let kind = match mcp::transport(remote) {
            "sse" => "sse",
            _ => "streamable-http",
        };
        let mut entry = Map::new();
        entry.insert("type".into(), kind.into());
        entry.insert("url".into(), url.into());
        if let Some(headers) = mcp::remote_headers(remote) {
            entry.insert("headers".into(), Value::Object(headers));
        }
        Value::Object(entry)
    });
    if config["args"] == json!([mcp::NO_TRANSPORT]) {
        return Err(mcp::NO_TRANSPORT.into());
    }
    if let Some(url) = config.get("url").and_then(Value::as_str) {
        check_url(url)?;
        let dropped = drop_references(&mut config, "headers");
        return Ok((config, dropped));
    }

    replace_variable(&mut config, "CLAUDE_PLUGIN_ROOT", ROOT);
    replace_variable(&mut config, "CLAUDE_PLUGIN_DATA", "${PLUGIN_DATA}");
    let command = executable(config["command"].as_str().unwrap_or_default())?;
    let args: Vec<Value> = config["args"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|arg| crate::js::to_string(arg).into())
        .collect();
    if let Some(arg) = args.iter().filter_map(Value::as_str).find(|a| refers(a)) {
        return Err(format!(
            "its argument \"{arg}\" refers to an environment variable, which Agent Plugins can't do"
        ));
    }
    let mut entry = Map::new();
    entry.insert("type".into(), "stdio".into());
    entry.insert("command".into(), command.into());
    if !args.is_empty() {
        entry.insert("args".into(), args.into());
    }
    if let Some(env) = config.get("env").filter(|e| e.is_object()) {
        entry.insert("env".into(), env.clone());
    }
    let mut entry = Value::Object(entry);
    let dropped = drop_references(&mut entry, "env");
    Ok((entry, dropped))
}

/// Whether a value has a placeholder other than the two clients fill in.
fn refers(text: &str) -> bool {
    text.replace(ROOT, "")
        .replace("${PLUGIN_DATA}", "")
        .contains("${")
}

/// Make each value of `field` a string, dropping (and naming) those that refer to the
/// user's environment: a client would pass `${TOKEN}` on as it is.
fn drop_references(config: &mut Value, field: &str) -> Vec<String> {
    let Some(Value::Object(values)) = config.get_mut(field) else {
        return Vec::new();
    };
    let mut dropped = Vec::new();
    let mut kept = Map::new();
    for (name, value) in std::mem::take(values) {
        let text = crate::js::to_string(&value);
        if refers(&text) {
            dropped.push(name);
        } else {
            kept.insert(name, text.into());
        }
    }
    if kept.is_empty() {
        config.as_object_mut().map(|c| c.shift_remove(field));
    } else {
        config[field] = Value::Object(kept);
    }
    dropped
}

/// The command as the format's one executable token: a bare name, or a `./` path in the
/// plugin.
fn executable(command: &str) -> Result<String, String> {
    if let Some(rel) = command.strip_prefix(&format!("{ROOT}/")) {
        return in_plugin(rel, command);
    }
    if let Some(rel) = command.strip_prefix("./") {
        return in_plugin(rel, command);
    }
    let bare = !command.is_empty()
        && !command.contains(['/', '\\', '$'])
        && !command.contains(char::is_whitespace);
    if bare {
        return Ok(command.into());
    }
    Err(not_executable(command))
}

fn in_plugin(rel: &str, command: &str) -> Result<String, String> {
    let rel = path::normalize(rel);
    if rel == "." || rel == ".." || rel.starts_with("../") || rel.contains('$') {
        return Err(not_executable(command));
    }
    Ok(format!("./{rel}"))
}

fn not_executable(command: &str) -> String {
    format!(
        "Agent Plugins runs a program by name or from the plugin's own files, and \"{command}\" is neither"
    )
}

/// An absolute HTTPS URL (HTTP for this machine only), with no user information, fragment
/// or placeholder.
fn check_url(url: &str) -> Result<(), String> {
    if refers(url) {
        return Err(
            "its URL refers to an environment variable, which Agent Plugins can't do".into(),
        );
    }
    let (scheme, rest) = url.split_once("://").unwrap_or_default();
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = match authority.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or_default(),
        None => authority.split(':').next().unwrap_or_default(),
    };
    let local = host == "localhost"
        || host
            .parse::<std::net::IpAddr>()
            .is_ok_and(|ip| ip.is_loopback());
    let scheme = scheme.to_ascii_lowercase();
    if host.is_empty() || !(scheme == "https" || scheme == "http" && local) {
        return Err(format!("Agent Plugins needs an https URL, not {url}"));
    }
    if authority.contains('@') || url.contains('#') {
        return Err("Agent Plugins doesn't allow a user name or a # in a server's URL".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kept(server: Value) -> Value {
        run_config(&server).unwrap().0
    }

    fn remote(url: &str) -> Value {
        json!({ "remotes": [{ "type": "streamable-http", "url": url }] })
    }

    #[test]
    fn a_package_is_a_stdio_server() {
        assert_eq!(
            kept(json!({ "packages": [{ "identifier": "@a/b", "version": "1.0.0" }] })),
            json!({ "type": "stdio", "command": "npx", "args": ["-y", "@a/b@1.0.0"] })
        );
    }

    #[test]
    fn an_sse_remote_keeps_its_transport() {
        assert_eq!(
            kept(json!({ "remotes": [{ "type": "sse", "url": "https://x/sse" }] })),
            json!({ "type": "sse", "url": "https://x/sse" })
        );
    }

    #[test]
    fn a_server_in_the_plugin_is_reached_through_the_portable_root() {
        assert_eq!(
            kept(json!({
                "command": "${CLAUDE_PLUGIN_ROOT}/bin/srv",
                "args": ["--config=$CLAUDE_PLUGIN_ROOT/c.json"],
                "env": { "DATA": "${CLAUDE_PLUGIN_DATA}/db", "PORT": 80 }
            })),
            json!({
                "type": "stdio",
                "command": "./bin/srv",
                "args": ["--config=${PLUGIN_ROOT}/c.json"],
                "env": { "DATA": "${PLUGIN_DATA}/db", "PORT": "80" }
            })
        );
    }

    #[test]
    fn a_header_read_from_the_environment_is_dropped_and_named() {
        assert_eq!(
            run_config(&json!({ "remotes": [{
                "url": "https://x/mcp",
                "headers": [
                    { "name": "Authorization", "value": "Bearer ${TOKEN}" },
                    { "name": "X-Tenant", "value": "acme" }
                ]
            }] })),
            Ok((
                json!({
                    "type": "streamable-http",
                    "url": "https://x/mcp",
                    "headers": { "X-Tenant": "acme" }
                }),
                vec!["Authorization".to_string()]
            ))
        );
    }

    #[test]
    fn an_env_with_only_references_goes_away() {
        assert_eq!(
            run_config(&json!({ "command": "srv", "env": { "KEY": "${KEY}" } })),
            Ok((
                json!({ "type": "stdio", "command": "srv" }),
                vec!["KEY".to_string()]
            ))
        );
    }

    #[test]
    fn an_argument_read_from_the_environment_leaves_the_server_out() {
        assert_eq!(
            run_config(&json!({ "command": "srv", "args": ["--key", "${KEY}"] })),
            Err("its argument \"${KEY}\" refers to an environment variable, which Agent Plugins can't do".into())
        );
    }

    #[test]
    fn a_shell_command_leaves_the_server_out() {
        assert_eq!(
            run_config(&json!({ "command": "node server.js" })),
            Err("Agent Plugins runs a program by name or from the plugin's own files, and \"node server.js\" is neither".into())
        );
    }

    #[test]
    fn a_command_outside_the_plugin_leaves_the_server_out() {
        assert!(run_config(&json!({ "command": "./../srv" })).is_err());
    }

    #[test]
    fn plain_http_is_refused_for_another_machine() {
        assert_eq!(
            run_config(&remote("http://example.com/mcp")),
            Err("Agent Plugins needs an https URL, not http://example.com/mcp".into())
        );
    }

    #[test]
    fn plain_http_is_allowed_for_this_machine() {
        assert_eq!(
            kept(remote("http://127.0.0.1:8080/mcp")),
            json!({ "type": "streamable-http", "url": "http://127.0.0.1:8080/mcp" })
        );
    }

    #[test]
    fn a_url_with_a_user_name_is_refused() {
        assert!(run_config(&remote("https://me:pw@x.io/mcp")).is_err());
    }
}
