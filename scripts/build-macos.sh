#!/usr/bin/env bash
set -euo pipefail

# Open-source friendly macOS build script for KeyMemo.
# - Uses KEYMEMO_SIGN_IDENTITY if set.
# - Otherwise auto-detects a local self-signed "KeyMemo Local Dev" code-signing certificate
#   in your macOS Keychain so TCC permissions persist across local rebuilds.
# - Falls back to ad-hoc signing ("-") when no certificate is present.

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
IDENTITY="${KEYMEMO_SIGN_IDENTITY:-}"

if [[ -z "$IDENTITY" ]]; then
  if security find-identity -p codesigning 2>/dev/null | grep -q '"KeyMemo Local Dev"'; then
    IDENTITY="KeyMemo Local Dev"
  else
    IDENTITY="-"
  fi
fi

echo "==> Building KeyMemo.app (signing identity: ${IDENTITY})"
cd "$ROOT_DIR/apps/desktop"
if [[ "$IDENTITY" == "-" ]]; then
  pnpm tauri build --bundles app
else
  APPLE_SIGNING_IDENTITY="$IDENTITY" pnpm tauri build --bundles app
fi
echo "==> Done: $ROOT_DIR/target/release/bundle/macos/KeyMemo.app"
