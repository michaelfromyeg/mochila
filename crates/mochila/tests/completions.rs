//! `mochila completions`, loaded into a real bash. PowerShell's script is checked by
//! packaging/windows/smoke.ps1.
#![cfg(unix)]

use std::process::Command;

/// What bash offers for the last of `words` once it has loaded mochila's script.
fn bash_offers(words: &[&str]) -> Vec<String> {
    let script = r#"
        eval "$("$MOCHILA" completions bash)"
        COMP_WORDS=("$@")
        COMP_CWORD=$(($# - 1))
        _mochila mochila "${COMP_WORDS[COMP_CWORD]}" "${COMP_WORDS[COMP_CWORD - 1]}"
        printf '%s\n' "${COMPREPLY[@]}"
    "#;
    let out = Command::new("bash")
        .args(["--norc", "-c", script, "bash"])
        .args(words)
        .env("MOCHILA", env!("CARGO_BIN_EXE_mochila"))
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let stdout = String::from_utf8(out.stdout).unwrap();
    stdout.lines().map(String::from).collect()
}

#[test]
fn bash_completes_a_command() {
    assert_eq!(bash_offers(&["mochila", "una"]), ["unapply"]);
}

#[test]
fn bash_completes_a_nested_command() {
    assert_eq!(bash_offers(&["mochila", "marketplace", "rem"]), ["remove"]);
}

#[test]
fn bash_completes_a_flag() {
    assert_eq!(bash_offers(&["mochila", "apply", "--dr"]), ["--dry-run"]);
}

#[test]
fn bash_offers_the_scopes_apply_takes() {
    assert_eq!(
        bash_offers(&["mochila", "apply", "--scope", ""]),
        ["user", "project", "local"]
    );
}

#[test]
fn bash_offers_the_scopes_install_takes() {
    assert_eq!(
        bash_offers(&["mochila", "install", "--scope", ""]),
        ["user", "project"]
    );
}

/// Packages install the same binary as `moch`.
#[test]
fn bash_completes_the_short_name_too() {
    let out = Command::new("bash")
        .args([
            "--norc",
            "-c",
            r#"eval "$("$MOCHILA" completions bash)"; complete -p moch"#,
        ])
        .env("MOCHILA", env!("CARGO_BIN_EXE_mochila"))
        .output()
        .unwrap();

    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(stdout.contains("-F _mochila"), "{stdout}");
}
