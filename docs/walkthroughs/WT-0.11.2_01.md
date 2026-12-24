# WT-0.11.2_01: desplazamiento sin rueda, ventana aparte del chat, enlaces y avatares

## Contexto

Sugerencia enviada desde SYON 0.11.1 en Windows (contacto Yunior64) y recogida por el autor: no le funciona la
rueda del ratón, pide el chat en una ventana aparte y avisa de que no salen las fotos de quien escribe ni se pueden
pulsar los enlaces. Base: `14f4310` de `ui/design-system`. Rama: `ui/0.11.2`. Agente: Claude-C.

## Cambios por capa

- `syon-app`: `find_link` reconoce enlaces `http://`, `https://` y `www.`; descarta los que llevan usuario antes del
  dominio. El tope de un avatar pasa de 256 KiB a 1 MiB.
- `syon-ui`, desplazamiento: la barra lateral queda siempre visible (antes dependía del ajuste de Windows) y se añade
  donde no la había. El botón central desplaza lo que haya bajo el ratón, manteniéndolo y arrastrando, o con un clic
  para empezar y otro para terminar (`scroll.rs`).
- `syon-ui`, chat: enlaces pulsables con la dirección en un globo; botón «Ventana aparte»; un avatar que no llegó se
  vuelve a pedir a los dos minutos cuando esa persona escribe otra vez.

## Parches

1. `fix(ui)`: desplazamiento sin rueda.
2. `fix(chat)`: enlaces pulsables.
3. `fix(chat)`: avatares.
4. `feat(chat)`: ventana aparte.
5. `chore(release)`: versión 0.11.2 y este walkthrough.

## Archivos afectados

`crates/syon-app`, `crates/syon-ui`, `assets/i18n/{es,en}/chat.ftl`, `docs/adr/0043-avatares-de-usuarios-en-sqlite.md`,
`docs/estado.md`, `Cargo.toml` y `Cargo.lock`.

## Verificación

- `cargo fmt --check`, `cargo clippy -p syon-app -p syon-ui --all-targets -- -D warnings` y `cargo test -p syon-app`
  (239 pruebas, antes de los últimos ajustes de `syon-ui`), en Linux con Rust 1.100.1 y `DOCS_RS=1` para no bajar las
  bibliotecas de sherpa-onnx.
- `cargo xtask docs-check` y `cargo xtask arch-check`: sin problemas.
- No ejecutadas, a cargo del autor: pruebas de `syon-ui` y del workspace, `deny`, `machete` y la prueba en Windows.

## Pendiente de comprobar en Windows

- La barra lateral y el botón central en cada pantalla, en los diálogos y en el Panel.
- La ventana aparte: abrir, cerrar y salir de SYON con ella abierta.
- Los avatares: la causa no se pudo reproducir. Si siguen sin salir, las líneas «avatares:» de Registros dicen por qué.
