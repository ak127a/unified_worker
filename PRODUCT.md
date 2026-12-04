# PRODUCT.md — Unified Worker

## Product Identity
**Unified Worker** is a local-first autonomous task orchestration studio powered by a constant background daemon and a GPU-accelerated native desktop interface (GPUI). It ingests tasks continuously from **Slack** (via `xoxc` session auth every 5 minutes) and **Logseq daily journals**, persists state in SQLite, dispatches each task into its own categorized **OpenCode** session with inter-session messaging, and surfaces human-in-the-loop checkpoints and pixel-accurate Slack thread updates in a calm, high-craft Kanban workspace.

## Core Intent (Impeccable Mode)
- **Primary Mode: Operate** — Fast triage, zero-friction approval/redirection of autonomous agents, live session observability, and confident outbound Slack communication.
- **Secondary Mode: Read** — Clear inspection of OpenCode session transcripts, tool invocations, inter-session messages, and Slack thread context.

## Primary Users & Jobs to Be Done
1. **Monitor live autonomous work** across a clear Kanban flow: `NEW` → `IN PROGRESS` → `NEEDS ATTENTION` → `DONE`.
2. **Intervene decisively** when an OpenCode session asks for permission, hits a blocker, or needs clarification — either one-click **Proceed** or send **Custom Instructions** directly back into the active session.
3. **Inspect any OpenCode session** in a focused live modal without leaving the board, including inter-session messages between parallel workers.
4. **Preview & send Slack thread updates** with exact Slack mrkdwn rendering and visual styling before posting directly onto the originating Slack thread.
5. **Onboard effortlessly** by configuring the `xoxc` Slack token directory, Logseq daily journal folder, and default OpenCode model.

## Architectural Truth
```
[ Slack (5m poll) ]  [ Logseq Daily Journals ]
          \                  /
           v                v
      [ Tasks Ingestor ] <---> [ SQLite DB ]
               |
               v
  [ Tasks Consumer on OpenCode ]
   - Auto-categorizes tasks
   - Dedicated OpenCode session per task
   - Inter-session communication bridge
   - Routes permissions, blockers & completions -> NEEDS ATTENTION
               |
               v
     [ GPUI Native Frontend ]
   - Live SSE board + detail drawer
   - OpenCode session inspector modal
   - Exact Slack thread preview & sender
```
