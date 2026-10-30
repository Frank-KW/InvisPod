# InvisPod Item Review — Product and Implementation Design

Status: **implemented and verified**  
Release: **0.2.0**  
Design date: **16 September 2026**

## Problem

InvisPod currently displays a **To review** total on the Overview screen and an **items need review** message in the sidebar footer. Both are derived from password strength: every item whose status is `watch` or `alert` is counted. Neither indicator is interactive, and the app has no workflow for understanding, fixing, skipping, or consciously accepting an item.

The result is a warning without a destination. The proposed feature turns that warning into a private, offline review queue while preserving the approved Vanishing Paper theme and existing encrypted save path.

## Design goals

- Make every review count lead to an actionable screen.
- Explain why an item needs attention without revealing its password.
- Prefer fixing a weak password, but allow the owner to accept a known risk without calling it safe.
- Reopen review when that password changes again.
- Keep all assessment local; no password, hash, or metadata leaves the Mac.
- Work at the current 900 × 600 minimum window size, in expanded and collapsed sidebars, and in automatic light/dark appearance.

## Non-goals for the first release

- Online breach checking or Have I Been Pwned integration.
- Automatic sign-in, website password rotation, or browser automation.
- Security claims beyond the local strength score already calculated by InvisPod.
- Duplicate-password and password-age warnings in the first release. The risk engine should allow these later without redesigning the screen.
- Bulk acceptance of risks. Each item should receive an intentional decision.

## Recommended information architecture

Add a stable **Review** destination between Passwords and Groups in the Vault navigation.

- Show an amber badge only when pending items exist.
- Keep the destination visible when the count is zero so the navigation does not shift and the completed state remains discoverable.
- Make the Overview **To review** metric and the sidebar footer status open the same Review destination.
- In the collapsed sidebar, use the shield-check symbol and the same count badge treatment as Passwords and Groups.

This gives the warning three consistent entry points without turning the footer itself into the only navigation mechanism.

## Review screen

Visual direction: a focused **Vault Checkup** workspace inside the existing graphite, warm-paper, and signal-lime system. Amber identifies unresolved attention; green appears only after a risk is resolved or consciously reviewed.

```text
┌──────────────────────────────────────────────────────────────────┐
│ VAULT CHECKUP                                      3 remaining   │
│ Review items that deserve a second look.                         │
│ [All 3] [Weak 2] [Fair 1]                    progress ━━━━━──    │
├───────────────────────┬──────────────────────────────────────────┤
│ REVIEW QUEUE          │ CURRENT ITEM                             │
│ ● Home router   33%   │ Home router                  Weak · 33%  │
│ ● Legacy mail   55%   │ admin@example.com                       │
│ ● API token     55%   │                                          │
│                       │ Why it is here                           │
│                       │ Password strength is below Strong.       │
│                       │                                          │
│                       │ Password  ••••••••••••  [Reveal] [Copy] │
│                       │ Group     Devices                        │
│                       │ Updated   Sep 12, 2026                   │
│                       │                                          │
│                       │ [Improve password] [Accept current risk]│
│                       │ [Skip for now]                           │
└───────────────────────┴──────────────────────────────────────────┘
```

At narrower widths, the queue becomes a compact selector above the current item. The current-item card stays first in reading and keyboard order. The screen must own vertical scrolling just like the other workspaces.

### Queue ordering and filters

Default order:

1. `alert` items, weakest score first;
2. `watch` items, weakest score first;
3. oldest `updatedAt` first;
4. name as a stable final tie-breaker.

Initial filters are **All**, **Weak**, and **Fair**. Search can reuse the Passwords search semantics for name, username, category, and group. No password value participates in search.

### Item explanation

The first release has one review reason:

| Existing status | Displayed reason | Priority |
| --- | --- | --- |
| `alert` (`strength < 55`) | Weak password | High |
| `watch` (`55–76`) | Fair password | Medium |
| `ok` (`77–100`) | Not placed in the queue | None |

The interface should show the numerical strength and its plain-language label, not internal values such as `watch` or `alert`.

## Actions and state transitions

### Improve password

This is the primary action. It opens the existing password editor in the Review screen with the generator available. The password remains masked by default.

- Saving recalculates strength through the existing `zxcvbn` path.
- A new `ok` result removes the item from the queue and advances to the next item.
- A remaining `watch` or `alert` result stays pending and shows an explanation that more improvement is needed.
- Saving must use the existing serialized encrypted save queue; the Review feature must not add another persistence path.

### Accept current risk

This is a secondary, deliberate action for credentials the owner cannot presently change.

- Confirmation copy: **“This password will remain marked as weak. InvisPod will stop reminding you until the password changes.”**
- Confirming clears the item from the pending queue but does not change its strength, status colour, or list presentation.
- The action must never use language such as **Safe**, **Fixed**, or **Secure**.
- A later password change makes the item pending again if its new score remains below Strong.

### Skip for now

Moves to the next queue item for the current session. It changes no vault data and does not reduce the pending count.

### Completion

When the queue reaches zero, replace the work area with a quiet completion state:

- heading: **Review complete**;
- copy: **No passwords currently need your attention.**;
- actions: **Return to Overview** and **Open all passwords**;
- green is appropriate here because the queue state—not every credential—is complete.

## Review-state model

The current `status` remains derived from password strength. Do not turn it into a manual state.

Recommended encrypted item fields:

```ts
type VaultItem = {
  // existing fields...
  passwordRevision: number;
  reviewedPasswordRevision: number | null;
};
```

Rules:

```ts
needsReview(item) =
  item.status !== "ok" &&
  item.reviewedPasswordRevision !== item.passwordRevision;
```

