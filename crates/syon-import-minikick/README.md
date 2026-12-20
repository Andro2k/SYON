# syon-import-minikick

Adaptador de importación de SYON (F9, [diseño 030](../../docs/designs/030-importar-configuracion-de-minikick.md)). Lee el
respaldo JSON que exporta MiniKick (`MiniKick_Backup_<fecha>.json`) y lo traduce a un `ImportPlan` de `syon-app`. No
guarda nada y no toca los datos del usuario: la vista previa y la aplicación las hace el engine con las reglas de fusión
de `syon-app` (`preview_import` y `apply_import`).

## Qué lee

| Bloque del respaldo | Va a | Notas |
| --- | --- | --- |
| `rewards` | Asociaciones de recompensa | Solo Kick y Twitch. Un volumen entre 1 y 100 o una escala mayor que 10 se leen como porcentaje y el plan lo avisa |
| `commands` propios | `chat.commands` | Una expresión regular (`is_regex`) viaja en `aliases` y pasa a `pattern`; se valida con el motor `regex`, sin *look-around* |
| `commands` con respuesta `[PLUGIN_…]` | `chat.builtins` | Se reconoce por el `trigger` (`sr`, `skip`, `vol`, `so`, `death`, `topchatters`, `cronometro`, `s`…); su nombre en MiniKick pasa a alias |

Lo demás se cuenta en `ImportPlan::left_out` con su motivo: ajustes, widgets, playlists, alertas, filtros de spam,
programación y webhooks. `settings` nunca se lee, así que `giphy_api_key` y
`youtube_cookie_source` no llegan al plan.

## Cómo lee

La lectura es tolerante ([ADR-0013](../../docs/adr/0013-json-tolerante-en-adaptadores.md)): ignora las claves que no
conoce, acepta listas como JSON, como texto JSON o separadas por comas, y un elemento que no vale se omite con su motivo
en lugar de abortar. Exige `_metadata.app == "MiniKick"` y, ante otra versión que la 1.6, avisa pero sigue.

Un permiso desconocido **no se adivina**: el comando se omite y se explica, para no abrirlo ni cerrarlo por error.

## Uso

```rust
let plan = syon_import_minikick::read_backup_file(path)?;
```
