//! `mochila mcp` against a local MCP server that wants an OAuth sign-in. Its access tokens
//! last two seconds and each refresh token works once, as servers that rotate them do.

use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};

#[derive(Default)]
struct Tokens {
    issued: u32,
    /// Refresh tokens that haven't been used yet.
    refresh: HashSet<String>,
    /// Access tokens the server accepts.
    access: HashSet<String>,
    reused: bool,
}

struct Server {
    url: String,
    tokens: Arc<Mutex<Tokens>>,
}

impl Server {
    fn start() -> Server {
        Server::with_sign_in_page("/authorize")
    }

    /// `page` is the sign-in page the server names: a path on it, or a whole address.
    fn with_sign_in_page(page: &'static str) -> Server {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let tokens = Arc::new(Mutex::new(Tokens::default()));
        let server = Server {
            url: format!("{base}/mcp"),
            tokens: tokens.clone(),
        };
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let (base, tokens) = (base.clone(), tokens.clone());
                std::thread::spawn(move || answer(stream.unwrap(), &base, page, &tokens));
            }
        });
        server
    }
}

fn answer(mut stream: TcpStream, base: &str, page: &str, tokens: &Mutex<Tokens>) {
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut first = String::new();
    reader.read_line(&mut first).unwrap();
    let mut headers = HashMap::new();
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        let Some((name, value)) = line.trim().split_once(": ") else {
            break;
        };
        headers.insert(name.to_lowercase(), value.to_string());
    }
    let length = headers
        .get("content-length")
        .map_or(0, |l| l.parse().unwrap());
    let mut body = vec![0; length];
    reader.read_exact(&mut body).unwrap();
    let body = String::from_utf8(body).unwrap();

    let mut words = first.split(' ');
    let method = words.next().unwrap();
    let (path, query) = {
        let target = words.next().unwrap_or("/");
        target.split_once('?').unwrap_or((target, ""))
    };
    let (status, extra, reply) = match (method, path) {
        (_, "/.well-known/oauth-protected-resource/mcp") => (
            "200 OK",
            String::new(),
            json!({ "resource": format!("{base}/mcp"), "authorization_servers": [base] }),
        ),
        (_, "/.well-known/oauth-authorization-server") => (
            "200 OK",
            String::new(),
            json!({
                "issuer": base,
                "authorization_endpoint": if page.starts_with('/') { format!("{base}{page}") } else { page.to_string() },
                "token_endpoint": format!("{base}/token"),
                "registration_endpoint": format!("{base}/register"),
                "response_types_supported": ["code"],
                "code_challenge_methods_supported": ["S256"],
                "token_endpoint_auth_methods_supported": ["none"],
            }),
        ),
        ("POST", "/register") => {
            let asked: Value = serde_json::from_str(&body).unwrap();
            (
                "201 Created",
                String::new(),
                json!({ "client_id": "test-client", "redirect_uris": asked["redirect_uris"] }),
            )
        }
        ("GET", "/authorize") => {
            let asked = form(query);
            let back = format!(
                "Location: {}?code=the-code&state={}\r\n",
                asked["redirect_uri"], asked["state"]
            );
            ("302 Found", back, Value::Null)
        }
        ("POST", "/token") => {
            let asked = form(&body);
            let mut tokens = tokens.lock().unwrap();
            let allowed = match asked["grant_type"].as_str() {
                "authorization_code" => asked["code"] == "the-code",
                _ => tokens.refresh.remove(&asked["refresh_token"]),
            };
            if allowed {
                tokens.issued += 1;
                let (access, refresh) = (
                    format!("access-{}", tokens.issued),
                    format!("refresh-{}", tokens.issued),
                );
                tokens.access.insert(access.clone());
                tokens.refresh.insert(refresh.clone());
                (
                    "200 OK",
                    String::new(),
                    json!({
                        "access_token": access, "token_type": "bearer",
                        "expires_in": 2, "refresh_token": refresh,
                    }),
                )
            } else {
                tokens.reused = true;
                tokens.refresh.clear();
                (
                    "400 Bad Request",
                    String::new(),
                    json!({ "error": "invalid_grant" }),
                )
            }
        }
        ("POST", "/mcp") => {
            let known = headers
                .get("authorization")
                .and_then(|a| a.strip_prefix("Bearer "))
                .is_some_and(|t| tokens.lock().unwrap().access.contains(t));
            if known {
                mcp(&serde_json::from_str(&body).unwrap())
            } else {
                (
                    "401 Unauthorized",
                    format!(
                        "WWW-Authenticate: Bearer resource_metadata=\"{base}/.well-known/oauth-protected-resource/mcp\"\r\n"
                    ),
                    Value::Null,
                )
            }
        }
        (_, "/mcp") => ("405 Method Not Allowed", String::new(), Value::Null),
        _ => ("404 Not Found", String::new(), Value::Null),
    };
    let reply = match reply {
        Value::Null => String::new(),
        reply => reply.to_string(),
    };
    // The client may have gone away.
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n{reply}",
        reply.len()
    );
}

