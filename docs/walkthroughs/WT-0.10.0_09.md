# WT-0.10.0_09: buscar actualizaciones al abrir

## Contexto

El autor quiere cerrar lo de las actualizaciones para poder retirar las versiones ya publicadas. P115 cubre lo que
faltaba del diseño 020 (D3): buscar al abrir, avisar y poder desactivarlo. Base: `2ef40be`.

## Cambios por capa

- **`syon-app`:** `UiSettings::check_updates`, activo por defecto.
- **`syon-storage-toml`:** lo guarda y lee en `[ui]`; un valor que no es booleano descarta la sección, como los demás.
- **`syon-ui`:** al abrir, si está activo, busca y deja una notificación cuando hay una versión nueva; interruptor en
  **Ajustes → General**. Instalar sigue exigiendo pulsar **Actualizar**.
- **Versión:** `0.10.1` y sus notas, para que la `0.10.0` pueda retirarse.

## Parches

0009 reserva; 0010 P115; 0011 versión, notas y este cierre.

## Archivos afectados

`Cargo.toml`, `Cargo.lock`, `crates/syon-app`, `crates/syon-storage-toml`, `crates/syon-ui`,
`crates/syon-engine/tests/engine_ui_settings.rs`, `assets/i18n/es/` y `docs/`.

## Verificación

- `cargo fmt --all --check`, `clippy` y pruebas de `syon-app` (190) y `syon-storage-toml` (58): correctos.
- `syon-ui`, `syon-engine` y `verify`: no ejecutado: lo ejecuta el autor.

## Riesgos conocidos

- La notificación y el interruptor no se vieron en pantalla.
- El aviso solo sale si hay red y GitHub responde; si falla, queda en el log y no molesta.
- La `0.10.0` no avisa de nada, porque no trae este cambio: quien la tenga actualiza desde **Acerca de**.

## Firma

Firmado: Claude-B · 2026-12-17 · base 2ef40be · concluido
