# InvisPod App Theme

Status: implemented and visually approved for internal testing on 15 September 2026.

## Direction

The interface follows the approved InvisPod icon rather than treating the icon as a separate brand asset. The visual system is called **Vanishing Paper**:

- the graphite shell becomes the navigation pod and primary action colour;
- the icon's white negative space becomes the warm paper workspace;
- capsule corners recur in windows, cards, inputs, buttons, and status controls;
- three progressively quieter fragments appear as navigation and background details;
- electric lime is the only high-energy signal colour and is reserved for focus, active, and safe states.

## Core tokens

| Role | Value |
| --- | --- |
| Graphite ink | `#17191f` |
| Warm paper, light | `#f4f4ee` |
| White surface, light | `#ffffff` |
| Night paper, dark | `#111319` |
| Raised surface, dark | `#1c1f26` |
| Vanish signal | `#d7ff57` |
| Success | `#45b987` |
| Warning | `#b77916` |
| Destructive | `#c84949` |
| Display/body family | SF Pro (macOS system font), weights capped at 700, tracking no tighter than −0.02em — replaced Avenir Next on 10 October 2026 because its heavy weights were hard to read |

## Interaction rules

- The workspace and lock/restore screen each own their vertical scrolling.
- The save state lives in a compact, native-height macOS title bar, outside every scrolling view.
- The password table keeps a dedicated horizontal scroll affordance.
- Focus is always visible with a graphite edge and lime outer ring.
- Navigation remains usable in expanded, collapsed, narrow-window, and short-window layouts.
- Motion is brief and disabled when macOS Reduce Motion is enabled.
- Light and dark palettes follow the current macOS appearance automatically; there is no duplicate in-app theme preference.
- The actual production icon mark is imported into the interface; temporary letter marks are not used.

## Implementation

- Theme and responsive rules: `src/app.css`
- Native overlay title bar: `src-tauri/tauri.conf.json` and `src/App.svelte`
- Shared production mark: `src/lib/BrandMark.svelte`
- Main shell and overview: `src/App.svelte`
- Lock and security states: `src/lib/LockScreen.svelte`, `src/lib/LifecycleShield.svelte`, and `src/lib/SecurityCurtain.svelte`
