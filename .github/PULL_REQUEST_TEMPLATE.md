## What changed

<!-- Summarize the key changes and affected modules or packages. -->

## Why

<!-- Explain the problem solved or goal achieved. Link related issues (e.g. Fixes #123 or Part of #1). -->

## How to verify

<!-- Describe steps to reproduce or verify, and check what you ran. -->

- [ ] `python3 scripts/check-rune-pins.py`
- [ ] `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked`
- [ ] `cargo check --release --locked` and `cargo check --release --tests --locked`
- [ ] `tests/render.sh` (for UI or layout changes)
- [ ] `nix flake check` / Linux packaging checks (when changing `flake.nix`, dependencies, `packaging/`, or tracked assets)

**Platforms verified:**

- [ ] Linux
- [ ] Windows
- [ ] macOS

## Screenshots

<!-- Optional for non-UI changes. Delete this section if it does not apply.
     For UI changes, use headless captures from `--demo` or a `--scene`.
     Never attach screenshots containing personal server data, tokens, or signed URLs. -->

### Before

### After

## Notes

<!-- Risks, follow-up items, or alternatives considered. Delete if none. -->

<!--
Apply one `changelog:*` label for generated release notes:
  changelog:breaking | changelog:feature | changelog:bugfix | changelog:performance
  changelog:improvement | changelog:documentation | changelog:other | changelog:skip
Optionally add a platform label:
  platform:linux | platform:windows | platform:macos
-->
