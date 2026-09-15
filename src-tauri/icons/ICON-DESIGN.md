# InvisPod app icon — Vanishing Pod

InvisPod's public icon is **Vanishing Pod**: an original graphite capsule shell on white. One side protects a small pod-shaped core while the other dissolves into three rounded fragments, expressing privacy and invisibility without using an eye, padlock, shield, letterform, interlocking knot, or OpenAI's six-loop geometry.

The design borrows only the restraint of strong modern AI branding: a single color, generous negative space, rounded geometry, and a silhouette that survives small sizes. Its structure and contour are original to InvisPod.

## Production sources

- `icon-source/invispod-master.png` is the 1024 × 1024 white-background master used for legacy PNG, ICNS, ICO, iOS, and Android exports.
- `icon-source/mark.png` is the transparent graphite foreground.
- `AppIcon.icon/` is the editable Apple Icon Composer package for adaptive macOS appearances.
- `concepts/invispod-ai-concept.png` retains the final AI-generated design exploration.
- `concepts/woven-loop-*-archived.png` retains the superseded KnotVault-era artwork for provenance.
- `generated/source.sha256` prevents packaging stale flattened output after a source edit.

Automated release builds currently ship the matching ICNS fallback. Apple Icon Composer presented its first-run software license during this revision; because that agreement requires the owner's acceptance, no new adaptive `Assets.car` was exported automatically. Once the owner accepts it, export and review a new catalog before adding it back to `tauri.macos.conf.json`.

The master is square and unmasked. macOS applies the platform presentation; do not bake an extra rounded-rectangle mask into the artwork.
