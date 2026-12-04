# DESIGN.md — Unified Worker Visual System

Built following **Impeccable** (`impeccable.style`) principles: intentional dark-mode craft, OKLCH-calibrated warm obsidian neutrals, disciplined 60-30-10 visual hierarchy, expressive typography, zero generic AI-slop gradients, and zero nested card clutter.

---

## 1. Color System (Warm Slate Obsidian + Signal Amber)

All neutral surfaces carry a subtle warm-slate undertone rather than pure `#000000` or lifeless gray. Primary text uses soft off-white (`#ECEEF2`) to avoid harsh halation on high-DPI displays.

### Neutrals (60% Canvas + 30% Structural Surfaces)
| Token | Hex | Role |
|---|---|---|
| `bg_canvas` | `#101214` | Root window canvas |
| `bg_chrome` | `#13161A` | Top bar, status strip, sidebar chrome |
| `bg_column` | `#15181D` | Kanban column trough |
| `bg_card` | `#1B1F26` | Task card default surface |
| `bg_card_hover` | `#20252E` | Task card hover state |
| `bg_card_selected` | `#232934` | Selected task card |
| `bg_overlay` | `#171A20` | Detail drawer, modals, session inspector |
| `bg_input` | `#111317` | Text inputs & composers |
| `border_subtle` | `#232831` | Structural hairline dividers |
| `border_default` | `#2D333F` | Interactive surfaces & inputs |
| `border_strong` | `#3D4554` | Hover/active borders |

### Typography Ink
| Token | Hex | Role |
|---|---|---|
| `fg_primary` | `#ECEEF2` | Primary headings, titles, active labels |
| `fg_secondary` | `#A0A8B4` | Descriptions, body copy, secondary actions |
| `fg_muted` | `#697280` | Metadata, timestamps, column counts, placeholders |

### Brand & Semantic Accents (10% Intentional Signal)
| Token | Hex | Soft Tint | Role |
|---|---|---|---|
| `accent_primary` | `#E59A3C` | `#E59A3C20` | Primary CTAs, focus rings, brand signal (Signal Amber) |
| `accent_primary_hover` | `#F0AA4E` | — | Primary button hover |
| `status_new` | `#6BA4DC` | `#6BA4DC1F` | `NEW` column & freshly ingested tasks |
| `status_progress` | `#47B599` | `#47B5991F` | `IN PROGRESS` live OpenCode sessions |
| `status_attention` | `#E59A3C` | `#E59A3C22` | `NEEDS ATTENTION` (permission / clarification) |
| `status_blocker` | `#E06C5A` | `#E06C5A22` | Blockers, errors, destructive actions |
| `status_ready` | `#6CC47E` | `#6CC47E20` | Completed & ready for Slack thread update |
| `status_done` | `#6B8E78` | `#6B8E781D` | `DONE` archived / notified tasks |

### Authentic Slack Preview Palette (Exact Fidelity)
Used exclusively inside the **Slack Thread Update Preview** component so outbound updates match Slack's real desktop client:
- **Slack Dark Mode**: bg `#1A1D21`, hover `#222529`, primary text `#D1D2D3`, secondary `#ABABAD`, link/mention `#1D9BD1`, mention pill bg `#1D9BD126`, inline code text `#E8912D` / `#E06C75` on `#222529` with `#35373B` border, code block `#222529` with `#35373B` border, blockquote bar `3px #565856`, green send button `#007A5A`.
- **Slack Light Mode** (toggleable in preview): bg `#FFFFFF`, primary text `#1D1C1D`, secondary `#616061`, link/mention `#1264A3`, inline code `#E01E5A` on `#F8F8F8`, code block `#F8F8F8` with `#DDDDDD` border, blockquote bar `3px #DDDDDD`, green send button `#007A5A`.

---

## 2. Typography (`typeset`)

Installed system font pairing — crisp, technical, zero generic fallback:
- **UI Sans**: `Geist` (headings, cards, navigation, drawers, modals)
- **Monospace**: `Geist Mono` (task IDs, session IDs, OpenCode tool traces, timestamps, Slack code blocks, token paths)

### Modular Scale
- `20px` SemiBold (`-0.02em` feel): Onboarding & modal titles
- `16px` SemiBold: Task detail drawer title
- `14px` Medium: Task card titles, section headers
- `13px` Regular: Body copy, Slack preview messages, inputs
- `12px` Medium/Mono: Badges, session chips, toolbar controls, code blocks
- `11px` SemiBold uppercase: Column headers, micro metadata labels

---

## 3. Spatial & Layout Architecture (`arrange`)

- **4px / 8px Spacing Grid**: All padding, gaps, and radii snap strictly to `4 / 6 / 8 / 12 / 16 / 20 / 24px`.
- **No Nested Card Clutter**: Inside drawers and modals, sections are separated by `1px` hairline borders and generous vertical breathing room (`16px`–`20px`) instead of boxes inside boxes.
- **Top Bar (`52px`)**: Brand emblem + daemon status dot + live Slack sync timer & `Sync Now` + Logseq status + active OpenCode sessions pill + `+ New Task` + `Settings`.
- **Board Area**: 4 balanced flex columns (`NEW`, `IN PROGRESS`, `NEEDS ATTENTION`, `DONE`) with independent vertical scrolling, clear count badges, and an attention highlight border on `NEEDS ATTENTION` when items require human action.
- **Task Detail Drawer (`480px` right panel)**: Opens seamlessly alongside the board when a card is selected (or dismissible via `Esc` / close button). Prioritizes the **Human Intervention** or **Slack Update** action block at the top so operators can act immediately.
- **Modals (Centered with backdrop scrim `#00000099`)**:
  - **OpenCode Session Inspector (`880px × 640px`)**: Live scrolling transcript of assistant responses, tool calls, inter-session messages, and direct follow-up composer.
  - **Slack Thread Preview & Composer (`860px × 620px`)**: Live split composer + authentic Slack desktop preview (Dark/Light toggle) with thread parent context and one-click send.
  - **Onboarding / Settings (`680px`)**: Stepwise clean form for Slack `xoxc` directory, Logseq journal directory, and OpenCode model with inline live connection verification.
