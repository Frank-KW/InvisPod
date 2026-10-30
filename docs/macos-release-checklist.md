# InvisPod macOS release checklist

Use this checklist for the final public artifact. An unsigned local build is useful evidence, but it does not satisfy this release gate.

## GitHub DMG credentials and build

- [ ] A valid Developer ID Application identity is available, directly or through Tauri's `APPLE_CERTIFICATE` variables.
- [ ] Notarization credentials are available through `APPLE_NOTARY_PROFILE`, App Store Connect API credentials, or Apple ID credentials.
- [ ] `npm run release:github:universal` completes without `--no-sign`.
- [ ] The release script reports successful signature verification, Gatekeeper assessment, notarization, stapling, and stapler validation.

## Mac App Store credentials and build

- [ ] GitHub Pages publishes the Privacy Policy and Support pages from `main` → `/docs`.
- [ ] The public Privacy and Support URLs open in a private browser window and from InvisPod's locked and Settings screens.
- [ ] App Store Connect's App Privacy response is published as **No data collected**, matching the submitted offline build.
- [ ] App Store metadata, synthetic screenshots, age rating, support contact, pricing, and Review Notes are complete using `docs/app-store-submission.md`.
- [ ] The explicit App ID `com.cambtic.invispod` exists under CambTIC team `7V3G5CLZS8`.
- [ ] A matching Mac App Store Connect provisioning profile is available.
- [ ] Apple Distribution (or Mac App Distribution) and Mac Installer Distribution identities are installed with private keys.
- [ ] `npm run release:app-store` creates a signed PKG.
- [ ] The app signature contains App Sandbox and user-selected read/write file entitlements.
- [ ] App Store Connect accepts the uploaded build and the export-compliance declaration is complete.

## Installed-artifact smoke test for both editions

- [ ] Install the generated DMG on a clean macOS user account or clean machine.
- [ ] Confirm the InvisPod icon in Finder, the Dock, Spotlight, and the app switcher on both light and dark desktops.
- [ ] Confirm there is no double mask, clipping, muddy small-size detail, or stale icon cache.
- [ ] Create a vault with synthetic credentials, including a password with intentional leading and trailing whitespace.
- [ ] Edit while a save is in flight, then lock and unlock; confirm the newest complete revision is present.
- [ ] Trigger screen sleep or macOS session resign; confirm the shield appears immediately and InvisPod finishes by locking.
- [ ] Export an encrypted backup, remove that edition's app data in the clean test account, restore from first-run UI, and confirm credentials plus settings round-trip.
- [ ] Confirm a second InvisPod process for the same edition is rejected while the first owns the vault.
- [ ] Install the direct and App Store editions together; confirm each has an independent vault and transfer works only through an explicit encrypted backup.

## Release record

- [ ] Record the app version, git commit, macOS/Xcode versions, artifact hashes, and test account/machine used.
- [ ] Record the notarization submission ID and retain the accepted notary log.
- [ ] Confirm `npm audit` and `cargo audit` still match the accepted dependency posture in `docs/security-support-policy.md`.
