# WT-0.11.0_03: correcciones de la bienvenida y de Acerca de para 0.11.0

## Contexto

Al probar la actualización de 0.10.1 a 0.11.0 (ambas en borrador) el autor encontró detalles que corregir antes de publicar. Base: `57daaf9` de `master`. Agente: Claude-C.

## Cambios

- `syon-ui/src/bridge.rs` y `models.rs`: `UiMessage::MusicFeedbackQuiet`. Lo que la pantalla de Música pide sola al abrirse (playlists e historial) ya no lanza el aviso «No se pudo con la música» cuando la música está desactivada; las órdenes de la persona siguen avisando.
- `views/welcome.rs`: el paso 1 ofrece idioma (Sistema, Español, English) además del tema, con las mismas opciones que Ajustes. Las tarjetas del paso 3 van en dos columnas de igual ancho y cada fila las estira a la misma altura.
- `views/settings.rs`: las novedades de **Acerca de** se abren con un botón **Ver novedades** en un diálogo con desplazamiento; si no hay notas, la fila dice por qué.
- `assets/i18n/{es,en}`: claves `welcome-language-label`, `welcome-theme-label` y `settings-about-notes-open`.
- `docs/releases/v0.11.0.md`: las tres correcciones en las notas.

## Verificación

Sin compilador en el entorno: `cargo fmt`, `clippy`, `cargo test -p syon-ui` y `cargo xtask docs-check` quedan a cargo del autor. Se añadió una prueba en `models.rs` (`lo_que_la_musica_pide_al_abrir_no_lanza_un_aviso_emergente`).

## Pendiente del autor

Reconstruir el borrador de 0.11.0 (borrar el actual antes del merge) y repetir la prueba de actualización.