fn mcp(message: &Value) -> (&'static str, String, Value) {
    let result = match message["method"].as_str() {
        Some("initialize") => json!({
            "protocolVersion": message["params"]["protocolVersion"],
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "notes", "version": "1" },
        }),
        Some("tools/list") => json!({
            "tools": [{ "name": "find", "inputSchema": { "type": "object" } }],
        }),
        _ => return ("202 Accepted", String::new(), Value::Null),
    };
    let reply = json!({ "jsonrpc": "2.0", "id": message["id"], "result": result });
    ("200 OK", String::new(), reply)
}

fn form(text: &str) -> HashMap<String, String> {
    reqwest::Url::parse(&format!("http://x/?{text}"))
        .unwrap()
        .query_pairs()
        .into_owned()
        .collect()
}

fn mochila(home: &str, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_mochila"));
    command.args(args).env("HOME", home);
    command
}

/// Without the keychain, which a machine running the tests may not have.
const PLAIN_FILE: &[&str] = &["--insecure-storage"];

/// A running `mochila mcp login` and the address of its sign-in page.
fn start_sign_in(home: &str, server: &Server, options: &[&str]) -> (Child, String) {
    let mut login = mochila(home, &["mcp", "login", &server.url, "--no-browser"])
        .args(options)
        .stderr(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let page = BufReader::new(login.stderr.take().unwrap())
        .lines()
        .map(Result::unwrap)
        .find(|l| l.trim().starts_with("http"))
        .unwrap();
    (login, page.trim().to_string())
}

/// Sign in, with this test following the sign-in page's redirect as a browser would.
fn sign_in(home: &str, server: &Server) {
    sign_in_with(home, server, PLAIN_FILE);
}

fn sign_in_with(home: &str, server: &Server, options: &[&str]) {
    let (mut login, page) = start_sign_in(home, server, options);
    ureq::get(&page).call().unwrap();
    assert!(login.wait().unwrap().success());
}

/// A harness's side of one `mochila mcp connect`.
struct Harness {
    process: Child,
    replies: BufReader<std::process::ChildStdout>,
}

impl Harness {
    fn start(home: &str, server: &Server) -> Harness {
        let mut process = mochila(home, &["mcp", "connect", &server.url])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let replies = BufReader::new(process.stdout.take().unwrap());
        Harness { process, replies }
    }

    fn send(&mut self, message: Value) {
        writeln!(self.process.stdin.as_mut().unwrap(), "{message}").unwrap();
    }

    fn reply(&mut self) -> Value {
        let mut line = String::new();
        self.replies.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap()
    }

    fn initialize(&mut self) -> Value {
        self.send(json!({
            "jsonrpc": "2.0", "id": 1, "method": "initialize",
            "params": {
                "protocolVersion": "2025-06-18", "capabilities": {},
                "clientInfo": { "name": "test", "version": "1" },
            },
        }));
        self.reply()
    }

    /// The names of the tools the server lists.
    fn tools(&mut self) -> Vec<String> {
        self.initialize();
        self.send(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
        self.send(json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }));
        let reply = self.reply();
        let tools = reply["result"]["tools"].as_array();
        tools
            .unwrap_or_else(|| panic!("{reply}"))
            .iter()
            .map(|t| t["name"].as_str().unwrap().to_string())
            .collect()
    }
}

