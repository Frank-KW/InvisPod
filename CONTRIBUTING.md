# Contributing to InvisPod

Thank you for helping. InvisPod is licensed under the [Apache License 2.0](LICENSE). By sending a contribution you agree it is licensed under the same terms (Apache-2.0, section 5). No separate agreement is needed.

Please read the [Code of Conduct](CODE_OF_CONDUCT.md). Security problems go through [SECURITY.md](SECURITY.md), never a public issue.

## Before you start

- Open an issue first for anything bigger than a small fix, so we agree on the direction.
- InvisPod is offline by design. Changes that add network access, telemetry, or accounts will not be accepted.

## Set up

```bash
nvm use
npm ci
npm run dev:desktop
```

Node 24.21.0, npm 11.6.2 and Rust 1.93.0 are pinned. The README lists the full checks.

## Before you open a pull request

```bash
npm run verify
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --locked -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml --locked
```

CI runs the same checks plus npm and RustSec audits. A change that touches vault format, encryption, or locking needs a test that proves it.

## Pull request rules

- One change per pull request, with a clear description of why.
- Add or update tests for behaviour you change.
- Do not commit signing certificates, provisioning profiles, or `.env` files.
- Keep the vault file format backward compatible, or include a tested migration.
