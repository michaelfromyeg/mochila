//! `mochila mcp connect`: a stdio MCP server that passes every message to a remote one, with
//! the stored sign-in.

use rmcp::model::{
    ClientJsonRpcMessage, ErrorCode, ErrorData, JsonRpcMessage, ServerJsonRpcMessage,
};
use rmcp::service::{RoleClient, RoleServer};
use rmcp::transport::async_rw::AsyncRwTransport;
use rmcp::transport::auth::{AuthClient, AuthError};
use rmcp::transport::streamable_http_client::{
    StreamableHttpClientTransport, StreamableHttpClientTransportConfig,
};
use rmcp::transport::{Transport, stdio};
use tokio::sync::mpsc;

use super::store::Store;
use super::{authorization, block_on, server_url};
use crate::core::diagnostics::{Error, Result};

/// Serve the MCP server at `url` on stdin and stdout until the harness closes them.
pub fn connect(url: &str) -> Result<()> {
    let url = server_url(url)?;
    block_on(async {
        let config = StreamableHttpClientTransportConfig::with_uri(url.as_str());
        if !Store::new(&url).exists()? {
            // Fine for a server that needs no sign-in; one that does says so.
            return relay(StreamableHttpClientTransport::from_config(config), &url).await;
        }
        let mut manager = authorization(&url).await.map_err(|e| failed(&url, &e))?;
        match manager.initialize_from_store().await {
            Ok(true) => {}
            Ok(false) => return refuse(sign_in_first(&url)).await,
            Err(AuthError::CredentialStoreError(why)) => {
                return refuse(format!(
                    "Can't read the sign-in to {url}: {why}. To sign in again, run: mochila mcp login {url}"
                ))
                .await;
            }
            Err(e) => return Err(failed(&url, &e)),
        }
        let client = AuthClient::new(reqwest::Client::new(), manager);
        relay(
            StreamableHttpClientTransport::with_client(client, config),
            &url,
        )
        .await
    })
}

fn failed(url: &reqwest::Url, e: &AuthError) -> Error {
    Error::msg(format!("{url}: {e}"))
}

fn sign_in_first(url: &reqwest::Url) -> String {
    format!("Not signed in to {url}. Run: mochila mcp login {url}")
}

type Harness = AsyncRwTransport<RoleServer, tokio::io::Stdin, tokio::io::Stdout>;

fn harness() -> Harness {
    let (stdin, stdout) = stdio();
    AsyncRwTransport::new(stdin, stdout)
}

/// Answer the harness's first request with `why`, which it shows as the reason the server
/// failed.
async fn refuse(why: String) -> Result<()> {
    let mut harness = harness();
    while let Some(message) = harness.receive().await {
        if let Some(reply) = error_reply(&message, why.clone()) {
            harness.send(reply).await?;
            break;
        }
    }
    Err(Error::msg(why))
}

/// Pass messages both ways until either side closes.
async fn relay<T>(mut server: T, url: &reqwest::Url) -> Result<()>
where
    T: Transport<RoleClient>,
{
    let mut harness = harness();
    let (failures, mut failed_requests) = mpsc::unbounded_channel::<ServerJsonRpcMessage>();
    // The handshake goes one message at a time; after it, a slow call mustn't hold up the
    // next one.
    let mut ready = false;
    loop {
        tokio::select! {
            message = harness.receive() => {
                let Some(message) = message else {
                    let _ = server.close().await;
                    return Ok(());
                };
                let is_handshake = !ready;
                ready |= matches!(message, JsonRpcMessage::Notification(_));
                let request = message.clone();
                let sending = server.send(message);
                let failures = failures.clone();
                let url = url.clone();
                let send = async move {
                    if let Err(e) = sending.await {
                        let why = explain(&e, &url);
                        eprintln!("{why}");
                        if let Some(reply) = error_reply(&request, why) {
                            // The receiver outlives every send.
                            let _ = failures.send(reply);
                        }
                    }
                };
                if is_handshake {
                    send.await;
                } else {
                    tokio::spawn(send);
                }
            }
            Some(reply) = failed_requests.recv() => harness.send(reply).await?,
            message = server.receive() => match message {
                Some(message) => harness.send(message).await?,
                None => {
                    while let Ok(reply) = failed_requests.try_recv() {
                        harness.send(reply).await?;
                    }
                    return Err(Error::msg(format!("{url} closed the connection")));
                }
            },
        }
    }
}

/// The JSON-RPC error answering a request; nothing for a message that expects no answer.
fn error_reply(message: &ClientJsonRpcMessage, why: String) -> Option<ServerJsonRpcMessage> {
    match message {
        JsonRpcMessage::Request(request) => Some(ServerJsonRpcMessage::error(
            ErrorData::new(ErrorCode::INTERNAL_ERROR, why, None),
            Some(request.id.clone()),
        )),
        _ => None,
    }
}

/// A failed send, with how to sign in when that is what's wrong. The transport wraps the
/// cause in its own error types, so the whole chain is searched.
fn explain(e: &(dyn std::error::Error + 'static), url: &reqwest::Url) -> String {
    let mut text = e.to_string();
    let mut cause = Some(e);
    while let Some(c) = cause {
        if let Some(AuthError::AuthorizationRequired) = c.downcast_ref::<AuthError>() {
            return sign_in_first(url);
        }
        if c.is::<rmcp::transport::streamable_http_client::AuthRequiredError>() {
            return sign_in_first(url);
        }
        cause = c.source();
        if let Some(c) = cause {
            let more = c.to_string();
            if !text.contains(&more) {
                text = format!("{text}: {more}");
            }
        }
    }
    format!("{url}: {text}")
}
