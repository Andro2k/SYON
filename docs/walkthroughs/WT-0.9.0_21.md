# WT-0.9.0_21 — Pantalla de Recompensas en la interfaz

Agente: Claude-sin-etiqueta. Estado: **parcial**: código escrito y comprobado con `fmt` y `clippy` hasta el final del parche 5; las pruebas y la
compilación tras envolver los botones con `pressable` las ejecuta el autor.

## Contexto

A petición del autor: agregar las recompensas en la interfaz (parche 9 del [diseño 016](../designs/016-interfaz-gpui-kit.md), P83). La sección 2 del
diseño 016 pide que, si la interfaz necesita las reglas de alta, edición y baja de asociaciones, suban del binario a `syon-app`, con su prueba y en su
propio parche, y que el binario las use también. Por eso el trabajo empieza por ahí. Las miniaturas de los medios (P38) quedan fuera.

## Cambios por capa

- **`syon-app`**: módulo `reward_admin` con `add_mapping`, `edit_mapping`, `remove_mapping` y `load_editable` sobre el puerto `RewardStore`, el
  tipo `DurationChange` (movido desde el CLI), los datos `NewMapping` y `MappingEdit`, el resultado con avisos (`AdminNote`) y `AdminError` con
  texto en español. Guardar nunca pierde asociaciones que `load` descartó (`WouldLose`). Con 11 pruebas sobre un almacén en memoria.
- **`syon` (binario)**: `rewards add|edit|remove` llama a esos casos de uso y solo da a cada resultado y error la misma línea de consola de antes.
  `cli.rs` importa `DurationChange` de `syon-app`.
- **`syon-engine`**: `Engine::reward_store()` devuelve el `rewards.sqlite3` como `Arc<dyn RewardStore>` para que `syon-ui` no nombre SQLite
  (`arch-check`). Prueba de integración `engine_reward_store.rs`.
- **`syon-ui`**:
  - Puente: `load_reward_mappings`, `add_reward_mapping`, `edit_reward_mapping` y `remove_reward_mapping`, cada una en su hilo. Tras guardar llaman a
    `reload_rewards` y avisan `UiMessage::RewardMappings` con la lista que quedó guardada, o `RewardMappingFailed` con el motivo y sin guardar nada.
  - Modelo: `MappingsState` (sin leer, leídas con avisos de las descartadas, o fallo) y el error del último cambio en `RewardsModel`; una lectura
    nueva borra ese error. `RewardsModel` deja de ser `Eq` porque `RewardMapping` lleva `f32`.
  - Vista `views/rewards.rs`, enlazada en `shell.rs`: lista de asociaciones (plataforma, título, tipo y archivo del medio, volumen, escala, posición y
    duración) con «Editar» y «Quitar» (con confirmación); formulario en diálogo con selector de archivo del sistema; las recompensas de cada
    plataforma con «Cargar» y, en cada una, «Asociar» (abre el formulario con el título) o «Editar» si ya tiene medio; y los diez últimos canjes.
    Convertir lo escrito en `NewMapping` y `MappingEdit` son funciones puras con pruebas sin GPUI. Los botones van con `press::pressable`.
  - Textos en `assets/i18n/es/rewards.ftl` (nuevo) y `nav.ftl` (subtítulo de la pantalla).

## Archivos afectados

`crates/syon-app/src/{reward_admin.rs,lib.rs}`, `crates/syon/src/{rewards.rs,cli.rs}`, `crates/syon-engine/src/engine.rs`,
`crates/syon-engine/tests/engine_reward_store.rs`, `crates/syon-ui/src/{bridge.rs,models.rs,shell.rs,views/mod.rs,views/rewards.rs}`,
`crates/syon-ui/README.md`, `assets/i18n/es/{rewards.ftl,nav.ftl}`, `docs/designs/016-interfaz-gpui-kit.md`, `docs/estado.md`.

## Verificación

Ejecutado, sobre `9c34236` salvo lo que se dice:

- `cargo fmt --all`.
- `cargo clippy -p syon-app -p syon-engine -p syon-ui -p syon --all-targets --locked -- -D warnings`: limpio, antes de envolver los botones de
  `views/rewards.rs` con `pressable`.
- `cargo test -p syon-app`: 143 pruebas en verde (con las 11 nuevas), sobre `cece5fb`, antes del último `git rebase`.
- `cargo xtask docs-check`: sin problemas, con las filas de `docs/estado.md`.

**No ejecutado** (lo ejecuta el autor):

- `cargo test` de `syon-engine` (incluida `engine_reward_store`), `syon-ui` y `syon`: las 22 pruebas de texto de `rewards.rs` del binario deben seguir en verde.
- `cargo clippy` de `syon-ui` tras envolver los botones con `pressable`.
- `cargo xtask arch-check` y `cargo xtask verify` (`verify` lo ejecuta el autor por regla).
- La pantalla vista en una ventana real: alta, edición y baja, el selector de archivos y la carga de las recompensas de Kick y Twitch.

## Riesgos

- El selector de archivos (`prompt_for_paths`) y los diálogos solo se han comprobado compilando, no en una ventana.
- Si el engine rechaza un dato (archivo que no es un medio, título repetido), el aviso sale en la pantalla, no en el formulario, que ya se cerró.
- Sin miniaturas de los medios (P38) ni vista previa del canje.
- Las asociaciones se leen al abrir la pantalla y con «Actualizar»: un cambio hecho con `syon rewards` mientras la ventana está abierta no se ve hasta entonces.
