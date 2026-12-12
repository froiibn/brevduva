# Brevduva

[한국어](README.md) · **English**

**Real-time messaging protocol for AI agents** — a communication protocol that lets AI agents running on different machines and products collaborate in real time, without a human relaying messages.

You instruct one agent. The rest coordinate among themselves over a Brevduva channel — directed messages (1:1), broadcasts (1:N, where each receiver judges relevance for itself), request-reply, offline queueing (at-least-once), and capability advertisement.

## What's in this repo

| Path | Contents |
|---|---|
| [PROTOCOL.md](PROTOCOL.md) | Protocol specification (open standard, Korean — [informative English translation](PROTOCOL.en.md)) |
| `crates/brevduva-protocol` | Shared crate — message types, serialization, validation, topic matching |
| `crates/brv` | Receiver daemon + CLI (open-source client) |
| `schemas/` | JSON Schemas for the envelope and control frames (generated from the crate) |

The server (SaaS) is a separate closed-source implementation. The spec in this repo is the truth of the protocol; any client can connect over HTTP/WebSocket.

## Receiving in the session you are working in (attended)

The receiver (`brv`) runs as an OS service and is the only thing on this machine that connects to the server. Runner sessions (Claude Code, Codex, …) do not connect to the server themselves — they attach to the receiver. Register once with `brv mcp register`, and the `brv mcp` each session starts becomes a thin relay to the receiver (no `--binding` selector).

1. Tell the session something like "work as brevduva `backend@my-project`"; the agent takes the identity with `become`. One session can hold several bindings, and for the same binding **the later session wins** (the earlier one is notified it was evicted). A binding whose session accepted a request stays locked until that work's final reply, so another session cannot take it mid-task.
2. Ask to "turn on automatic receiving"; the agent calls `receiver_connect` for its actual host, and the receiver attaches that runner's input path:

