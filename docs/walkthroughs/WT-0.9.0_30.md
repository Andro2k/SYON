# WT-0.9.0_30: Recompensas en cuadrícula de tarjetas

## Contexto

El autor pidió una vista de biblioteca (tarjetas), quitar las secciones de recompensas por plataforma y canjes,
llevar el historial a un panel lateral derecho y poner una barra de herramientas.

## Cambios (solo `syon-ui` y textos)

- `views/rewards.rs`: `Toolbar` con búsqueda (título o archivo), filtro Todas/Kick/Twitch, actualizar, historial y
  nueva asociación; cuadrícula con una tarjeta de alta y una por asociación; `RewardHistory` en un `Sheet`.
- `assets.rs`: iconos `RefreshCw`, `Image`, `Video` y `Volume2`.
- `shell.rs`: la vista recibe la ventana, que necesita el campo de búsqueda.
- `rewards.ftl` y README del crate.

## Consecuencias

Ya no se listan las recompensas creadas en la plataforma: el título se escribe en el formulario. `list_rewards` y
`CatalogState` siguen en el puente y los modelos, sin que ninguna pantalla los use.

## Verificación

`rustfmt --check` (1.97) sin cambios. No ejecutado: compilación, `clippy` y pruebas (la toolchain 1.100.1 no estaba
disponible).

Agente: Claude-C
