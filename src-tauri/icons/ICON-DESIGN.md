# InvisPod app icon — Vanishing Pod

InvisPod's public icon is **Vanishing Pod**: an original graphite capsule shell on white. In its vertical orientation, the left shell protects a small pod-shaped core while its right edge dissolves into three rounded fragments, expressing privacy and invisibility without using an eye, padlock, shield, letterform, interlocking knot, or OpenAI's six-loop geometry.

The design borrows only the restraint of strong modern AI branding: a single color, generous negative space, rounded geometry, and a silhouette that survives small sizes. Its structure and contour are original to InvisPod.

The owner approved this production revision on 15 September 2026. It enlarges the mark by approximately 18% and uses the original concept's vertical orientation. It is the previous horizontal revision rotated exactly 90° clockwise. The larger silhouette improves recognition at Dock and Finder sizes while retaining white safety margins.

## Production sources

- `icon-source/invispod-master.png` is the 1024 × 1024 white-background master used for legacy PNG, ICNS, ICO, iOS, and Android exports.
- `icon-source/mark.png` is the transparent graphite foreground.
- `AppIcon.icon/` is the editable Apple Icon Composer package for adaptive macOS appearances.
- `concepts/invispod-ai-concept.png` retains the final AI-generated design exploration.
- `concepts/woven-loop-*-archived.png` retains the superseded KnotVault-era artwork for provenance.
- `generated/source.sha256` prevents packaging stale flattened output after a source edit.

Automated release builds currently ship the matching ICNS fallback. Apple Icon Composer presented its first-run software license during this revision; because that agreement requires the owner's acceptance, no new adaptive `Assets.car` was exported automatically. Once the owner accepts it, export and review a new catalog before adding it back to `tauri.macos.conf.json`.

The master is square and unmasked. macOS applies the platform presentation; do not bake an extra rounded-rectangle mask into the artwork.
