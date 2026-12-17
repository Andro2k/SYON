# WT-0.9.0_106: los ajustes de widgets se aplican en vivo

## Contexto

El autor informó de que, en OBS, solo funcionaban el reloj y el temporizador, mientras que el chat, la música y las
recompensas sí. Los widgets leían su configuración (cuáles están activos, sus comandos y la explosión de emotes) solo al
arrancar, y el panel avisaba de que lo guardado se aplicaba al reiniciar SYON. Un widget activado con la aplicación abierta
seguía oculto: su página recibe `visible: false` y no se muestra. El chat y la música ya se aplicaban en vivo desde
WT-0.9.0_82 y WT-0.9.0_86.

## Cambios por capa

- Motor (`syon-engine`): `WidgetState::reconfigure` cambia los widgets activos, sus comandos y la explosión sin tocar los
  contadores, el cronómetro ni el temporizador, y devuelve la visibilidad de cada widget. `WidgetService` escucha un canal de
  ajustes y la publica a las pantallas abiertas. `Engine::save_overlay` envía los ajustes guardados por ese canal.
- Interfaz: el panel de widgets dice «Se aplica de inmediato» y se corrigen los comentarios que decían lo contrario.
- Pruebas: la visibilidad que devuelve `reconfigure` y que un ajuste guardado llega al servicio en marcha.

## Parches

0001 reserva, 0002 corrección, 0003 este walkthrough, 0004 agrupa los canales de ajustes para que clippy acepte
el número de argumentos.

## Archivos afectados

`crates/syon-engine/src/{widgets,overlay,engine,settings_loading}.rs`, `crates/syon-ui/src/{bridge.rs,views/widgets.rs}`,
`assets/i18n/es/widgets.ftl`, `docs/`.

## Verificación

- `rustfmt --check` sobre los archivos de Rust tocados: correcto.
- `cargo clippy`, `cargo test`, `docs-check`, `arch-check`, `cargo xtask verify` y OBS: no ejecutado: lo ejecuta el autor.

## Riesgos conocidos

- El puerto y el token del servidor siguen leyéndose al arrancar; solo los widgets cambian en vivo.
- Los días de retención de los chatters (`retained_days`) se leen al arrancar.
- Si tras esto algún widget sigue sin verse, el motivo no es este: comprobar que su interruptor está activado en la lista.

## Firma

Firmado: Claude-D · 2026-12-16 · base ac9d7cf · parches 0001 a 0003 · parcial: sin compilar ni probar; lo ejecuta el autor
