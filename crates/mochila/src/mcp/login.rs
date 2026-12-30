//! `mochila mcp login`: the browser sign-in, with a one-shot local server for its redirect.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Command, Stdio};
use std::time::Duration;

use rmcp::transport::auth::{AuthError, AuthorizationRequest, OAuthState};

use super::store::{Protection, Store};
use super::{block_on, server_url};
use crate::core::diagnostics::{Error, Result};

/// How long to wait for the user to finish in the browser.
const WAIT: Duration = Duration::from_secs(300);

pub struct LoginOptions<'a> {
    pub url: &'a str,
    /// A client registered with the server by hand, for one that doesn't register clients.
    pub client_id: Option<&'a str>,
    pub scopes: Vec<String>,
    pub open_browser: bool,
    pub protection: Protection,
}

/// Sign in to a server and store the tokens. `show_url` gets the page to sign in at.
pub fn login(options: &LoginOptions, show_url: impl Fn(&str)) -> Result<()> {
    let url = server_url(options.url)?;
    let store = Store::new(&url).protect(options.protection).map_err(|e| {
        Error::msg(format!(
            "{e}; to keep this sign-in in a file that isn't encrypted, pass --insecure-storage"
        ))
    })?;
    // Bound first, since the redirect address names its port.
    let listener = TcpListener::bind(("127.0.0.1", 0))?;
    let redirect = format!(
        "http://127.0.0.1:{}/callback",
        listener.local_addr()?.port()
    );

    let mut request = AuthorizationRequest::new(&redirect)
        .with_client_name("mochila")
        .with_initial_scope_selection()
        .with_scopes(options.scopes.iter().cloned());
    if let Some(id) = options.client_id {
        request = request.with_preregistered_client(id);
    }

    block_on(async {
        let mut state = OAuthState::new(url.clone(), None).await.map_err(explain)?;
        if let OAuthState::Unauthorized(manager) = &mut state {
            manager.set_credential_store(store);
        }
        state.start_authorization(request).await.map_err(explain)?;
        let page = state.get_authorization_url().await.map_err(explain)?;
        // The server chose this address, and opening one runs whatever handles it, so
        // only a web page will do.
        let expected_state = server_url(&page)?
            .query_pairs()
            .find_map(|(name, value)| (name == "state").then(|| value.into_owned()))
            .ok_or_else(|| Error::msg("the sign-in address has no state"))?;
        show_url(&page);
        if options.open_browser {
            open_browser(&page);
        }
        let waiting =
            tokio::task::spawn_blocking(move || wait_for_redirect(&listener, &expected_state));
        let query = tokio::time::timeout(WAIT, waiting)
            .await
            .map_err(|_| Error::msg("nobody signed in within 5 minutes; run it again"))?
            .map_err(|e| Error::msg(e.to_string()))??;
        state
            .handle_callback_url(&format!("{redirect}?{query}"))
            .await
            .map_err(explain)
    })
}

fn explain(e: AuthError) -> Error {
    match e {
        AuthError::NoAuthorizationSupport => {
            Error::msg("this server doesn't ask for a sign-in, or doesn't say where to do it")
        }
        AuthError::RegistrationFailed(why) => Error::msg(format!(
            "the server didn't register mochila as a client ({why}); register one with it by hand and pass --client-id"
        )),
        e => Error::msg(e.to_string()),
    }
}

/// The query of the browser's request to `/callback`, known by the `state` this sign-in
/// sent. Other requests (a favicon, another program's) get a 404.
fn wait_for_redirect(listener: &TcpListener, expected_state: &str) -> io::Result<String> {
    loop {
        let (mut stream, _) = listener.accept()?;
        stream.set_read_timeout(Some(Duration::from_secs(5)))?;
        let Ok(target) = request_target(&stream) else {
            continue;
        };
        if let Some(query) = target.strip_prefix("/callback?")
            && has_state(query, expected_state)
        {
            let failed = query.split('&').any(|p| p.starts_with("error="));
            let message = if failed {
                "Sign-in failed. The terminal says why."
            } else {
                "You can close this tab and go back to the terminal."
            };
            // The sign-in counts even if the browser has already gone.
            let _ = respond(&mut stream, "200 OK", message);
            return Ok(query.to_string());
        }
        let _ = respond(&mut stream, "404 Not Found", "Not found.");
    }
}

fn has_state(query: &str, expected: &str) -> bool {
    reqwest::Url::parse(&format!("http://localhost/?{query}")).is_ok_and(|url| {
        url.query_pairs()
            .any(|(name, value)| name == "state" && value == expected)
    })
}

/// The path and query of a request, read up to the end of its headers.
fn request_target(stream: &TcpStream) -> io::Result<String> {
    const LIMIT: u64 = 64 * 1024;
    let mut lines = BufReader::new(stream.take(LIMIT)).lines();
    let first = lines.next().unwrap_or_else(|| Ok(String::new()))?;
    for line in lines {
        if line?.is_empty() {
            break;
        }
    }
    Ok(first.split(' ').nth(1).unwrap_or_default().to_string())
}

fn respond(stream: &mut TcpStream, status: &str, message: &str) -> io::Result<()> {
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{message}",
        message.len()
    )
}

/// Open a page in the user's browser. The page's address is printed too, so a machine
/// without one is fine.
fn open_browser(page: &str) {
    let mut command = if cfg!(target_os = "macos") {
        Command::new("open")
    } else if cfg!(windows) {
        // Not `cmd /c start`, which would run what follows an `&` in the address.
        let mut c = Command::new("rundll32");
        c.arg("url.dll,FileProtocolHandler");
        c
    } else {
        Command::new("xdg-open")
    };
    let _ = command
        .arg(page)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}