- New items start at `passwordRevision: 1` and `reviewedPasswordRevision: null`.
- Changing the password increments `passwordRevision`.
- Editing only the name, username, category, or group does not increment it.
- Accepting the current risk copies `passwordRevision` into `reviewedPasswordRevision`.
- Improving an item to `ok` removes it from the queue regardless of the review revision.
- Changing that password later increments the revision and re-evaluates it.

Revision counters are preferable to comparing general `updatedAt` timestamps: metadata-only edits should not resurrect a password warning, and the model does not need to store a password fingerprint.

## Payload compatibility

Implement this feature with a payload-version migration rather than silently adding fields to the strict schema.

- Bump the encrypted payload from version 3 to version 4.
- Migrate every version-3 item to `passwordRevision: 1` and `reviewedPasswordRevision: null`.
- Preserve support for version-1 plaintext import and existing version-2/3 encrypted data through the current validation-and-normalization path.
- Validate both revision fields as bounded non-negative integers and require `reviewedPasswordRevision` to be `null` or no greater than `passwordRevision`.
- Include the new fields in encrypted backup export and restore.

The migration intentionally places every existing weak/fair item into the first review queue, matching today's displayed count rather than silently treating old risks as reviewed.

## Security and privacy requirements

- No network request is needed or permitted for the first release.
- Passwords remain masked until the user explicitly reveals one.
- Review filters, analytics, logs, errors, and accessibility labels must never contain a password value.
- Copy uses the existing clipboard ownership and expiry behavior.
- Lock, sleep/session lock, manual lock, and close must clear Review editor state and revealed secrets through the existing lifecycle owner.
- Review acceptance metadata lives only inside the encrypted vault payload.
- The screen must not imply breach detection; copy should say **strength**, not **compromised**.

## Accessibility and interaction details

- The Review navigation button exposes its pending count in its accessible name.
- Queue selection uses a real button or listbox pattern with visible keyboard focus.
- Risk is communicated with text and iconography in addition to colour.
- After Improve or Accept removes an item, focus moves to the next item heading; on completion, focus moves to **Review complete**.
- Confirmation can be dismissed with Escape and must return focus to **Accept current risk**.
- Reveal remains a discrete button with an accessible **Reveal password** / **Hide password** state.
- Respect macOS Reduce Motion; queue advancement uses only the brief transitions already allowed by the theme.

## Implementation outline

1. Add the version-4 schema and tested v3-to-v4 migration in Rust.
2. Extend the frontend item validator and serialization shape.
3. Centralize `needsReview(item)` and `reviewItems` derivation so the footer, Overview, navigation badge, and Review screen cannot disagree.
4. Add `review` to the `Section` type and navigation.
5. Build the responsive Review queue and focused item card from existing editor, generator, strength, reveal, copy, and save primitives.
6. Add the risk-acceptance confirmation and revision update through the existing save queue.
7. Clear Review-specific secret state through the current reset and lifecycle paths.
8. Verify light/dark, expanded/collapsed sidebar, 900 × 600, wide window, keyboard navigation, and native close/lock behavior.

## Acceptance criteria

- Every displayed review count is derived from the same `needsReview` function and matches the Review queue.
- Clicking Review in navigation, the Overview metric, or the footer opens the same queue.
- Improving a password to Strong removes it from the queue after a successful encrypted save.
- Accepting a risk survives save, lock/unlock, restart, backup export, and restore.
- A later password change reopens review when the new password is still Weak or Fair.
- Metadata-only edits do not reopen an accepted password risk.
- Skip changes neither data nor count.
- The queue never reveals a password by default or sends data off-device.
- Version-3 vaults migrate without losing any item, group, setting, timestamp, or password byte.
- A zero-item queue has a complete, useful empty state.
- The full workflow passes at 900 × 600 in both system appearances and remains operable by keyboard alone.

## Future extensions

The first release should establish a small risk-reason interface rather than baking strength directly into every component. Later local-only reasons can then include:

- reused passwords detected only in decrypted memory;
- owner-configurable password age;
- missing username or missing group hygiene;
- legacy-import review provenance;
- an optional privacy-preserving breach check, only after a separate security and consent design.

These extensions should reuse the same queue and acceptance semantics, but they are outside the implemented 0.2.0 scope.

## Implemented decisions

The owner's instruction to implement this design approved the four proposed decisions:

1. **Review** is a permanent Vault navigation destination, with matching Overview and sidebar-footer entry points.
2. **Accept current risk** clears the reminder for the current password revision without changing its strength status.
3. Encrypted payload version 4 stores `passwordRevision` and `reviewedPasswordRevision`; supported version-2, version-3, and plaintext version-1 data normalize into that shape.
4. Version 0.2.0 performs strength-only review. Duplicate, age, breach, and other risk reasons remain deferred.

## Implementation evidence

- `src/lib/review.ts` is the single owner for pending-state, filtering, and queue ordering.
- `src/App.svelte` routes every displayed count and Review entry point through that shared pending state and sends every mutation through `VaultSaveQueue`.
- `src-tauri/src/schema.rs` strictly validates version 4 and migrates supported older payloads without changing credential bytes.
- Frontend tests cover pending-state, revision reopening, filtering, and queue order; Rust tests cover migrations and invalid revision relationships.
- A freshly built isolated 900 × 600 E2E app verified Weak/Fair display, keyboard-cancellable acceptance, focus transfer, acceptance persistence across lock/unlock and process restart, metadata-only edit stability, password-change reopening, improvement to Strong, completion, collapsed navigation, and section scroll reset. The synthetic vault was removed after verification; the user's vault was not opened.
