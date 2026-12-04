#!/usr/bin/env bash
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SERVER_BIN="$REPO_ROOT/target/release/unified-worker-server"

if [[ ! -x "$SERVER_BIN" ]]; then
  echo "Building unified-worker-server (release)..."
  (cd "$REPO_ROOT" && cargo build --release -p unified-worker-server)
fi

OS="$(uname -s)"
if [[ "$OS" == "Darwin" ]]; then
  PLIST_DIR="$HOME/Library/LaunchAgents"
  LOG_DIR="$HOME/Library/Logs/UnifiedWorker"
  PLIST_DEST="$PLIST_DIR/com.unified-worker.server.plist"
  mkdir -p "$PLIST_DIR" "$LOG_DIR"
  sed \
    -e "s|__SERVER_BIN__|$SERVER_BIN|g" \
    -e "s|__LOG_DIR__|$LOG_DIR|g" \
    "$REPO_ROOT/deploy/com.unified-worker.server.plist" > "$PLIST_DEST"

  launchctl bootout "gui/$(id -u)" "$PLIST_DEST" 2>/dev/null || true
  launchctl bootstrap "gui/$(id -u)" "$PLIST_DEST"
  launchctl enable "gui/$(id -u)/com.unified-worker.server"
  echo "Installed & started macOS LaunchAgent: $PLIST_DEST"
  echo "Logs: $LOG_DIR/unified-worker-server.*.log"
elif [[ "$OS" == "Linux" ]]; then
  UNIT_DIR="$HOME/.config/systemd/user"
  UNIT_DEST="$UNIT_DIR/unified-worker.service"
  mkdir -p "$UNIT_DIR"
  sed "s|%h/projects/unified_worker/target/release/unified-worker-server|$SERVER_BIN|g" \
    "$REPO_ROOT/deploy/unified-worker.service" > "$UNIT_DEST"
  systemctl --user daemon-reload
  systemctl --user enable --now unified-worker.service
  echo "Installed & started systemd user service: $UNIT_DEST"
else
  echo "Unsupported OS: $OS" >&2
  exit 1
fi
