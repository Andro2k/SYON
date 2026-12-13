# WT-0.9.0_67 — Enter y avisos en Música

## Contexto

El autor indicó que crear una playlist no funcionaba. Base: `31c4730`.

## Cambios

- `views/music.rs`: Enter envía los campos de pedir pista, playlist nueva y añadir pista; el aviso de
  la última orden pasa de «Pedir una pista» a la franja sobre la rejilla.

## Pendiente

No se reprodujo el fallo. Si sigue, probar `syon music playlist create <nombre>` para saber si es de la
interfaz o del almacenamiento.

## Verificación

Solo `cargo fmt --all --check`. Sin compilar ni probar: a cargo del autor.
