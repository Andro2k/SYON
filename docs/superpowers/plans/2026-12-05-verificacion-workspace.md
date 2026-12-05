# Unified Workspace Verification Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Provide `cargo xtask verify` as the concise portable verification command used by local agents and CI, and remove the obsolete Kick prototype and shell validator.

**Architecture:** Extend the existing Rust `xtask` command dispatcher with a cross-platform orchestrator. It runs Cargo checks sequentially, calls the existing documentation and architecture checks directly, and prints captured output only on failure. CI keeps native TTS setup and dependency audits in their current dedicated job.

**Tech Stack:** Rust 2024, Cargo, GitHub Actions YAML, Markdown.

**Spec:** `docs/designs/015-verificacion-y-limpieza-del-prototipo.md`

## Global Constraints

- Preserve workspace dependency direction and add no dependencies.
- Keep `cargo check --workspace --locked` without `--all-targets`.
- Keep Clippy on all targets with `-D warnings`, and tests locked.
- CI runs on Ubuntu and Windows; TTS native library setup remains required before tests.
- `cargo-deny` and `cargo-machete` remain in the separate audit job.
- Retain historical prototype mentions in closed walkthroughs.

## Review Focus

- Child-process failure: return nonzero, stop later checks, and show useful trailing output.
- Windows process launch: use Cargo from the environment or PATH without shell-specific syntax.
- Documentation and architecture violations: preserve their existing detail and failure behavior.
- CI: both OS matrix entries run the same verifier after native dependency setup.
- Prototype removal: no live Cargo, CI, dependency-audit, or setup instruction still points to it.

---

### Task 1: Implement `xtask verify`

**Files:**
- Create: `xtask/src/verify.rs`
- Modify: `xtask/src/main.rs`
- Test: `xtask/src/verify.rs` unit tests

**Interfaces:**
- Consumes: `docs_check::check`, `arch_check::load_members`, `arch_check::check`.
- Produces: `verify::run(root: &Path) -> ExitCode`, dispatched by `cargo xtask verify`.

- [x] Define the verification sequence and a unit test asserting the exact check order and Cargo arguments.
- [x] Implement sequential child-process execution, concise success output, fail-fast behavior, and a bounded failure excerpt.
- [x] Call documentation and architecture validation directly and report their existing problem messages.
- [x] Run focused xtask tests and `cargo xtask verify`.

### Task 2: Remove the obsolete Kick prototype

**Files:**
- Delete: `prototypes/kick-console/`
- Delete: `validar.sh`
- Modify: `Cargo.toml`, `deny.toml`, `docs/deps.md`, `README.md`, `AGENTS.md`, `docs/designs/007-identidad-propia-de-kick.md`, `docs/adr/0003-arquitectura-hexagonal-workspace.md`, `docs/adr/0033-licencia-gpl-3-0-or-later.md`, `crates/syon-platform-kick/README.md`

- [x] Remove the prototype directory and its Cargo workspace exclusion.
- [x] Remove its dedicated dependencies section and the `chrono` advisory exception that existed only for it.
- [x] Replace operational references to `validar.sh` with `cargo xtask verify` and explicit audit commands.
- [x] Keep historical walkthrough descriptions intact.
- [x] Search the repository for remaining operational references to either removed path.

### Task 3: Unify CI and close documentation

**Files:**
- Modify: `.github/workflows/ci.yml`, `docs/designs/015-verificacion-y-limpieza-del-prototipo.md`, `docs/designs/README.md`, `docs/estado.md`
- Create: `docs/walkthroughs/WT-0.8.0_02.md`

- [x] Replace the duplicated workspace check steps in CI with `cargo xtask verify`; remove prototype-specific cache and audit steps.
- [x] Preserve dependency audit setup and commands for the root workspace.
- [x] Confirm design index and design status both say `Implementado` and P58 is `Hecho`.
- [x] Record files, checks run, limitations, and the Codex-V signature in the walkthrough.
- [x] Run repository checks and inspect the final diff for historical-versus-operational references; the remote CI and an external YAML linter were not available.
