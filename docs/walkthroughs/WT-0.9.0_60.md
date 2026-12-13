# WT-0.9.0_60 — La pantalla de Música en una rejilla reordenable

## Contexto

Las tarjetas cambiaban de alto al entrar canciones y empujaban el resto. El autor pidió usar
`GridLayout`. Base: `5f68216`.

## Cambios

- `views/music.rs`: seis widgets (sonando, pedir, recientes, cola, tendencias y playlists) con alto
  fijo y desplazamiento interno. La cola ocupa la columna derecha y sustituye a «A continuación»,
  que repetía sus primeras pistas. El aviso de la última orden pasa al widget de pedir.
- `views/panel.rs` (nuevo): el marco de widget, compartido con el panel de inicio.
- `views/dashboard.rs`: usa ese marco y separa los widgets.
- `assets.rs`: iconos `Search`, `ListMusic`, `TrendingUp` y `ListVideo`; `music.ftl`: textos.

## Límites

- La disposición no se guarda al cerrar SYON.

## Verificación

Solo `cargo fmt --all --check`. Sin compilar ni probar: a cargo del autor.
