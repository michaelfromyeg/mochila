//! `mochila mcp`: one sign-in per remote MCP server, shared by every harness.

use serde_json::{Value, json};

use super::log;
use crate::core::diagnostics::Result;
use crate::mcp::{self, LoginOptions, Protection};

pub(super) fn login(
    url: &str,
    client_id: Option<&str>,
    scopes: Vec<String>,
    no_browser: bool,
    insecure_storage: bool,
) -> Result<()> {
    let options = LoginOptions {
        url,
        client_id,
        scopes,
        open_browser: !no_browser,
        protection: if insecure_storage {
            Protection::PlainFile
        } else {
            Protection::Encrypted
        },
    };
    mcp::login(&options, |page| {
        log::warn(&format!("Sign in at:\n  {page}"));
    })?;
    log::info(&format!("Signed in to {url}"));
    Ok(())
}

pub(super) fn logout(url: &str) -> Result<()> {
    if mcp::sign_out(url)? {
        log::info(&format!("Forgot the sign-in for {url}"));
    } else {
        log::info(&format!("Not signed in to {url}"));
    }
    Ok(())
}

pub(super) fn list() -> Result<()> {
    let (sign_ins, problems) = mcp::sign_ins()?;
    for problem in problems {
        log::warn(&format!("! can't read {problem}"));
    }
    let urls: Vec<Value> = sign_ins
        .iter()
        .map(|s| json!({ "url": s.url, "encrypted": s.protection == Protection::Encrypted }))
        .collect();
    log::data(&Value::Array(urls));
    if sign_ins.is_empty() {
        log::info("Not signed in to any MCP server. Sign in with: mochila mcp login <url>");
    }
    for sign_in in sign_ins {
        match sign_in.protection {
            Protection::Encrypted => log::info(&sign_in.url),
            Protection::PlainFile => log::info(&format!("{} (not encrypted)", sign_in.url)),
        }
    }
    Ok(())
}
