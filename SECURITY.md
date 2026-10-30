# Security policy

InvisPod stores passwords, so security reports are the most valuable thing you can send.

## Report a vulnerability privately

Do not open a public issue for a security problem.

1. Open the repository's **Security** tab.
2. Choose **Report a vulnerability**.
3. Describe what you found, the steps to reproduce it, and the InvisPod version and macOS version.

You will get a first reply within 7 days. Fixes for confirmed problems are released as soon as they are tested, and you will be credited unless you ask not to be.

## Supported versions

Only the latest release is supported. InvisPod supports macOS 14 Sonoma and later; see [`docs/security-support-policy.md`](docs/security-support-policy.md) for why.

## In scope

- Anything that lets someone read, change, or destroy vault data without the master password.
- Weaknesses in the key derivation, encryption, encrypted backup, or lock behaviour.
- Secrets left in memory, logs, the clipboard, or temporary files longer than documented.

## Out of scope

- Attacks that need an already unlocked vault on an already compromised Mac.
- Problems in macOS, WebKit, or other software InvisPod does not ship.

## Safe harbour

Good-faith research that follows this policy, uses only your own vault, and does not harm other people's data will not be pursued.
