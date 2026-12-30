//! The key that encrypts the sign-ins, kept in the system's keychain: Keychain on macOS,
//! Credential Manager on Windows, the Secret Service (GNOME Keyring, KWallet) on Linux.
//!
//! The keychain holds only the key, since Windows limits an entry to 2560 bytes and some
//! servers' tokens are longer.

use std::io;
use std::sync::OnceLock;

use aws_lc_rs::aead::{AES_256_GCM, Aad, NONCE_LEN, Nonce, RandomizedNonceKey};
use base64::Engine;
use base64::prelude::BASE64_STANDARD;

const SERVICE: &str = "mochila";
const ACCOUNT: &str = "mcp-sign-ins";

#[derive(Clone, Copy)]
pub(super) struct Key([u8; 32]);

/// The stored key, read once per process: each read of a macOS keychain may ask the user.
static STORED: OnceLock<Key> = OnceLock::new();

impl Key {
    /// The key from the keychain.
    pub(super) fn stored() -> io::Result<Key> {
        Key::get(|| {
            Err(io::Error::other(
                "the key to the stored sign-ins isn't in the system's keychain any more",
            ))
        })
    }

    /// The key from the keychain, made and stored there the first time. Callers hold a
    /// lock, so two first sign-ins don't each store their own.
    pub(super) fn stored_or_new() -> io::Result<Key> {
        Key::get(|| {
            let mut key = [0; 32];
            getrandom::fill(&mut key).map_err(io::Error::other)?;
            entry()?.set_secret(&key).map_err(unavailable)?;
            Ok(Key(key))
        })
    }

    fn get(missing: fn() -> io::Result<Key>) -> io::Result<Key> {
        if let Some(key) = STORED.get() {
            return Ok(*key);
        }
        // On a thread of its own: the Linux client blocks on async work, which the
        // caller's runtime doesn't allow on its thread.
        let key = std::thread::spawn(move || match entry()?.get_secret() {
            Ok(secret) => secret.try_into().map(Key).map_err(|_| {
                io::Error::other("the key in the system's keychain isn't one mochila stored")
            }),
            Err(keyring::Error::NoEntry) => missing(),
            Err(e) => Err(unavailable(e)),
        })
        .join()
        .map_err(|_| io::Error::other("reading the system's keychain failed"))??;
        Ok(*STORED.get_or_init(|| key))
    }

    /// Encrypt `plain`, tied to `context`: it opens only with the same one.
    pub(super) fn seal(&self, context: &str, plain: &[u8]) -> io::Result<String> {
        let mut data = plain.to_vec();
        let nonce = self
            .cipher()?
            .seal_in_place_append_tag(Aad::from(context), &mut data)
            .map_err(io::Error::other)?;
        Ok(BASE64_STANDARD.encode([nonce.as_ref().as_slice(), &data].concat()))
    }

    /// Decrypt what `seal` returned.
    pub(super) fn open(&self, context: &str, sealed: &str) -> io::Result<Vec<u8>> {
        let damaged = || io::Error::other("it can't be decrypted with the key in the keychain");
        let bytes = BASE64_STANDARD.decode(sealed).map_err(|_| damaged())?;
        let (nonce, data) = bytes.split_first_chunk::<NONCE_LEN>().ok_or_else(damaged)?;
        let mut data = data.to_vec();
        let plain = self
            .cipher()?
            .open_in_place(
                Nonce::assume_unique_for_key(*nonce),
                Aad::from(context),
                &mut data,
            )
            .map_err(|_| damaged())?;
        Ok(plain.to_vec())
    }

    fn cipher(&self) -> io::Result<RandomizedNonceKey> {
        RandomizedNonceKey::new(&AES_256_GCM, &self.0).map_err(io::Error::other)
    }
}

fn entry() -> io::Result<keyring::Entry> {
    if let Err(e) = keyring::Entry::store_status() {
        return Err(unavailable(e));
    }
    keyring::Entry::new(SERVICE, ACCOUNT).map_err(unavailable)
}

fn unavailable(e: impl std::fmt::Display) -> io::Error {
    io::Error::other(format!("can't use the system's keychain ({e})"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sealed_secret_opens_with_its_key() {
        let key = Key([7; 32]);
        let sealed = key.seal("https://a.example/mcp", b"token").unwrap();
        assert_eq!(
            key.open("https://a.example/mcp", &sealed).unwrap(),
            b"token"
        );
    }

    #[test]
    fn another_key_does_not_open_it() {
        let sealed = Key([7; 32])
            .seal("https://a.example/mcp", b"token")
            .unwrap();
        assert!(Key([8; 32]).open("https://a.example/mcp", &sealed).is_err());
    }

    /// So a sign-in copied over another server's file isn't sent to that server.
    #[test]
    fn it_does_not_open_for_another_server() {
        let key = Key([7; 32]);
        let sealed = key.seal("https://a.example/mcp", b"token").unwrap();
        assert!(key.open("https://b.example/mcp", &sealed).is_err());
    }
}
