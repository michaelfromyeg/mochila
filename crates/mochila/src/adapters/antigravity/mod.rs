//! Google Antigravity: plugins for its CLI (`agy`), and its config for `mochila apply`.

pub mod config;
mod plugin;
mod setup;
mod translate;

pub use plugin::Antigravity;

use crate::kit::HarnessCompat;

/// The agy versions mochila's Antigravity formats were verified against: 1.5.27 and
/// 1.6.6 signed in (`mochila eval fixtures/eval-probe`), and 1.6.3 signed out (`agy plugin
/// validate --strict`, install, list and uninstall).
/// Bump when re-verified.
pub static COMPAT: HarnessCompat = HarnessCompat {
    name: "Antigravity CLI",
    version_command: Some("agy --version"),
    range: ">=1.5.27 <1.7.0",
    marketplace: None,
};
