# F6 Overlays Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Implement the F6 local overlay server and all eleven MiniKick widgets, ready for OBS and fed by F5 rewards, chat, and F7 music.

**Architecture:** Keep overlay models and widget rules in `syon-domain`/`syon-app`, translate Kick and Twitch payloads in their own adapters, and let `syon-engine` connect those ports to a new `syon-overlay-http` adapter. Axum owns routes and WebSocket handling; Hyper/Hyper-util serves the Axum Router with configured HTTP/1 limits. Persistent counters and daily chatters use the shared F5 SQLite adapter through a new app port.

**Tech Stack:** Rust 2024, Tokio, Axum 0.8.9, Hyper 1.9.0, Hyper-util 0.1.21, Subtle 2.6.1 for constant-time token comparison, hand-written HTML/CSS/JavaScript pages, and the SQLite adapter selected by P33.

**Spec:** [Design 009](../../designs/009-servidor-de-overlays.md)

## Global Constraints

- `syon-domain` has no external or workspace dependencies; `syon-app` depends only on `syon-domain`.
- Adapters do not depend on other adapters or `syon-engine`; only `syon-engine` and `syon` name concrete adapters.
- `EventSink::publish` never waits; a slow subscriber loses its own bounded-queue events and is counted and logged.
- Bind only to `127.0.0.1`; accept at most 32 connections, HTTP/1 headers up to 8 KiB with a 5 s read timeout, and WebSocket frames up to 4 KiB.
- WebSocket clients have queues of 256 messages; when full, discard the oldest and count it. Send a snapshot at connection time and a ping every 15 s.
- Use no `unsafe`; document public and non-obvious Rust APIs in Spanish, use English identifiers, and keep logs/errors in Spanish with the subsystem prefix.
- Every new direct dependency is exact-pinned, has an ADR and a `docs/deps.md` entry, and passes `cargo deny`; preserve the workspace dependency direction including development dependencies.
- HTML pages remain self-contained without JavaScript build tooling; insert untrusted text with `textContent`, never `innerHTML`.
- Keep the working tree workflow requested by the author: implement and test in place; do not export `.patch` files.
- The SQLite persistence task is blocked until P33 chooses the library and P28 supplies `syon-storage-sqlite`; do not replace durable state with an in-memory or file-based fallback.

## Review Focus

- **Fragmented or oversized HTTP headers and slow clients:** prove Hyper rejects a total header larger than 8 KiB with `431` and closes a header read that exceeds 5 s.
- **Untrusted token, Host, and media identifiers:** prove absent/incorrect tokens return `403`, unapproved hosts `421`, and unknown media IDs `404` without logging the token or serving arbitrary paths.
- **Slow WebSocket consumers and reconnects:** prove one full queue drops only that client’s oldest event, counts the loss, and does not delay another client; new clients receive the latest snapshot.
- **Malformed or newly shaped platform events:** prove incomplete Kick/Twitch payloads remain `Unknown` or are ignored without panics or fabricated poll/pin state.
- **Daily chatter rollover and unavailable persistence:** prove the UTC-day boundary, seven-day retention, excluded bots/commands, and surfaced store errors; no success-shaped in-memory fallback.

---

### Task 1: Record dependencies and recognize the overlay adapter

**Files:**
- Create: `docs/adr/0026-servidor-de-overlays.md`
- Create: `docs/adr/0027-dependencias-del-servidor-de-overlays.md`
- Modify: `docs/adr/README.md`
- Modify: `docs/deps.md`
- Modify: `Cargo.toml`
- Modify: `xtask/src/arch_check.rs`
- Test: `xtask/src/arch_check.rs`

**Interfaces:**
- Produces: workspace dependencies `axum = "=0.8.9"`, `hyper = "=1.9.0"`, `hyper-util = "=0.1.21"`, `subtle = "=2.6.1"`, and adapter role for names beginning `syon-overlay-`.
- Hyper-util enables only the HTTP/1 server, Tower service conversion, and Tokio runtime features required by the server; Axum enables HTTP/1, query extraction, JSON, Tokio, and WebSocket support.

