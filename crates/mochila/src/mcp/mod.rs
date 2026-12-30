//! One sign-in per remote MCP server, shared by every harness. `mochila mcp login <url>`
//! signs in and keeps the tokens; each harness then launches `mochila mcp connect <url>`, a
//! stdio server that passes messages to the remote one with that sign-in.
//!
//! There is no daemon: every harness runs its own `connect`, and they share the stored
//! tokens. Refreshes hold a file lock, since a server that rotates refresh tokens accepts
//! each one once.

mod connect;
mod key;
mod login;
mod store;

pub use connect::connect;
pub use login::{LoginOptions, login};
pub use store::{Protection, SignIn, sign_ins, sign_out};

use rmcp::transport::auth::{AuthError, AuthorizationManager};

use crate::core::diagnostics::{Error, Result};

/// The command a harness runs for a server whose sign-in is shared.
pub fn connect_command(url: &str) -> (String, Vec<String>) {
    (
        "mochila".into(),
        vec!["mcp".into(), "connect".into(), url.into()],
    )
}

/// A server's URL, normalized so one server has one sign-in.
fn server_url(url: &str) -> Result<reqwest::Url> {
    let mut parsed =
        reqwest::Url::parse(url).map_err(|e| Error::msg(format!("\"{url}\" isn't a URL: {e}")))?;
    let loopback = matches!(parsed.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
    if parsed.scheme() != "https" && !(parsed.scheme() == "http" && loopback) {
        return Err(Error::msg(format!(
            "\"{url}\" must be an https URL, so the sign-in isn't sent in the clear"
        )));
    }
    parsed.set_fragment(None);
    Ok(parsed)
}

/// The OAuth client for a server, over its stored sign-in.
async fn authorization(url: &reqwest::Url) -> std::result::Result<AuthorizationManager, AuthError> {
    let mut manager = AuthorizationManager::new(url.clone()).await?;
    manager.set_credential_store(store::Store::new(url));
    Ok(manager)
}

/// Run async work on this thread.
fn block_on<T>(work: impl Future<Output = Result<T>>) -> Result<T> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let result = runtime.block_on(work);
    // A read of stdin can't be cancelled, and dropping the runtime would wait for it.
    runtime.shutdown_background();
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plain_http_server_is_refused() {
        assert_eq!(
            server_url("http://example.com/mcp")
                .unwrap_err()
                .to_string(),
            "\"http://example.com/mcp\" must be an https URL, so the sign-in isn't sent in the clear"
        );
    }

    #[test]
    fn a_local_http_server_is_allowed() {
        assert_eq!(
            server_url("http://localhost:3000/mcp").unwrap().as_str(),
            "http://localhost:3000/mcp"
        );
    }
}
