//! The sign-ins, one private file per server in `~/.weft/mcp`.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};

use async_trait::async_trait;
use rmcp::transport::auth::{
    AuthError, CredentialRefreshGuard, CredentialStore, StoredCredentials,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::server_url;
use crate::core::diagnostics::Result;
use crate::path;

/// A stored sign-in, as its file holds it.
#[derive(Serialize, Deserialize)]
struct Entry {
    url: String,
    credentials: StoredCredentials,
}

/// A server that is signed in to.
#[derive(Debug, Clone, PartialEq)]
pub struct SignIn {
    pub url: String,
}

fn dir() -> String {
    path::join2(&crate::core::home(), ".weft/mcp")
}

/// One server's sign-in.
#[derive(Clone)]
pub(super) struct Store {
    url: String,
    file: String,
    lock: String,
}

impl Store {
    pub(super) fn new(url: &reqwest::Url) -> Self {
        let digest = Sha256::digest(url.as_str().as_bytes());
        let key: String = digest[..8].iter().map(|b| format!("{b:02x}")).collect();
        Store {
            url: url.to_string(),
            file: path::join2(&dir(), &format!("{key}.json")),
            lock: path::join2(&dir(), &format!("{key}.lock")),
        }
    }

    pub(super) fn read(&self) -> io::Result<Option<StoredCredentials>> {
        match fs::read(&self.file) {
            Ok(bytes) => {
                let entry: Entry = serde_json::from_slice(&bytes)?;
                Ok(Some(entry.credentials))
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// Replace the file in one step, so a reader never sees half of it.
    fn write(&self, credentials: StoredCredentials) -> io::Result<()> {
        create_private_dir(&dir())?;
        let entry = Entry {
            url: self.url.clone(),
            credentials,
        };
        let partial = format!("{}.{}", self.file, std::process::id());
        let mut file = private().truncate(true).open(&partial)?;
        file.write_all(&serde_json::to_vec_pretty(&entry)?)?;
        file.sync_all()?;
        fs::rename(&partial, &self.file)
    }

    /// Remove the sign-in; whether there was one.
    fn remove(&self) -> io::Result<bool> {
        match fs::remove_file(&self.file) {
            Ok(()) => Ok(true),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(e),
        }
    }

    /// Wait for every other process using this sign-in to finish refreshing it. Held until
    /// the file is dropped.
    fn wait_for_lock(&self) -> io::Result<File> {
        create_private_dir(&dir())?;
        let file = private().open(&self.lock)?;
        file.lock()?;
        Ok(file)
    }
}

/// Options for a file only the user can read.
fn private() -> OpenOptions {
    let mut options = OpenOptions::new();
    options.write(true).create(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options
}

fn create_private_dir(dir: &str) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    #[cfg(unix)]
    fs::set_permissions(dir, std::os::unix::fs::PermissionsExt::from_mode(0o700))?;
    Ok(())
}

fn store_error(e: impl std::fmt::Display) -> AuthError {
    AuthError::CredentialStoreError(e.to_string())
}

#[async_trait]
impl CredentialStore for Store {
    async fn load(&self) -> std::result::Result<Option<StoredCredentials>, AuthError> {
        self.read().map_err(store_error)
    }

    async fn save(&self, credentials: StoredCredentials) -> std::result::Result<(), AuthError> {
        self.write(credentials).map_err(store_error)
    }

    async fn clear(&self) -> std::result::Result<(), AuthError> {
        self.remove().map(|_| ()).map_err(store_error)
    }

    async fn acquire_refresh_guard(
        &self,
    ) -> std::result::Result<Option<CredentialRefreshGuard>, AuthError> {
        let store = self.clone();
        let file = tokio::task::spawn_blocking(move || store.wait_for_lock())
            .await
            .map_err(store_error)?
            .map_err(store_error)?;
        Ok(Some(CredentialRefreshGuard::new(file)))
    }
}

/// Every server signed in to, by URL, and what's wrong with each file that can't be read.
pub fn sign_ins() -> Result<(Vec<SignIn>, Vec<String>)> {
    let entries = match fs::read_dir(dir()) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Default::default()),
        Err(e) => return Err(e.into()),
    };
    let (mut found, mut problems) = (Vec::new(), Vec::new());
    for entry in entries {
        let path = entry?.path();
        if path.extension().is_none_or(|e| e != "json") {
            continue;
        }
        match fs::read(&path).and_then(|b| Ok(serde_json::from_slice::<Entry>(&b)?)) {
            Ok(entry) => found.push(SignIn { url: entry.url }),
            Err(e) => problems.push(format!("{}: {e}", path.display())),
        }
    }
    found.sort_by(|a, b| a.url.cmp(&b.url));
    Ok((found, problems))
}

/// Forget a server's sign-in; whether there was one.
pub fn sign_out(url: &str) -> Result<bool> {
    let store = Store::new(&server_url(url)?);
    let _lock = store.wait_for_lock()?;
    Ok(store.remove()?)
}
