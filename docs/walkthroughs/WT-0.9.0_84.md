# WT-0.9.0_84: avisos de suscripción en el chat

## Contexto

Último punto del [diseño 021](../designs/021-overlay-de-chat.md).

## Cambios por capa

- Aplicación: ajuste `show_alerts` y evento de aviso.
- Motor, TOML, página e interfaz: tarjeta de suscripción o regalo, con su interruptor.

## Parches

0008 (avisos y este walkthrough).

## Archivos afectados

`crates/syon-{app,storage-toml,engine,overlay-http,ui}`, `assets/i18n/es/chat.ftl`, `docs/`.

## Verificación

- Hasta el parche 0007: el autor informa de que salió bien.
- Este cambio (compilación, clippy, pruebas, OBS): no ejecutado: lo ejecuta el autor.

## Riesgos conocidos

Los avisos no se retiran al banear al usuario.

## Firma

Firmado: Claude-D · 2026-12-14 · base b986b46 · parche 0008 · sin verificar