- [ ] **Step 1: Write the failing architecture test** `role_of_recognizes_overlay_adapter` asserting `role_of("syon-overlay-http") == Some(Role::Adapter)`.
- [ ] **Step 2: Run the targeted test** with `cargo test -p xtask arch_check::tests::role_of_recognizes_overlay_adapter`; expect the new test to fail because the prefix is unknown.
- [ ] **Step 3: Add the adapter prefix and the two ADRs.** ADR-0026 records server behavior and security boundaries; ADR-0027 records exact versions, feature sets, licenses, the `subtle` constant-time comparison, and the choice of an Axum Router served by Hyper because `axum::serve` does not expose the HTTP/1 header controls.
- [ ] **Step 4: Add exact workspace dependency entries for Axum, Hyper, Hyper-util, and Subtle and dependency-register entries; run the targeted test and `cargo xtask arch-check`.** Expect the new adapter role to pass without relaxing any direction rule.
- [ ] **Step 5: Run `cargo deny --manifest-path Cargo.toml check` and `cargo check --workspace --locked`; expect both to pass with the exact pins and updated lockfile.

### Task 2: Model overlay chat and source events

**Files:**
- Modify: `crates/syon-domain/src/event.rs`
- Modify: `crates/syon-platform-kick/src/events.rs`
- Modify: `crates/syon-platform-twitch/src/events.rs`
- Test: the `#[cfg(test)]` modules in those files

**Interfaces:**
- Produces: `ChatMessage.emotes: Vec<ChatEmote>` and `ChatMessage.color: Option<String>`, where each `ChatEmote` has a platform ID, displayed text, and UTF-8 byte offsets into the original message.
- Produces: typed poll update/delete and pinned-message update/delete event data. Platform adapters emit them only for payload shapes evidenced by fixtures or official event schemas; unsupported or incomplete payloads remain `Unknown`.

- [ ] **Step 1: Add failing domain tests** `chat_message_keeps_emotes_and_color_and_offsets_are_utf8_bytes`, `poll_lifecycle_events_are_distinct`, and `pinned_message_can_be_cleared`.
- [ ] **Step 2: Run** `cargo test -p syon-domain`; expect compilation failures for the new model fields and event variants.
- [ ] **Step 3: Add the documented event types and fields.** Preserve existing chat identity, roles, self-message knowledge, and text.
- [ ] **Step 4: Add failing Kick and Twitch translator fixtures.** Assert their known chat emote/color data is translated; assert complete supported poll/pin payloads map to typed events and missing required fields stay `Unknown`.
- [ ] **Step 5: Run** `cargo test -p syon-domain -p syon-platform-kick -p syon-platform-twitch`; expect all existing and new event tests to pass. Do not invent a Twitch poll/pin equivalent if no event exists.

### Task 3: Define overlay ports, snapshots, and clock logic

**Files:**
- Create: `crates/syon-app/src/overlay.rs`
- Create: `crates/syon-app/src/widgets.rs`
- Modify: `crates/syon-app/src/lib.rs`
- Test: `crates/syon-app/src/overlay.rs`
- Test: `crates/syon-app/src/widgets.rs`

**Interfaces:**
- Produces: `OverlayEvent::{Chat, Reward, Music, Widget}`, typed `WidgetEvent` variants for each widget and visibility, and `OverlayPublisher::publish(&self, event: OverlayEvent) -> Result<usize, OverlayError>`.
- Produces `OverlayToken::new(secret: String) -> Result<OverlayToken, OverlayTokenError>` and `OverlayToken::expose_secret(&self) -> &str`; `Debug` is manually redacted.
- Produces `Score { wins: u64, losses: u64 }`, `ChatterDay { utc_day: i64, entries: Vec<ChatterCount> }`, `WidgetPersistentState { deaths: u64, score: Score, chatter_days: Vec<ChatterDay> }`, and `WidgetStateStore::{load(&self) -> Result<WidgetPersistentState, WidgetStateError>, save(&self, state: &WidgetPersistentState) -> Result<(), WidgetStateError>}`.
- Produces pure `Countdown` and `Stopwatch` state machines whose transitions take explicit Unix-millisecond values and whose snapshots contain absolute start/end times; no runtime or I/O enters `syon-app`.
- `NowPlaying` carries title, artist, optional thumbnail, duration, and current position for the F7 contract. `PollState`, `PinnedMessage`, `ChatLine`, and widget snapshots carry only render-ready domain values, never serialized JSON.

