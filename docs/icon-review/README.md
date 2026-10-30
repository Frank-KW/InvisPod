# InvisPod Vanishing Pod icon review

The owner-approved **Vanishing Pod** icon uses an original graphite capsule shell on a white field. Its enlarged vertical form, solid left enclosure, and three dissolving right-side fragments express a private pod becoming invisible. The restrained single-color treatment follows the requested ChatGPT-style simplicity while remaining structurally distinct from OpenAI's mark. It avoids text, eyes, letterforms, padlocks, shields, knots, gradients, and fine detail so the symbol remains legible at macOS Dock and Spotlight sizes.

The retained [comparison sheet](comparison.svg) documents the superseded 13 September **Cipher Core** review; it is historical evidence, not the current release artwork.

## Evidence

- The owner approved the current 1024 px white master on 15 September 2026.
- The approved master is `src-tauri/icons/icon-source/invispod-master.png`.
- The transparent graphite foreground is `src-tauri/icons/icon-source/mark.png` and is mirrored into the editable `AppIcon.icon` package.
- Tauri-generated PNG, ICNS, ICO, iOS, and Android assets come from the same white master.
- `scripts/prepare-icon-composer.sh` verifies source and export hashes before release.
- The final AI-generated exploration is retained at `src-tauri/icons/concepts/invispod-ai-concept.png`; the superseded Woven Loop sources are archived beside it for provenance.

The current automated bundle uses `AppIcon.icns`. The editable Icon Composer package is ready for adaptive macOS appearances, but a newly compiled `Assets.car` is intentionally withheld until the project owner accepts Apple's Icon Composer licence and reviews the export.

Unsigned GitHub and Mac App Store smoke bundles were structurally checked for the expected icon, identifiers, architectures, and macOS 14 deployment floor. Finder, Dock, Spotlight, app-switcher, light/dark appearance, and small-size checks remain on the final signed-artifact checklist.
