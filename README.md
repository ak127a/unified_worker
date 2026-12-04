# Unified Worker

A cross-platform (macOS & Linux), local-first autonomous task orchestration studio built in Rust with a constant background daemon (`unified-worker-server`) and a GPU-accelerated native desktop board built with [GPUI](https://gpui.rs/), styled following [Impeccable](https://impeccable.style/) principles (see `PRODUCT.md` and `DESIGN.md`).

## Architecture

```
  [ Slack (xoxc, 5m poll) ]    [ Logseq Daily Journals ]
              \                         /
               v                       v
         [ Tasks Ingestor ] <---> [ SQLite DB ]
                  |
                  v
    [ Tasks Consumer on OpenCode ]
     - Auto-categorizes tasks (Engineering, Ops, Research, Data, Comms, General)
     - Spawns a dedicated OpenCode session per task with full local CLI/tool access
     - Inter-session messaging API (/api/sessions/:id/message)
     - Routes permissions, blockers & completed tasks -> NEEDS ATTENTION
                  |
                  v (Live SSE)
      [ GPUI Native Frontend ]
     - Kanban board: NEW | IN PROGRESS | NEEDS ATTENTION | DONE
     - Task Detail Drawer with one-click Proceed or Custom Instructions
     - Live OpenCode Session Inspector popup + sibling session switcher
     - Exact Slack Thread Preview (mrkdwn Dark/Light) & direct thread reply sender
```

---

## Building & Running on macOS (Apple Silicon & Intel)

### 1. Prerequisites
- **Xcode + Command Line Tools** (GPUI compiles Metal shaders via Xcode):
  ```bash
  xcode-select --install
  # Ensure full Xcode is selected so `xcrun metal` is available:
  sudo xcode-select --switch /Applications/Xcode.app/Contents/Developer
  ```
- **Rust toolchain** (1.85+ / Rust 2024 edition):
  ```bash
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
  ```
- **OpenCode CLI** (`opencode` on `PATH` or `~/.opencode/bin/opencode` / `/opt/homebrew/bin/opencode`)
- *(Optional)* Install **Geist** & **Geist Mono** fonts (`brew install --cask font-geist font-geist-mono`). If not installed, the app automatically uses native macOS **SF Pro** + **SF Mono / Menlo**.

### 2. Clone, Build & Run
```bash
git clone <your-repo-url> unified_worker
cd unified_worker

# Build both the background server and native GPUI frontend
cargo build --release

# Launch the GPUI desktop app (automatically spawns unified-worker-server if not running)
./target/release/unified-worker-ui
```

### 3. Install Constant Background Server on macOS (`launchd`)
To keep the Slack/Logseq ingestor & OpenCode worker running constantly in the background across logins:
```bash
chmod +x deploy/install-daemon.sh
./deploy/install-daemon.sh
```
This installs and starts `~/Library/LaunchAgents/com.unified-worker.server.plist`.
- Database location on macOS: `~/Library/Application Support/unified_worker/unified_worker.db`
- Logs: `~/Library/Logs/UnifiedWorker/unified-worker-server.*.log`

---

## Building & Running on Linux

### 1. Prerequisites
- Rust toolchain (1.85+ / edition 2024), `fontconfig`, `freetype`, Wayland or X11 + Vulkan drivers, and `opencode`.

### 2. Build & Run
```bash
cargo build --release

# Launch the GPUI app (auto-spawns background server if not running)
./target/release/unified-worker-ui

# Or install the constant background server via systemd user service:
chmod +x deploy/install-daemon.sh
./deploy/install-daemon.sh
```
- Database location on Linux: `~/.local/share/unified_worker/unified_worker.db`

---

## Onboarding Configuration

On first launch (or via **Settings**), configure:

1. **Slack `xoxc` Token Directory**: Point to a folder (e.g., `~/.config/slack`) containing any of:
   - `slack.json` / `auth.json`: `{"token": "xoxc-...", "cookie": "xoxd-...", "workspace": "https://yourteam.slack.com"}`
   - Separate files `xoxc` (containing `xoxc-...`) and `cookie` / `xoxd` (containing `xoxd-...`)
   - `.env`: `SLACK_TOKEN=xoxc-...` and `SLACK_COOKIE=xoxd-...`
   - Default background poll interval: **5 minutes** (configurable) + manual **Sync Now**.
2. **Logseq Daily Journal Location**: Graph root (auto-detects `journals/`) or direct `journals/` folder. Scans `TODO`, `NOW`, `#worker`, or custom markers.
3. **OpenCode Model**: Populated live from `opencode models` (e.g. `opencode/claude-sonnet-5-5`, `opencode/gemini-4-neon`).