- [ ] **Step 1: Add failing tests** for event/snapshot equality, `OverlayPublisher` result semantics, `Countdown` start/pause/resume/stop, and `Stopwatch` start/pause/resume/reset using fixed timestamps.
- [ ] **Step 2: Run** `cargo test -p syon-app`; expect missing-type or method failures.
- [ ] **Step 3: Add the public models and typed error enums** with manual `Display`/`Error`; define the store port without depending on SQLite types, and validate `OverlayToken` as exactly 32 lowercase hexadecimal characters.
- [ ] **Step 4: Add edge tests** for zero duration, repeated pause/stop, timestamp arithmetic overflow, and an empty optional poll/pin snapshot.
- [ ] **Step 5: Run** `cargo test -p syon-app` and `cargo xtask arch-check`; expect all tests to pass and the app crate to depend only on the domain crate.

### Task 4: Add overlay settings, paths, and token handling

**Files:**
- Modify: `crates/syon-app/src/settings.rs`
- Modify: `crates/syon-storage-toml/src/format.rs`
- Modify: `crates/syon-engine/src/paths.rs`
- Create: `crates/syon-engine/src/overlay_token.rs`
- Modify: `crates/syon-engine/src/lib.rs`
- Test: the corresponding `#[cfg(test)]` modules

**Interfaces:**
- Produces: `Settings.overlay: OverlaySettings` with server, chat, appearance, widget, combo, explosion, and chatters settings; defaults follow the design example (enabled, port `8090`, all eleven widgets enabled, and moderator minimum role). Add `[overlay.appearance] theme = "dark"` (allowed `dark|light|minimal`) and `size = 100` (allowed `25..=200`); port is `1..=65535`, combo minimum `2..=100`, combo timeout `1..=60` seconds, explosion minimum `1..=20`, particle count `1..=100`, chatter top `1..=20`, and retained days `1..=7`.
- Produces: `AppPaths::overlay_token_file() -> PathBuf` resolving to `data/overlay-token`, and `load_or_create(paths: &AppPaths, regenerate: bool) -> Result<syon_app::OverlayToken, OverlayTokenError>`.
- Token creation uses 16 random bytes encoded as 32 lowercase hexadecimal characters, atomic file replacement, and Unix mode `0600`; token regeneration invalidates existing URLs.

- [ ] **Step 1: Add failing TOML tests** `overlay_settings_round_trip`, `missing_overlay_section_uses_defaults`, and `invalid_overlay_limits_are_rejected`; assert the exact bounds above and reject empty or unknown platform lists.
- [ ] **Step 2: Run** `cargo test -p syon-app -p syon-storage-toml`; expect the new settings fields and parser behavior to be absent.
- [ ] **Step 3: Add overlay settings and serialization/parsing** using existing explicit validation patterns; reject invalid values with Spanish field-specific errors. Add `[overlay.widgets.chatters].bot_users` as explicit user/name filters, defaulting to an empty list; count only configured non-bot users and exclude commands unless `include_commands = true`.
- [ ] **Step 4: Add token tests** `token_is_128_bits_and_redacted_in_debug`, `existing_token_is_reused`, `regeneration_replaces_token`, and `unix_token_mode_is_0600`; assert the path is under `data`.
- [ ] **Step 5: Run** `cargo test -p syon-app -p syon-storage-toml -p syon-engine`; expect existing settings files without `[overlay]` to continue loading with defaults.

### Task 5: Persist counters and daily chatters through F5

**Files:**
- Modify: `crates/syon-storage-sqlite/src/` (created by P28)
- Modify: `crates/syon-app/src/widgets.rs`
- Test: the SQLite adapter integration tests

