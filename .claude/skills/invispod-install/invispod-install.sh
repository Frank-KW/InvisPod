#!/usr/bin/env bash
# Keep exactly one direct-edition InvisPod on this Mac, at /Applications/InvisPod.app,
# and prove every install leaves the vault byte-for-byte untouched.
#
#   invispod-install.sh find                       list every copy, newest first
#   invispod-install.sh install <new.app> [--allow-downgrade]
#   invispod-install.sh tidy                       move every copy except /Applications to the Trash
#
# Never writes, moves or deletes anything in the vault folder. Never deletes an app:
# replaced copies go to the Trash, where the owner decides when to empty it.
set -euo pipefail

APP_ID="com.frankwong.keeper"
APP_NAME="InvisPod"
DEST="/Applications/$APP_NAME.app"
DATA_DIR="$HOME/Library/Application Support/$APP_ID"
SNAP_ROOT="$HOME/InvisPod-vault-snapshots"
TRASH="$HOME/.Trash"
LSREGISTER="/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister"
REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
STAMP="$(date +%Y-%m-%d-%H%M%S)"

die() { echo "STOP: $*" >&2; exit 1; }

plist_value() { /usr/libexec/PlistBuddy -c "Print :$2" "$1/Contents/Info.plist" 2>/dev/null || true; }

binary_of() {
  local exe
  exe="$(plist_value "$1" CFBundleExecutable)"
  echo "$1/Contents/MacOS/$exe"
}