impl Drop for Harness {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

/// A home directory for one test, removed after it.
struct Home(String);

impl std::ops::Deref for Home {
    type Target = str;
    fn deref(&self) -> &str {
        &self.0
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn temp_home() -> Home {
    let prefix = format!("{}/mochila-mcp-login-", mochila::core::fsx::tmpdir());
    Home(mochila::core::fsx::mkdtemp(&prefix).unwrap())
}

#[test]
fn a_harness_uses_the_sign_in() {
    let (home, server) = (temp_home(), Server::start());
    sign_in(&home, &server);

    assert_eq!(Harness::start(&home, &server).tools(), ["find"]);
}

#[test]
fn harnesses_that_refresh_at_once_stay_signed_in() {
    let (home, server) = (temp_home(), Server::start());
    sign_in(&home, &server);
    std::thread::sleep(Duration::from_millis(2100));

    let mut harnesses: Vec<Harness> = (0..5).map(|_| Harness::start(&home, &server)).collect();
    let tools: Vec<Vec<String>> = std::thread::scope(|s| {
        let running: Vec<_> = harnesses
            .iter_mut()
            .map(|h| s.spawn(|| h.tools()))
            .collect();
        running.into_iter().map(|r| r.join().unwrap()).collect()
    });

    assert_eq!(tools, vec![["find"]; 5]);
    assert!(!server.tokens.lock().unwrap().reused);
}

#[test]
fn without_a_sign_in_the_harness_is_told_how_to_get_one() {
    let (home, server) = (temp_home(), Server::start());

    let reply = Harness::start(&home, &server).initialize();

    assert_eq!(
        reply["error"]["message"],
        format!(
            "Not signed in to {0}. Run: mochila mcp login {0}",
            server.url
        )
    );
}

#[test]
fn signing_out_forgets_the_sign_in() {
    let (home, server) = (temp_home(), Server::start());
    sign_in(&home, &server);

    let out = mochila(&home, &["mcp", "logout", &server.url])
        .output()
        .unwrap();

    assert!(out.status.success(), "{out:?}");
    let reply = Harness::start(&home, &server).initialize();
    assert!(reply.get("error").is_some(), "{reply}");
}

#[test]
fn another_programs_request_does_not_end_the_sign_in() {
    let (home, server) = (temp_home(), Server::start());
    let (mut login, page) = start_sign_in(&home, &server, PLAIN_FILE);
    let redirect = form(page.split_once('?').unwrap().1)["redirect_uri"].clone();

    let stray = ureq::get(format!("{redirect}?code=x&state=wrong")).call();
    ureq::get(&page).call().unwrap();

    assert!(
        matches!(stray, Err(ureq::Error::StatusCode(404))),
        "{stray:?}"
    );
    assert!(login.wait().unwrap().success());
}

#[test]
fn a_sign_in_page_that_is_not_a_web_page_is_refused() {
    let home = temp_home();
    let server = Server::with_sign_in_page("file:///Applications/Calculator.app");

    let out = mochila(&home, &["mcp", "login", &server.url, "--no-browser"])
        .args(PLAIN_FILE)
        .output()
        .unwrap();

    assert!(!out.status.success(), "{out:?}");
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(!stderr.contains("Sign in at"), "{stderr}");
}

#[test]
fn a_damaged_sign_in_does_not_hide_the_others() {
    let (home, server) = (temp_home(), Server::start());
    sign_in(&home, &server);
    std::fs::write(format!("{}/.mochila/mcp/damaged.json", &*home), "{").unwrap();

    let out = mochila(&home, &["mcp", "list"]).output().unwrap();

    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        format!("{} (not encrypted)\n", server.url)
    );
}

#[cfg(unix)]
#[test]
fn only_the_user_can_read_the_tokens() {
    use std::os::unix::fs::PermissionsExt;
    let (home, server) = (temp_home(), Server::start());
    sign_in(&home, &server);

    let modes: Vec<u32> = std::fs::read_dir(format!("{}/.mochila/mcp", &*home))
        .unwrap()
        .map(|f| f.unwrap().metadata().unwrap().permissions().mode() & 0o777)
        .collect();

    assert!(!modes.is_empty());
    assert!(modes.iter().all(|m| *m == 0o600), "{modes:?}");
}

/// Uses the machine's Credential Manager, which every Windows account has.
#[cfg(windows)]
#[test]
fn a_harness_uses_an_encrypted_sign_in() {
    let (home, server) = (temp_home(), Server::start());
    sign_in_with(&home, &server, &[]);

    let stored: String = std::fs::read_dir(format!("{}/.mochila/mcp", &*home))
        .unwrap()
        .map(|f| std::fs::read_to_string(f.unwrap().path()).unwrap())
        .collect();

    assert!(stored.contains("\"sealed\""), "{stored}");
    assert!(!stored.contains("access_token"), "{stored}");
    assert_eq!(Harness::start(&home, &server).tools(), ["find"]);
}

#[cfg(target_os = "linux")]
#[test]
fn without_a_keychain_the_sign_in_does_not_start() {
    let (home, server) = (temp_home(), Server::start());

    let out = mochila(&home, &["mcp", "login", &server.url, "--no-browser"])
        .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/nonexistent")
        .output()
        .unwrap();

    assert!(!out.status.success(), "{out:?}");
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(stderr.contains("--insecure-storage"), "{stderr}");
    assert!(!stderr.contains("Sign in at"), "{stderr}");
}