**Interfaces:**
- Consumes: `WidgetStateStore` from Task 3 and the SQLite connection/migration patterns delivered by P28.
- Stores death counter, score, and per-UTC-day chatter counts in `widgets.sqlite3`; retains the configured seven days and commits each state update transactionally.
- **Gate:** do not start this task until P33 is accepted and P28 has created the shared SQLite adapter. Any storage error must remain an explicit `WidgetStateError`; do not substitute volatile state.

- [ ] **Step 1: Add failing SQLite tests** `widget_state_round_trips_counters_and_score`, `chatter_counts_are_isolated_by_utc_day`, `old_chatter_days_are_pruned`, and `failed_write_returns_store_error`.
- [ ] **Step 2: Run** the targeted storage tests; expect the widget schema and store implementation to be missing.
- [ ] **Step 3: Implement the schema and `WidgetStateStore` adapter** using P33’s chosen library and P28’s connection management; keep the database separate from rewards at `widgets.sqlite3`.
- [ ] **Step 4: Run** the targeted tests against a temporary database, including reopen-and-read assertions proving state is durable.
- [ ] **Step 5: Run** `cargo test -p syon-storage-sqlite -p syon-app`; expect transactional writes, pruning, and explicit error behavior to pass.

### Task 6: Build the bounded Axum/Hyper overlay server

**Files:**
- Create: `crates/syon-overlay-http/Cargo.toml`
- Create: `crates/syon-overlay-http/src/lib.rs`
- Create: `crates/syon-overlay-http/src/server.rs`
- Create: `crates/syon-overlay-http/src/media.rs`
- Modify: `Cargo.toml`
- Modify: `Cargo.lock`
- Modify: `docs/deps.md`
- Test: `crates/syon-overlay-http/src/server.rs`
- Test: `crates/syon-overlay-http/src/media.rs`

**Interfaces:**
- Consumes: `OverlayEvent`, `OverlayPublisher`, and `OverlayError` from Task 3, plus the token and validated server settings from Task 4.
- Produces: `OverlayServer::bind(handle: &tokio::runtime::Handle, port: u16, token: syon_app::OverlayToken) -> Result<OverlayServer, OverlayServerError>` and a nonblocking `Arc<dyn OverlayPublisher>` handle. The adapter depends only on `syon-app` and `syon-domain`, never on `syon-engine`.
- Uses Axum Router with Hyper-util’s HTTP/1 connection builder and `TowerToHyperService`; sets `max_buf_size(8192)`, a 5 s header-read timeout with `TokioTimer`, HTTP/1-only mode, upgrade support, and a 32-connection semaphore.
- Each WebSocket has a 256-event queue; on overflow discard its oldest event, increment its drop count, and log it without blocking `publish`. Send pings every 15 s and reject client data frames over 4 KiB.

- [ ] **Step 1: Add failing real-socket tests** `binds_only_to_loopback`, `oversized_headers_return_431`, `fragmented_headers_time_out_after_five_seconds`, and `connection_limit_returns_503`; assert the HTTP status and that port conflicts return an explicit bind error.
- [ ] **Step 2: Run** `cargo test -p syon-overlay-http server::tests`; expect the crate and server implementation not to exist.
- [ ] **Step 3: Implement the listener and per-connection Hyper HTTP/1 service.** Prove the 8 KiB behavior with a raw TCP request whose header arrives in multiple writes; if Hyper’s buffer setting does not enforce the total limit, add the smallest bounded HTTP/1 parsing guard required to return `431` rather than weakening the requirement.
- [ ] **Step 4: Add failing route/security tests** `token_is_required`, `host_is_loopback_only`, `only_get_and_head_are_allowed`, `unknown_topic_is_rejected`, and `security_headers_are_present`; assert `403`, `421`, `405`, and the required CSP/no-store/nosniff headers.
- [ ] **Step 5: Implement token redaction, Host validation, method checks, and security headers; test HTTP and WebSocket routes with a real client.** Assert snapshots are delivered on connect, a 257-event burst drops exactly one oldest event only for the blocked client, a message over 4 KiB is rejected, and the 15 s ping timer is configured.
- [ ] **Step 6: Add media tests** `unknown_id_is_404`, `unregistered_path_is_never_served`, `valid_range_returns_partial_content`, `invalid_range_is_rejected`, and `media_registry_keeps_only_1024_recent_ids`; serve only canonical registered `MediaKind` paths.
- [ ] **Step 7: Run** `cargo test -p syon-overlay-http`, `cargo clippy -p syon-overlay-http --all-targets -- -D warnings`, and `cargo deny --manifest-path Cargo.toml check`; expect all network-boundary and media tests to pass.