# Every InvisPod/Keeper bundle macOS knows about, plus the repo's build folders,
# which Spotlight may not index. Trash copies are skipped: they are already on their way out.
all_copies() {
  {
    "$LSREGISTER" -dump 2>/dev/null \
      | grep -iE '^path:.*(invispod|keeper)[^/]*\.app \(0x' \
      | sed -E 's/^path:[[:space:]]+(.*\.app) \(0x[0-9a-fA-F]+\)$/\1/' || true
    mdfind "kMDItemCFBundleIdentifier == '$APP_ID'" 2>/dev/null || true
    ls -d "$REPO_DIR"/src-tauri/target/*/bundle/macos/*.app \
          "$REPO_DIR"/src-tauri/target/*/*/bundle/macos/*.app \
          "$REPO_DIR"/src-tauri/target/*/*/*/bundle/macos/*.app 2>/dev/null || true
    ls -d /Applications/*.app "$HOME"/Applications/*.app 2>/dev/null | grep -iE '/(invispod|keeper)[^/]*\.app$' || true
  } | { grep -v "^$TRASH/" || true; } | sort -u | while IFS= read -r app; do
    if [ -f "$app/Contents/Info.plist" ]; then echo "$app"; fi
  done
}

describe() {
  local app="$1" bin
  bin="$(binary_of "$app")"
  printf '%s\t%s\t%s\t%s\t%s\n' \
    "$(stat -f '%Sm' -t '%Y-%m-%d %H:%M:%S' "$bin" 2>/dev/null || echo '?')" \
    "$(plist_value "$app" CFBundleShortVersionString)" \
    "$(plist_value "$app" CFBundleIdentifier)" \
    "$(shasum -a 256 "$bin" 2>/dev/null | cut -c1-12)" \
    "$app"
}

cmd_find() {
  echo "built-at (binary)	version	app-id	sha256	path"
  all_copies | while IFS= read -r app; do describe "$app"; done | sort -r
  echo
  echo "Newest = top row. Rows with an app ID other than $APP_ID are other editions (App Store, E2E) and are never touched."
  echo "Copies already in the Trash are not listed; empty the Trash to finish removing them."
}

running_copies() { pgrep -lx invispod || true; pgrep -lx keeper || true; }

vault_files() {
  local f
  for f in vault.json vault.previous.json; do
    [ -f "$DATA_DIR/$f" ] && echo "$f"
  done
  return 0
}

vault_hashes() { (cd "$DATA_DIR" && vault_files | while IFS= read -r f; do shasum -a 256 "$f"; done); }

to_trash() {
  local app="$1" label="$2" base target n=1
  base="$TRASH/$APP_NAME-$(plist_value "$app" CFBundleShortVersionString)-$label-$STAMP"
  target="$base.app"
  # Two copies of one version must not collide: mv into an existing folder nests the app inside it.
  while [ -e "$target" ]; do n=$((n + 1)); target="$base-$n.app"; done
  mv "$app" "$target"
  "$LSREGISTER" -u "$target" >/dev/null 2>&1 || true
  echo "  moved to Trash: $app"
}

# Only this edition's copies are tidied; other app IDs keep their own data and are the owner's call.
tidy_extra_copies() {
  local found=0
  while IFS= read -r app; do
    [ "$app" = "$DEST" ] && continue
    [ "$(plist_value "$app" CFBundleIdentifier)" = "$APP_ID" ] || continue
    to_trash "$app" "extra-copy"
    found=1
  done < <(all_copies)
  [ "$found" = 1 ] || echo "  no extra copies"
}

cmd_tidy() {
  [ -z "$(running_copies)" ] || die "InvisPod is running. Ask the owner to quit it first:
$(running_copies)"
  tidy_extra_copies
}

cmd_install() {
  local new="${1:-}" allow_downgrade="${2:-}"
  [ -n "$new" ] || die "usage: invispod-install.sh install <path/to/InvisPod.app> [--allow-downgrade]"
  [ -d "$new" ] || die "no app at $new"
  new="$(cd "$new" && pwd)"
  [ "$new" != "$DEST" ] || die "the new build is already $DEST"

  # 1. Same app ID = same vault folder. A different ID would open an empty vault.
  local new_id new_ver old_ver
  new_id="$(plist_value "$new" CFBundleIdentifier)"
  [ "$new_id" = "$APP_ID" ] || die "new build has app ID '$new_id', not '$APP_ID'. It would not see the vault."
  new_ver="$(plist_value "$new" CFBundleShortVersionString)"

  # 2. No silent downgrade: an older build may not read a newer vault.
  if [ -d "$DEST" ]; then
    old_ver="$(plist_value "$DEST" CFBundleShortVersionString)"
    if [ "$allow_downgrade" != "--allow-downgrade" ] && \
       [ "$(printf '%s\n%s\n' "$old_ver" "$new_ver" | sort -V | head -1)" != "$old_ver" ]; then
      die "new build $new_ver is older than installed $old_ver. Owner must approve --allow-downgrade."
    fi
  fi

  # 3. Nothing may be writing the vault while we work.
  [ -z "$(running_copies)" ] || die "InvisPod is running. Ask the owner to quit it first:
$(running_copies)"

  # 4. The build must speak the vault's container version.
  if [ -f "$DATA_DIR/vault.json" ]; then
    local vault_ver code_ver
    vault_ver="$(plutil -extract version raw -o - "$DATA_DIR/vault.json" 2>/dev/null || echo '?')"
    code_ver="$(sed -nE 's/^const VAULT_VERSION: u32 = ([0-9]+);/\1/p' "$REPO_DIR/src-tauri/src/crypto.rs")"
    [ "$vault_ver" = "$code_ver" ] || die "vault container is version $vault_ver but the source reads version $code_ver. Add a migration first."
  fi

  # 5. Snapshot the vault and prove the copy is exact.
  local snap=""
  if [ -n "$(vault_files)" ]; then
    snap="$SNAP_ROOT/$STAMP"
    mkdir -p "$snap"
    chmod 700 "$SNAP_ROOT" "$snap"
    vault_files | while IFS= read -r f; do cp -p "$DATA_DIR/$f" "$snap/$f"; done
    vault_hashes > "$snap/SHA256SUMS"
    (cd "$snap" && shasum -a 256 -c SHA256SUMS >/dev/null) || die "snapshot does not match the vault"
    echo "Vault snapshot: $snap"
  else
    echo "No vault yet at $DATA_DIR (fresh Mac). Nothing to snapshot."
  fi

  # 6. Stage the new app beside the old one, then swap. The old app goes to the Trash.
  local staging="/Applications/.$APP_NAME-installing-$STAMP.app"
  ditto "$new" "$staging"
  [ -d "$DEST" ] && to_trash "$DEST" "replaced"
  [ -d "/Applications/Keeper.app" ] && to_trash "/Applications/Keeper.app" "legacy-keeper"
  mv "$staging" "$DEST"
  "$LSREGISTER" -f "$DEST" >/dev/null 2>&1 || true
  echo "Installed: $DEST ($new_ver)"

  # 7. Every other copy of this edition goes to the Trash, the build output included.
  tidy_extra_copies

  # 8. Proof: vault untouched, one copy left.
  if [ -n "$snap" ]; then
    (cd "$DATA_DIR" && shasum -a 256 -c "$snap/SHA256SUMS" >/dev/null) \
      || die "VAULT CHANGED during install. Snapshot is safe at $snap. Do not open the app; tell the owner."
    echo "Vault unchanged: $(cut -c1-12 "$snap/SHA256SUMS" | tr '\n' ' ')"
  fi
  local left
  left="$(all_copies | while IFS= read -r app; do
    if [ "$(plist_value "$app" CFBundleIdentifier)" = "$APP_ID" ]; then echo "$app"; fi; done)"
  [ "$left" = "$DEST" ] || die "expected only $DEST, found:
$left"
  echo "Only copy: $DEST"
  echo
  echo "Log row: | $STAMP | $new_ver | $(git -C "$REPO_DIR" rev-parse --short HEAD)$(git -C "$REPO_DIR" diff --quiet HEAD -- src src-tauri 2>/dev/null || echo '+uncommitted') | $(shasum -a 256 "$(binary_of "$DEST")" | cut -c1-12) | ${snap:-none} |"
}

case "${1:-}" in
  find) cmd_find ;;
  install) shift; cmd_install "$@" ;;
  tidy) cmd_tidy ;;
  *) die "usage: invispod-install.sh find | install <new.app> [--allow-downgrade] | tidy" ;;
esac
