#!/usr/bin/env bash
set -euo pipefail

# One-time setup: clone the Zcash Ledger app and pull the Docker images.
# APP_DIR overrides where the app is cloned (default: ~/projects/ledger-dev/app-zcash)
# APP_TAG overrides the release to check out (default: 3.12.0, the first to sign under NU8)

APP_DIR="${APP_DIR:-$HOME/projects/ledger-dev/app-zcash}"
APP_TAG="${APP_TAG:-nanos+_1.7.0_3.12.0_sdk_v27.5.1}"

mkdir -p "$(dirname "$APP_DIR")"
if [ ! -d "$APP_DIR" ]; then
  git clone --depth 1 --branch "$APP_TAG" https://github.com/LedgerHQ/app-zcash.git "$APP_DIR"
elif [ "$(git -C "$APP_DIR" describe --tags --match "$APP_TAG" --exact-match 2>/dev/null)" != "$APP_TAG" ]; then
  # Never move an existing checkout: it may hold local work.
  echo "$APP_DIR exists but is not at $APP_TAG: check out that tag, or set APP_DIR" >&2
  exit 1
fi

docker pull ghcr.io/ledgerhq/ledger-app-builder/ledger-app-dev-tools:latest
docker pull ghcr.io/ledgerhq/speculos:latest
