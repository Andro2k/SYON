# SDD ledger — plan: docs/superpowers/plans/2026-12-05-verificacion-workspace.md

Pre-flight: Task 1 produces `verify::run` and the final validation command uses it; Task 3 consumes it in CI. Tasks 2 and 3 share the prototype removal, which Task 2 owns; Task 3 removes only CI references after that.

Task 1: complete (tests: `cargo test -p xtask verify::tests --offline --locked` → 2 passed; `cargo xtask verify --offline` → all 6 checks passed on the pre-removal tree).

Ruling: the helper scripts could not be launched because Bash execution is denied in this Windows environment; I tracked progress here and ran the plan steps manually. The `.git` directory is read-only, so no commits or format-patch export can be created here.

Review 1: tres findings Minor. Alineé flags de cargo-deny en README, añadí cargo_command con prueba RED/GREEN para mostrar la invocación fallida, y marqué tareas completadas en el plan. Pendiente confirmación de revisión final.
