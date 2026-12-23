# Security policy

Report security vulnerabilities privately through [GitHub Security Advisories](https://github.com/zekurio/lumen/security/advisories/new). Do not open a public issue or pull request for a security bug.

## Supported versions

| Version | Supported |
| --- | --- |
| Latest stable release | Yes |
| `main` branch | Yes |
| Older releases | No |

Fixes go to `main` and the next release.

## Security boundaries

These areas are in scope for Lumen itself. Server-side vulnerabilities in Silo belong to [Silo-Server/silo-server](https://github.com/Silo-Server/silo-server).

- **Keyring and stored preferences.** Refresh tokens live in the desktop keyring through Secret Service under `dev.zekurio.Lumen.silo`, scoped to the exact saved server address including any reverse proxy path prefix. Lumen never sends a saved credential to a discovered URL. When the keyring is unavailable, the login lasts for the current run only. Non-secret preferences live in `connection.toml` in [Lumen's folder](docs/usage.md#local-files) and must never store passwords, PINs, or tokens.
- **Logs and disk leaks.** Lumen must never write passwords, PINs, refresh tokens, verification links, or signed media URLs to terminal output, logs, error messages, or disk. Treat any such leak as a security issue.
- **TLS and HTTP handling.** API requests use `reqwest` with default TLS verification, `redirect::Policy::none()`, and retries disabled. Media playback passes `tls-verify=yes` and restricts libmpv to `protocol_whitelist=[http,https,tcp,tls,crypto,httpproxy]`.
- **Local themes and cache.** Theme TOML files load from `themes` in [Lumen's folder](docs/usage.md#local-files) without executing code. Cached artwork is stored in the [system's cache folder](docs/usage.md#local-files) using hashed keys. Lumen skips disk caching for external URLs and query strings carrying auth or signature parameters (`token`, `sig`, `signature`, `expires`, `auth`, `grant`, `key=`).
- **libmpv FFI safety.** Only [the libmpv implementation](crates/lumen-mpv/src/mpv.rs) and its children allow unsafe code, and every `unsafe` block carries a `SAFETY` comment. Memory safety bugs, use-after-free issues, or option injection across that boundary are in scope.

## What to include in a report

Redact any real passwords, PINs, tokens, verification links, and signed media URLs before sending your report.

```markdown
- Summary: one or two sentences describing the vulnerability.
- Affected version and platform: release tag or commit SHA, OS, install method (Nix, tarball, source), and libmpv version if relevant.
- Impact: what an attacker can read, modify, or crash, and what access they need first.
- Reproduction: minimal steps, config, or sample input to trigger the bug.
- Suggested fix: optional patch or direction.
- Disclosure: your timeline or coordination preferences, if any.
```

## Response timeline

I aim to reply within a week to confirm the report and share next steps. Lumen is maintained on a volunteer basis and does not offer a bug bounty.