### Task 7: Add the rewards, chat, and music pages

**Files:**
- Create: `crates/syon-overlay-http/src/pages/rewards.html`
- Create: `crates/syon-overlay-http/src/pages/chat.html`
- Create: `crates/syon-overlay-http/src/pages/music.html`
- Modify: `crates/syon-overlay-http/src/pages.rs`
- Test: `crates/syon-overlay-http/src/pages.rs`

**Interfaces:**
- Consumes: Task 3 DTOs and Task 6 authenticated WebSocket endpoints.
- Produces: embedded pages with the exact routes `/rewards`, `/chat`, and `/music`; each connects to its topic and renders the initial snapshot before subsequent events.

- [ ] **Step 1: Add failing contract tests** `each_page_uses_its_topic_and_handles_snapshot`, `chat_filters_platforms_and_hides_commands`, `reward_queue_is_capped_at_fifty`, and `page_sources_never_use_inner_html`.
- [ ] **Step 2: Run** `cargo test -p syon-overlay-http pages::tests`; expect missing page assets/contracts.
- [ ] **Step 3: Implement the three self-contained pages.** Rewards show one image/video/audio alert at a time (50-entry queue, image default 5 s, and stuck-media watchdog); chat retains the latest 100 lines; music renders `NowPlaying` and calculates progress with the page clock.
- [ ] **Step 4: Add tests** asserting query-token handling, `platforms=kick,twitch`, hidden commands by default, safe text insertion, fixed CDN hosts for emotes, the empty music state, and reward image/audio/video completion plus stuck-media timeout behavior.
- [ ] **Step 5: Run** `cargo test -p syon-overlay-http`; expect all page contracts and endpoint tests to pass.

### Task 8: Add the eleven widget pages

**Files:**
- Create: `crates/syon-overlay-http/src/pages/widgets/*.html`
- Modify: `crates/syon-overlay-http/src/pages.rs`
- Test: `crates/syon-overlay-http/src/pages.rs`

**Interfaces:**
- Consumes: Task 3 `WidgetEvent` snapshots and Task 6 WebSocket topic `widgets`.
- Produces routes for `shoutout`, `emote-combo`, `poll`, `deaths`, `score`, `pinned`, `chatters`, `clock`, `timer`, `stopwatch`, and `emote-explosion`.

- [ ] **Step 1: Add failing tests** `all_eleven_widget_routes_are_embedded`, `widget_snapshot_restores_hidden_state`, and `clock_theme_and_size_query_parameters_are_applied`.
- [ ] **Step 2: Run** `cargo test -p syon-overlay-http pages::tests::widget`; expect missing routes/assets.
- [ ] **Step 3: Implement each self-contained page** with text-only badges and theme/size parameters; render polls, pinned-message clearing, counters, chatters, clock, countdown, stopwatch, shoutout, combo, and emote bursts from typed snapshots.
- [ ] **Step 4: Add assertions** that each route consumes the correct widget variant, polls show counts/percentages/results, pinned messages clear, clock query options control 12/24-hour and seconds display, hidden widgets stay hidden after refresh until made visible, and every page avoids `innerHTML`.
- [ ] **Step 5: Run** `cargo test -p syon-overlay-http`; expect all eleven route contracts to pass.

### Task 9: Connect chat, widgets, rewards, and server lifecycle in the engine

**Files:**
- Create: `crates/syon-engine/src/overlay_chat.rs`
- Create: `crates/syon-engine/src/widgets.rs`
- Modify: `crates/syon-engine/src/engine.rs`
- Modify: `crates/syon-engine/src/lib.rs`
- Modify: `crates/syon-engine/Cargo.toml`
- Modify: `Cargo.toml`
- Modify: `Cargo.lock`
- Test: `crates/syon-engine/src/overlay_chat.rs`
- Test: `crates/syon-engine/src/widgets.rs`
- Test: `crates/syon-engine/tests/`

