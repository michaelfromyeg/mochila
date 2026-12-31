# Mochila

Mochila compiles one agent plugin (`mochila.yaml` plus skills, MCP `server.json`, sub-agents, hooks, commands, instructions) to every coding-agent harness: plugins and marketplaces with `mochila build`/`install`, or straight into each harness's own config with `mochila apply`. Start with docs/concepts.md and docs/architecture.md.

## Layout

A Cargo workspace. `crates/mochila` is the CLI and library, one module per concern: `schema` (the manifests and their validation) <- `core` (compile, placement, the lockfile, apply) <- `adapters/*` (one per harness), `eval`, `index` <- `cli`. Core never names a concrete adapter; `adapters::registry()` and `adapters::config_adapters()` wire them up, so adding a harness means a new module under `adapters/`, not changes to core. `crates/xtask` holds the golden-corpus runner and the JSON Schema emitter.

## Commands

```sh
cargo xtask check                     # everything CI checks (shellcheck, shfmt if installed)
cargo xtask fix                       # format, clippy's fixes, regenerate docs/cli.md
cargo build -p mochila                   # the CLI, at target/debug/mochila
cargo test -p mochila --lib <name>       # unit tests whose name contains <name>
cargo test -p mochila --test zod         # one differential test file (crates/mochila/tests)
cargo xtask golden <filter>           # golden cases whose group/name contains <filter>
cargo xtask golden --update <filter>  # re-record them; review the diff
pre-commit install                    # once: fmt and shell checks on commit
pre-commit install --hook-type pre-push   # once: cargo xtask check before pushing
```

CI runs `cargo xtask check` on Linux, macOS and Windows, and builds every release binary. The golden corpus is Unix-only; on Windows, `packaging/windows/smoke.ps1` checks the CLI with drive-letter paths instead.

## Conventions

- Conventional commits (`feat:`, `fix:`, `chore:`, ...).
- `docs/` is also the site, which GitHub Pages builds with Jekyll: `index.html`, `_layouts/` and `assets/`. Jekyll reads double braces in a page as code and drops them. When what `import` or `apply` prints changes, re-record the homepage demo with `examples/homepage-demo/record.sh`.
- `docs/cli.md` is generated: change the command definitions, then regenerate it.
- The golden corpus (`golden/cases/*.yaml`, expected output in `golden/expected/`) is the CLI's end-to-end spec. A change to what the CLI prints or writes re-records it (`cargo xtask golden --update <filter>`) in the same PR; review the diff.
- Files mochila writes have one fixed format, which the golden corpus pins: JSON as `JSON.stringify` writes it, YAML as the `yaml` package does, Node path semantics, JavaScript's key order. Helpers for these live in `json`, `yaml`, `path` and `js`; use them rather than serde's defaults.
- Tests run real code against temp directories and real files. Don't mock the thing under test; assert on outputs and resulting files.
- Facts about a harness (file locations, formats, version where a feature arrived) must come from its docs, source or changelog, not memory. Record them in docs/harness-research.md or next to the code that depends on them.
- Each adapter declares the harness version range its format was verified against (`HarnessCompat::range`). Only widen it after verifying against the newer version.

## Releasing

Bump `version` in `crates/mochila/Cargo.toml` (and `npm/mochila-schema/package.json` when the schemas change), re-record the golden corpus and regenerate docs/cli.md, and merge. Then tag the merge commit `vX.Y.Z` and push the tag; `.github/workflows/release.yml` creates the GitHub Release, attaches static binaries for macOS and Linux (arm64 and x64) and Windows (x64), pushes the updated formula to the `michaelfromyeg/homebrew-tap` repo (`brew install michaelfromyeg/tap/mochila`), and publishes the JSON Schemas as `@michaelfromyeg/mochila-schema`. The tap push needs the `HOMEBREW_TAP_TOKEN` secret and npm needs `NPM_TOKEN`.

## Agent config in this repo

This file, `CLAUDE.md` and the Claude hook in `.claude/settings.json` are applied from `mochila.yaml` with `mochila apply --scope project`. Edit this file or `mochila.yaml`, then run `target/debug/mochila apply --scope project` and commit the result with `.mochila/applied.json`. CI fails if they drift.
