## Summary

<!-- Describe what changed and why. Link related issues, e.g. Fixes #123. -->

## Verification

<!-- Keep the checks you ran and delete the rest, or note what you could not run and why. -->

- [ ] `python3 scripts/check-rune-pins.py`
- [ ] `cargo fmt --check`
- [ ] `cargo test --locked -j 1`
- [ ] `cargo clippy --locked -j 1 --all-targets -- -D warnings`
- [ ] `cargo check --release --locked -j 1`
- [ ] `cargo check --release --tests --locked -j 1`
- [ ] `tests/render.sh` (for UI or layout changes)
- [ ] `nix flake check` (when changing `flake.nix`, dependencies, or tracked assets)

## Screenshots

<!-- For UI changes, attach headless captures from `--demo` or a `--scene`. Never use screenshots containing personal server data, tokens, or private media libraries. Remove this section if the change is not visual. -->

## Release notes label

Add one `changelog:*` label so the release notes pick up this PR correctly:

- `changelog:breaking`
- `changelog:feature`
- `changelog:bugfix`
- `changelog:performance`
- `changelog:improvement`
- `changelog:documentation`
- `changelog:other`
- `changelog:skip`