**Interfaces:**
- Consumes: Tasks 2–4 and 6–8, and Task 5 for durable store construction.
- Produces: `OverlayChatService`, `WidgetService`, and an engine-owned overlay handle for F7’s future music updates; `Engine::start` starts the local server only when enabled and retains its task/handles for orderly shutdown.
- Widget commands use moderator-or-broadcaster by default, accept `is_self == Some(true)`, respect chat ignored users and blocked phrases, and do not consume F3 command cooldowns.

- [ ] **Step 1: Add failing service tests** for moderator/streamer permissions, ignored users, own messages, `!shoutout` plus its configured chat response, counter/score/chatters query and reset commands, configured bot/command exclusions, combo threshold, 200 ms explosion limit, chatter UTC-midnight rollover, and poll/pin lifecycle; assert each accepted command publishes the expected typed event.
- [ ] **Step 2: Run** `cargo test -p syon-engine overlay`; expect missing consumers and test helpers.
- [ ] **Step 3: Implement the chat mapper and `WidgetService`** as separate bounded bus subscribers. Persist deaths, score, and chatter counts through `WidgetStateStore`; retain seven UTC days, excluding bots and commands by default.
- [ ] **Step 4: Add engine integration tests** `enabled_overlay_binds_and_starts_services`, `disabled_overlay_does_not_bind`, `port_conflict_warns_without_stopping_platforms`, and `reward_media_is_published_by_registered_id`.
- [ ] **Step 5: Wire server, reward wrapper, token, widget store, chat consumer, and shutdown into `Engine::start`.** Bind synchronously so a conflict is reported as a startup warning and does not disable platforms.
- [ ] **Step 6: Run** `cargo test -p syon-engine`; expect engine start and shutdown to leave no detached overlay task.

### Task 10: Add overlay CLI commands and finish documentation

**Files:**
- Modify: `crates/syon/src/cli.rs`
- Modify: `crates/syon/src/commands.rs`
- Modify: `crates/syon/src/main.rs`
- Modify: `README.md`
- Modify: `docs/designs/009-servidor-de-overlays.md`
- Modify: `docs/designs/README.md`
- Modify: `docs/requirements/paridad.md`
- Modify: `docs/deps.md`
- Modify: `docs/estado.md`
- Create: `docs/walkthroughs/WT-0.6.0_03.md`
- Test: the `#[cfg(test)]` modules in the CLI and binary

**Interfaces:**
- Produces: `syon overlay urls` and `syon overlay token --regenerate`; URLs include the token only in command output, never in startup logs. `syon run` reports `http://127.0.0.1:<port>` without the token.
- Phase F6 remains incomplete until Task 5’s persistence gate and the OBS live checklist are completed.

- [ ] **Step 1: Add failing CLI tests** `overlay_urls_lists_fourteen_pages`, `overlay_token_requires_regenerate_flag`, and `run_url_never_contains_token`; assert usage and exact route names.
- [ ] **Step 2: Run** `cargo test -p syon`; expect the overlay subcommands and URL output to be absent.
- [ ] **Step 3: Implement CLI parsing/output and errors** with the existing hand-written parser and command style; never log or include token values in error context.
- [ ] **Step 4: Update phase/parity/dependency/design indexes and the walkthrough.** Record completed checks, P33/P28 or live OBS checks still pending, risks, changed files, and sign as `Copilot-V`.
- [ ] **Step 5: Run final required checks:** `cargo fmt --all --check`, `cargo check --workspace --locked`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked`, `cargo xtask docs-check`, `cargo xtask arch-check`, `cargo deny --manifest-path Cargo.toml check`, and `cargo machete .`; expect all to pass before marking the relevant work complete.
- [ ] **Step 6: Run the author’s OBS checklist** for all fourteen pages, reward image/video/audio, Kick/Twitch emotes, each widget command and visibility toggle, refresh snapshots, and simultaneous open pages during media playback; record any unavailable live case in `docs/estado.md` rather than claiming it passed.
