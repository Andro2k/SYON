# ADR-0032: TUI interactiva en el binario con `ratatui` y `crossterm`

- Estado: Propuesta
- Fecha: 2026-12-04

## Contexto

`syon run` (el comando por defecto al ejecutar `cargo run -p syon`) arranca el `Engine`, imprime en consola los eventos de Kick y Twitch y lee líneas de `stdin` para enviarlas al chat (`@kick`, `@twitch`). Sin embargo, esa consola tiene dos limitaciones importantes:

1. Todo lo que llega del chat o de los observadores se imprime sobre `stdout` y pisa la línea que el usuario está escribiendo.
2. No se puede interactuar con el resto de las funcionalidades (`tts`, `overlay`, `rewards`, estado) sin cerrar `syon run` o abrir otra terminal (donde además los cambios en SQLite no recargan el `Engine` vivo).

Se requiere una interfaz de terminal interactiva al estilo de Antigravity CLI, con feed desplazable, barra de estado, cuadro de entrada fijo y menú emergente de autocompletado al escribir `/`.

## Decisión

Adoptar `ratatui = "0.30"` y `crossterm = "0.29"` exclusivamente en el binario `crates/syon` para construir la TUI interactiva de `syon run`, manteniendo intacta la separación hexagonal (ningún crate de dominio, aplicación, adaptadores ni `syon-engine` depende de ellos).

## Alternativas consideradas

- **REPL plano sobre `stdin`/`stdout` sin dependencias**: no evita que los mensajes entrantes del chat rompan la línea de entrada y no ofrece menú emergente de autocompletado `/`.
- **`rustyline` con `ExternalPrinter`**: resuelve la edición de línea y el historial, pero no ofrece un panel con barra de estado, área de eventos con scroll independiente ni popup de comandos al estilo Antigravity CLI.
- **Esperar a la interfaz gráfica de F9 (`GPUI`)**: deja sin resolver la ergonomía de la consola durante todo el desarrollo previo a F9.

## Consecuencias

- `crates/syon` suma `ratatui` y `crossterm` (licencia MIT); el resto del workspace no cambia sus dependencias ni rompe `arch-check`.
- Cuando la entrada/salida estándar no es un TTY (por ejemplo, en tuberías o redirecciones), `syon run` conserva el modo de consola plano como respaldo.
- Debe garantizarse mediante una guarda RAII (`Drop`) que la terminal siempre salga del modo raw y de la pantalla alternativa al cerrar o ante un error.
