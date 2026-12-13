# WT-0.9.0_66 — Probar otro cliente de YouTube cuando el 403 llega a mitad de descarga

## Contexto

El autor pidió los pasos 3 y 4 de P97 (diseño 017) tras un 403. En su registro, VISIONOS dio el audio,
el servidor lo rechazó, la renovación dio el mismo resultado y la pista se saltó sin probar IOS_PRODUCER,
TV Samsung ni el embebido: no se cumplía todavía el criterio de entrada del diseño. Base: `414b66e`.

## Cambios

- `syon-music-youtube/src/client.rs`: si la dirección renovada también se rechaza, se pasa al siguiente
  cliente desde cero. El aviso dice cuántos bytes iban descargados. Prueba nueva.
- `syon-music-youtube/README.md`: la regla.

## Pendiente

Los pasos 3 y 4 siguen sin implementar. Se decide con el registro de pistas reales tras este cambio.

## Verificación

Solo `cargo fmt --all --check`. Sin compilar ni probar: a cargo del autor.
