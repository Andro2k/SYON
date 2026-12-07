# WT-0.8.0_06: contraste de los webhooks con un receptor propio (P63)

## Contexto

[WT-0.8.0_04](WT-0.8.0_04.md) cerró F8 con el contraste de Discord y dejó abierto P63: el receptor propio con la firma, un
canje real, `/webhooks` en la TUI y las constantes de D6. El autor lo hizo el 2026-12-06 con `syon_receptor.py`, un
receptor local que comprueba `X-SYON-Signature-256`. Este cambio solo registra el resultado; no toca código.

## Resultado del contraste (capturas y `syon.log` del autor)

- `syon webhooks add receptor --events reward,chat --generate-secret` creó el destino y `syon webhooks test receptor`
  respondió 200 en 8 ms; el receptor marcó la firma como correcta.
- Con `syon run`, un canje real de Kick llegó como `reward/kick` con la firma correcta. Un canje sin asociación de overlay
  («oh ma gaa») también llegó: el webhook no depende de que el overlay tenga asociación.
- `/webhooks disable receptor` dejó el destino fuera (el canje de ese momento no llegó) y `/webhooks enable receptor` lo
  volvió a activar; el engine avisó de la recarga en vivo en cada caso.
- Con el receptor en `--fail 2`, el mismo evento llegó tres veces con el mismo id, a los 0,0 s, 0,6 s y 2,9 s de su marca
  de tiempo, y se aceptó a la tercera. Las esperas (unos 0,6 s y 2,3 s) caen dentro de lo previsto: aleatorias entre cero
  y `min(30 s, 2^fallos)`.
- Constantes de D6: no piden cambios. En vivo no se ejercitaron el descarte tras 4 intentos ni el límite de 1000
  pendientes, que cubren las pruebas del engine; el 1,5 s es la espera al cerrar y los 30 s, el tope de la espera.
- El aviso de falta de credenciales de Kick y Twitch y el mensaje «No hay plataformas con envío disponible» salieron
  porque esa ejecución no tenía `SYON_KICK_CLIENT_ID`, `SYON_KICK_CLIENT_SECRET`, `SYON_TWITCH_CLIENT_ID` ni
  `SYON_TWITCH_CLIENT_SECRET` en el entorno. Según el autor, las tiene y con ellas funciona; no es un fallo de SYON.

## Cambios por capa

- **Documentación:** P63 pasa a `docs/pendientes-hechos.md` como «Hecho por lo hecho»; se abre P68 con lo que no se vio
  (el evento `chat`, `--fail 4` para el descarte y `/webhooks reload` tras editar `webhooks.toml`); el diseño 014, la
  paridad y la fila de F8 reflejan lo contrastado.
- Sin cambios en ningún crate, en F7 ni en F9.

## Parches

1. `docs(estado): reservar WT-0.8.0_06 y tomar P63`
2. `docs(design): registrar el contraste de P63 y abrir P68 con el resto`
3. `docs(walkthrough): cerrar WT-0.8.0_06`

## Archivos afectados

`docs/estado.md`, `docs/pendientes-hechos.md`, `docs/designs/014-webhooks-salientes.md`, `docs/requirements/paridad.md` y
este archivo.

## Verificación ejecutada

- `cargo xtask docs-check`: sin problemas, tras cada parche y tras `git am` sobre un clon limpio de `origin/master`.
- No ejecutado: `cargo xtask verify`, que ejecuta el autor (regla de `AGENTS.md`); los parches solo cambian
  documentación y no hay cambios de dependencias.

## Riesgos conocidos

- El evento `chat`, el descarte tras 4 intentos y `/webhooks reload` tras editar a mano `webhooks.toml` siguen sin verse
  en vivo (P68).

## Firma

Firmado: Claude-D · 2026-12-06 · base 84dc3ea · concluido