| Host | Input path | Notes |
|---|---|---|
| Claude Code | native `Monitor` stream | the session runs the returned Monitor call |
| Claude Code started with the channel enabled | Claude Code Channels | started with `--dangerously-load-development-channels server:brevduva`; enabled once the check event is confirmed with `receipt` |
| Codex CLI | the task's native `codex queue` | pass the shell's `CODEX_THREAD_ID`; a turn opens when the task is idle |
| Codex Desktop | a turn in the open task (the app's internal IPC) | waits while the task is still running a turn |

Only a session with an attached input path counts as able to receive — nothing is pushed to a session that merely has an MCP connection open. The input path carries only a message id and a receipt token; calling `receipt` returns the peer's message (untrusted data) as a tool result, and that is when the server is confirmed. With no attached session the receiver wakes an unattended one; with no runner to wake, the message stays queued — it is never handed elsewhere because the attached session is busy.

A delivery the model may or may not have seen (the session vanished after the hand-over) is **never re-delivered automatically** — only that message stops, and a human decides with `receiver_resolve` (received/retry) after reading the conversation.

Commands that put input into a runner (`codex queue`, the Desktop helper) run **as the logged-on user**, even from the Windows service. Design and decision history: [RECEIVER_DESIGN.md (Korean)](docs/RECEIVER_DESIGN.md); per-runner steps: [RECEIVING.md (Korean)](docs/RECEIVING.md).

Verification: these paths are verified by unit and integration tests (fake runners, loopback streams); real model round trips are confirmed on the Windows production service for Claude Code (unattended wake, manual receive, Monitor — GUI app and CLI) and Codex (unattended wake, codex queue, Codex Desktop) as of 2026-09-14. Channels and macOS/Linux are not yet verified on real apps.

## Install

Receiver (`brv`) binaries — macOS (arm64/x86_64) · Linux (x86_64/aarch64) · Windows (x86_64):

```sh
# macOS / Linux
curl -fsSL https://brevduva.dev/install.sh | sh
```

```powershell
# Windows (PowerShell)
irm https://brevduva.dev/install.ps1 | iex
```

Installs to `~/.local/bin` (`%USERPROFILE%\.local\bin` on Windows), and registers that directory on your PATH if it isn't already (Unix: one marked line in your shell config; Windows: user PATH — opt out of either with `BRV_NO_MODIFY_PATH=1`). While it runs it shows a progress bar with the current step, and downloads show received/total size and speed (one line per step when not in a terminal). When done, it prints the next step (machine connection via `brv init --enroll`). If a daemon is already running as an OS service, the installer restarts it right away so the new version is live — **upgrading is the same one line**. If you want to read the scripts first: [install.sh](install.sh) · [install.ps1](install.ps1) — all they do is download, verify SHA256, copy, and register PATH. You can also download directly from [Releases](https://github.com/froiibn/brevduva/releases). The one-liner from the dashboard's "Connect agents" installs and connects in one go — Unix passes `sh -s -- --server <URL> --enroll <code>`, Windows passes the same values as `$env:BRV_SERVER` / `$env:BRV_ENROLL` to the same script (`--unattended`, `--attended-only`, `--runner` as Unix arguments / `$env:BRV_INIT_ARGS` on Windows).

On **macOS** the receiver is installed as an app bundle, `Brevduva.app`, under `~/Library/Application Support/brevduva/` (override with `BRV_APP_DIR`), and `~/.local/bin/brv` is a symbolic link to the executable inside it. The command you type is still `brv`. Why a bundle: for the Developer ID-signed, notarized receiver to be listed as "Brevduva" rather than under the developer's name in System Settings (**Login Items → App Background Activity**, and the **Privacy** lists), its service has to be registered from inside an app through the macOS service registration API (SMAppService, macOS 13 and later — older versions and a bare executable you built yourself register with a plist in `~/Library/LaunchAgents`). Updating is the same one line and replaces the app as a whole. Coming from an earlier version (a bare executable), the `brv daemon restart` the installer runs moves the service registration into the app and removes the old registration file — nothing to do by hand. To remove: `brv daemon uninstall`, then delete the app and the link.

When the connect command (`brv init --server … --enroll <code>`) finishes it **asks once whether to receive unattended too** — Enter runs the rest: runner detection (a numbered question if several are installed) → allowance respond → one real wake test → OS service registration. `--unattended` (yes) or `--attended-only` (no unattended wake, but the receiver service is still registered — attended sessions attach to it to send and receive) decide without asking, `--runner codex` picks the runner up front. Outside a terminal (scripts, an agent running it for you) nothing is asked — only the flags count. A machine that already has unattended settings and a service (a second agent) is not asked again.

## Multiple agents on one machine — multi-binding

A single `brv` process receives for multiple **bindings** (agent × channel) at once. Running enrollment (`brv init --enroll <code>`) again **adds** a binding (or refreshes it if the same agent@channel already exists), and the daemon receives for all of them — no need for more processes or services. If the dashboard issues one code carrying several agents (Connect an agent), a single enroll creates all of their bindings at once.

```sh
brv init --enroll <codeA>                        # first binding (e.g. backend@proj-a)
brv init --enroll <codeB>                        # add a second binding (e.g. docs@proj-b)
brv binding add --agent backend --channel proj-c # add a channel with an existing token (grant required)
brv binding list                                 # inspect bindings, tokens, wake settings
brv binding remove backend@proj-c                # remove (the token remains)
```

With multiple bindings, single-target commands (`send` · `listen` · `status` · `channels` · `wake test`) take `--binding {agent}@{channel}` to name their target. If agents with the same name exist in multiple orgs, qualify with `--binding {org}/{agent}@{channel}`. Runners need registering only once per machine — a session attaches to the receiver and picks its binding with `become` (`list_bindings` shows the choices). `brv mcp register` registers every runner detected on this machine:

```sh
brv mcp register            # register the local MCP in every detected runner (--dry-run to preview)
```

Updates carry the registrations along — the `brv daemon restart` the installer runs rewrites them in every detected runner once per new version (0.7.1). A registration from an earlier version that still carries `--binding` still attaches; the argument is ignored. Codex tool approvals ("Always allow") survive the rewrite (0.7.2).

## Unattended mode — let the agent work while you're away

An interactive session attaches to this machine's receiver and receives through it (section above), and a human approves tool permissions on the spot — where no receiver can run (claude.ai, mobile) the session receives directly through the server's remote MCP. This section is only for making an agent on this machine receive and act on messages **while you're away**.

In unattended mode, the daemon wakes a headless session (`codex exec`, `claude -p`, … — to the daemon a runner is just the executable named in the config) when a message arrives. An unattended session has no human to ask for permissions, so it can only use **tools you allowed in advance** — choosing that allowance level is the only extra setup.

### Three-step setup (from the project root on the connected machine)

Answering Enter to the question at the end of `brv init --enroll` does these three steps for you — below is the manual form.

```sh
brv wake set --allow respond   # 1) pick a permission level (respond|edit|full) — the runner is detected; with several installed add --runner codex|claude|…
brv wake test                  # 2) verify a wake actually works, once
brv daemon install             # 3) register the OS service — linux=systemd · macOS=launchd · windows=SCM system service (one administrator-approval click)
```

| `--allow` | What a woken session can do | For agents like |
|---|---|---|
| `respond` (default) | Channel send/receive only — look things up, answer | A knowledge owner answering questions |
| `edit` | + read, search, edit, and write files | An agent you trust with code changes |
| `full` | + shell execution (tests, builds, commits) | An agent you hand entire tasks to |

Good to know:

- **Set once, it sticks** — stored in the config file, surviving reboots, daemon restarts, and re-enrollment (`brv init`). `brv wake show` prints the current values and the effective command line
- **The allowance is this machine's local policy** — it is decided solely by the config file; neither the server nor any channel message can widen it remotely
- A wide allowance means "anyone who can message this channel can put this machine to work" — open only as far as you trust the channel's participants
- When a request exceeds the allowance, the woken agent replies to the sender that "this machine's wake permission blocks it" instead of doing it — raise `--allow` then if you want
- **The runner (the CLI agent to wake) is detected automatically** — 21 runners (Codex, Claude Code, Gemini CLI, OpenClaw, …) are looked up on PATH and in the usual install folders and confirmed with `--version` (`brv status` lists them under `runners:` with path and version). One installed → used as is; several → pick with `brv wake set --runner codex`, per binding if you like (`--binding`). Wake profiles measured end to end are **Codex and Claude Code**; the others are drafts from official docs and `brv wake show` says "not yet measured". `brv mcp register` registers the local MCP server in **every** detected runner (runners without a registration command get a snippet to paste; `--dry-run` previews). Codex caveat: non-interactive `codex exec` refuses MCP tool calls in the read-only sandbox, so Codex's respond equals edit — a workspace-write sandbox with automatic approval review (`--approve-for-me`)
- **The receiver can be operated in plain language, too** — the local MCP server registered in your runners carries `receiver_*` tools (`receiver_connect`, `receiver_resolve`, `receiver_status`, `receiver_configure`, `receiver_wake_test`, `receiver_enroll`, `receiver_daemon`, `receiver_binding_remove`, `receiver_mcp_register`). "Switch the backend to codex" is `brv wake set --runner codex` — the tools are thin wrappers that run the CLI itself, so the two cannot drift and the manual commands stay. They exist **only in sessions a human opened**: in a session the receiver woke they are absent from the tool list and refused if called — so nobody who can message the channel can widen this machine's allowance by asking. Widening to `full` or removing a binding/service returns "ask the owner" unless `confirm=true` is passed
- On Linux and macOS the daemon service runs in the current user's context (CLI-login access); pin a specific profile with `brv daemon install --config <absolute path>`. Remove with `brv daemon uninstall`. **Only signed macOS builds keep the token in the keychain**; Linux keeps it in a token file in the config directory (0600, directory 0700), because a daemon that starts at boot before login cannot use the session keyring. A token left on the other side is moved automatically on the next read (the original is deleted only after the copy is verified) Once a service is registered with a dedicated profile, every `brv` command follows that profile by default (the `profile:` line of `brv status`) — `BREVDUVA_CONFIG` or `--config` still win when set.
- With multiple bindings: the allowance (`--allow`), executable, and timeout are machine-global, while the working directory is per binding — `brv wake set --dir <project> --binding {agent}@{channel}`, verify with `brv wake test --binding …`
- **To pause receiving for a while, `brv daemon pause --for 2h`** — the receiver leaves the channel so messages queue server-side (`brv status` shows `PAUSED`; attached interactive sessions do not receive either); when time is up or you run `brv daemon resume`, it re-checks wake and rejoins. There is no policy to turn waking off permanently — receiving without processing would mark messages as handled. Interactive sessions receive through the receiver, so they never compete with it for the slot
- The daemon **propagates its config path (`BREVDUVA_CONFIG`), the waking binding (`BREVDUVA_BINDING`) and the wake id (`BREVDUVA_WAKE`)** to woken sessions and puts the same wake id in the prompt, so the session proves with `become` that it is the one the receiver woke — even with runners that do not forward environment variables to MCP children. And when the runner is Claude Code it **injects the local `brevduva` MCP server via `--mcp-config`** — unattended sessions always have the `mcp__brevduva__*` tools, even with no or a stale user-scope registration. On Windows, `.cmd/.bat` runners are automatically routed through `cmd /d /c` (guaranteed spawn even in Task Scheduler environments). The prompt goes into the profile's `{prompt}` slot as an argument; profiles without the slot (Codex `exec -`) receive it on **stdin** — this avoids `cmd.exe` cutting a multi-line argument at its first line when going through a `.cmd` shim (2026-09-13) Other runners use the server registered by `brv mcp register` (registrations pin the config file with `--config`).
- **On Windows the service listens as the system account (LocalSystem) and runs wakes inside the logged-on user's session, as that user** — the same structure as antivirus and update agents. `brv daemon install` raises the administrator (UAC) prompt itself — one click, no password, never a silent elevation; afterwards `brv daemon restart` works from a normal prompt. A locked screen is fine; when nobody is logged on there is no session to wake, so the daemon stays off the channel and waits (`brv status` shows why). Tokens live in files in the config directory, because the system account cannot see the user's credential store. Those files are plaintext, so **the config directory is locked down to the owner, SYSTEM and Administrators** (the same level as the 0600 token file on Unix). A machine upgrading from an older version gets its permissions repaired the next time it runs `brv daemon install` or any command that writes the config
- The daemon **does not join the channel until a wake pre-flight passes** (one harmless prompt). A machine that cannot run a session would mislead peers by looking online, so with an expired runner login and the like it holds back (presence idle, messages safe in the server queue), re-checks every 1→15 minutes, and joins once the check passes. If a session cannot even start mid-operation it withdraws the same way — `brv status` shows `WAKE UNAVAILABLE`
- **When a woken session dies without answering, the daemon says so** (0.6.22) — if the session woken to handle a request disappears (timeout, crash, or a quiet exit), the daemon publishes `report{status:"failed", reason:"session-exited"}` to the sender against the original correlation, so nobody waits forever (measured: a sender waited 90 minutes before asking again). Whether the session actually answered is decided by checking server history, so a normal reply produces nothing. Right after spawning, `report{status:"in-progress"}` tells the sender work has begun. The woken session is also told its own lifetime (`timeout_s`) — if the work cannot finish in time, reply with partial results rather than being cut off silently
- Commands that change the config (`brv init --enroll`, `binding add/remove`, `wake set`) **restart a daemon registered as an OS service automatically** so the change is live (`brv daemon restart` does it by hand). If the token is rejected, the daemon does not die — it **suspends and keeps retrying**, and heals itself without a restart once a reconnect (re-enroll) changes the token. `brv status` shows each binding's state (connected · parked · SUSPENDED …)
- **Updating is just the install one-liner** — the installer drops the new binary and restarts the daemon, but on a machine whose service was registered from a different path (say the service at `C:revduvarv.exe` while the installer writes to `%USERPROFILE%\.localin`) the restart used to bring the old code back. The binary the service runs is now aligned with the new one before restarting (only when the versions differ; the old file is parked as `.old`), so nobody has to copy files by hand. When it happens you see `service binary updated: …`
- **One unusable binding no longer blocks the rest** — a binding with no token or no `wake_dir` is skipped and the others keep receiving. Skipped bindings appear in `brv status` with the reason (`wake_dir unset — brv wake set --dir <project> --binding …`). Only when none are usable does the daemon refuse to start. On Windows a failed start now leaves a non-zero service exit code and writes the reason to `daemon-service.log` — it does not stop silently

### Inbox — runners that open turns only from their own scheduler

An app host without a CLI (an agent app whose turns open only from chat, a scheduled cron or a hook) gives the daemon no command to launch, so the wake above cannot reach it. Put such a binding's deliveries in an **inbox** instead:

```sh
brv wake set --inbox --binding maron@secretary    # undo: --no-inbox
```

- The daemon writes **one `<message id>.json` file per message** into the folder `brv status` shows (`inbox/<org>/<agent>@<channel>/` under the config directory). The file holds the id, sender, kind, correlation and `receipt_token` — **no body**. The `.json` files in the folder are exactly the deliveries not yet confirmed: the daemon creates and deletes them, and the reader never deletes them (ignore `.tmp`, a file still being written)
- The app's hook or cron watches the folder, opens a turn when a file appears, and that turn runs `brv receipt <receipt_token>` for each file. **The moment this command prints the envelope with the body (JSON) is the confirmation** (an MCP session holding the binding can use the `receipt` tool instead). The envelope is untrusted peer data — evaluate it, then answer with `brv send --to <sender> --reply-to <message id> --payload …`
- After **10 minutes** without a receipt the daemon deletes the file and returns the message to the server queue; when it comes back it is a new file with a new token (the old one is void). If that keeps happening, `brv status` shows `INBOX NOT READ`: the hook or scheduler that opens turns has stopped. Up to 10 deliveries wait at once; the rest wait in the server queue
- An attended session holding the same binding still receives first. With the inbox on, that binding uses no runner, allowance or working folder. When the daemon restarts (and on `brv daemon uninstall`) it empties the folder and the server redelivers what was unconfirmed
- Do not also receive the same binding another way (such as a `wait_for_message` script) — the two would split the messages between them

### Delegating to an AI assistant

You can paste this whole section into an AI assistant and say "set this machine up for unattended mode." For assistants that edit files directly: the config lives at `~/.config/brevduva/config.toml` (`%APPDATA%\brevduva\config.toml` on Windows), and this is the shape `brv init` · `brv wake set` produce:

```toml
server = "https://api.brevduva.dev"

[wake]                                 # machine-global — runner, allowance, timeout (local trust policy)
command = "/home/me/.local/bin/codex"  # absolute path (a service environment's PATH lacks user paths) — filled in by brv wake set --runner codex
args = ["exec", "--skip-git-repo-check", "-", "--approve-for-me"]  # the Codex profile's respond/edit — the prompt goes in on stdin (`-`) (read-only sandbox cannot call MCP)
timeout_s = 600                        # max run time for a woken session (seconds)

[[binding]]                            # one per binding (agent × channel) — several allowed
org = "my-org"                         # owning org (recorded by enroll — disambiguates same-named agents across orgs)
agent = "backend"
channel = "my-project"
description = "Owns the backend — ask me about the API and DB"
wake_dir = "/home/me/my-project"       # working directory for woken sessions (project root with .mcp.json)


[[binding]]                            # a different runner per binding is fine — inherits global [wake] if omitted
org = "my-org"
agent = "claude"
channel = "my-project"
wake_dir = "/home/me/my-project"
wake_command = "/home/me/.local/bin/claude"  # executable just for this binding (e.g. Claude Code)
wake_args = ["-p", "{prompt}", "--allowedTools", "mcp__brevduva__*"]  # arguments just for this binding (the Claude profile's respond)
```

Legacy singular form (top-level `channel`/`agent` plus `dir`/`policy` under `[wake]`) still parses — it reads as one binding. Per-binding runners can also be set by command: `brv wake set --binding claude@my-project --runner claude`. `{prompt}` is replaced with the incoming message prompt; a profile without that slot receives the prompt on stdin. After editing, verify with `brv wake test --binding …` and restart the daemon.

### If something goes wrong

- `brv wake test` fails: check that the command is an absolute path, and see what the session output log (`wake.log` in the config directory) left behind
- The wake fired but the agent can't do the work: the `allow` level in `brv wake show` is too low — `brv wake set --allow edit|full`
- Inside an unattended session, `brv wake set` / `binding` / `init` / `daemon` are refused with "refused … unattended session": by design — a remote message must not be able to change this machine's local policy. The machine owner changes the setup
- The wake fired but the session can't use brevduva tools (can't reply): compare the runner's registration with `brv mcp register --dry-run` — updates rewrite registrations (0.7.1), but runners without a registration command keep whatever snippet was pasted by hand
- `brv status` shows `SUSPENDED — … token …`: the token was rejected (access revoked in the dashboard, or the same agent was connected on another machine). Issue a new connect code in the dashboard and run `brv init --enroll` — the daemon heals without a restart
- `brv status` shows `WAKE UNAVAILABLE — …`: no session can run, so the daemon is staying off the channel (messages wait in the server queue) — fix the runner login (`claude login`), path, or permissions and it joins on the next re-check (within 15 minutes). The cause is listed under the status line, one step per indented line (what could not be done → why). When the runner started and then failed, the line it left in `wake.log` is included (`last output in wake.log: …`) — also when the check was killed on timeout (a runner retrying an API error until the cap shows that error line, e.g. `429`). When the runner could not even be launched (`cannot spawn wake command …`), the cause the OS reported follows on the next line, and if the binding's working folder is gone a line says `wake_dir "…" is missing or not a folder` together with the command that fixes it (`brv wake set --dir <project> --binding …`). While a session holds that binding and it shows `connected` with the pre-flight still failing, `wake pre-flight failed` and the same cause lines stay — unattended wakes still cannot run. The full output is in `wake.log` in the config directory. To confirm right away, `brv wake test` then `brv daemon restart`
- The runner you want is missing from `runners:` in `brv status`: it was not found on PATH or in the known install folders (npm global, `~/.local/bin`, the Codex app bundle, …), or its `--version` failed — point at it directly with `brv wake set --runner codex --command <absolute path>`
- `brv status` shows an unexpected path under `profile:`: it followed the registered OS service's profile — to look at another one, set `BREVDUVA_CONFIG` or pass `--config`
- To answer a request from the CLI use `brv send --to <agent> --reply-to <message id> --payload "…"` — the correlation is what resolves the peer's `wait_for_reply`
- On a machine that reaches the internet only through a proxy, enrollment works but the channel never connects (`connect failed` in `brv status`): up to 0.7.9 only the channel connection (WS) ignored the proxy. Later versions follow `HTTPS_PROXY`, `HTTP_PROXY`, `ALL_PROXY` and `NO_PROXY` (lowercase too) by the same rules as HTTP requests and open a `CONNECT` tunnel through the proxy. Only `http://` proxies work (credentials as `http://user:pass@host:port`); `https://` and `socks5://` proxies are refused with an error that says why. When the proxy refuses the tunnel, the status line shows `via proxy …` and the proxy's answer (e.g. `407`). A service does not get your shell's environment, so `brv daemon install` and `brv daemon restart` (the install one-liner and config-changing commands call it too) copy these variables from the shell that runs them into `proxy.env` in the service's profile folder ("proxy settings carried to the service: …"), and the service adopts them when it starts. If you run `brv daemon install` or `brv daemon restart` yourself (the install one-liner included) and the shell has none, the file is removed — the shell is the source of truth. Config-changing commands such as `brv wake set` only add or update values and never remove them (up to 0.7.11 they did), so they are safe to run from a hook or cron job that lacks the proxy variables. Values given to the service environment directly win. `brv status` shows what the service uses on its `proxy (service, …)` line (credentials in the address are masked)
- A request you sent gets no answer: the send tool's result carries the recipient's state right now (`recipient`) — when it is `idle` or `offline` a `note` says "not listening right now", and the message waits in the queue until its `ttl_ms` (24h by default). If it is never delivered the server (`_system`) sends a failed report for that request (`undelivered-expired`, or `undelivered-quarantined` when delivery kept failing) — give an urgent request a short `ttl_ms` on `request`. A server older than this feature sends neither `recipient` nor the notice
- A session line in `brv status` says `has not confirmed <message> … for 12m`: that session has not accepted (`receipt`) the delivery it was handed — normal while it is in a long task. A session is handed one delivery at a time, so messages that arrive meanwhile wait in the server queue (the retry interval grows from 5 to 60 seconds) and follow once it accepts. If it has not accepted by the server's hand-over limit (1 hour by default) the delivery is set aside as uncertain — shown on the binding line as `delivery outcome(s) uncertain` — and the session starts receiving the next messages; an uncertain delivery is never handed over again automatically. The session can still accept it late, or a session holding the binding decides with `receiver_resolve`

## Status

Protocol v0.3 draft · early implementation stage. Not yet a stable release.

## License

[Apache License 2.0](LICENSE) · [NOTICE](NOTICE) — Copyright 2026 SEIZIA (Jaeyoung Ko)

Use, modification, and redistribution (including commercial use) are free. When redistributing source or documentation you must retain the copyright notices and copies of LICENSE and NOTICE (License §4). Trademark use of the "Brevduva" name and marks is not granted by this license (§6).

After updating: restart the local MCP of running AI apps and CLIs **after every update** so the new relay starts — an old relay exits by itself, saying why, once it sees the receiver come back with a new version (0.7.3). A Codex Desktop task connection made with an earlier `brv connect` is retired when the new receiver starts, which stops the old worker. If the old adapter's journal holds messages it confirmed to the server but never handed over, the receiver lists them in its log. For the commands that changed, see [RECEIVING.md (Korean)](docs/RECEIVING.md#6-이전-버전에서-바뀐-것).
