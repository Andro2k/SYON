# WT-0.4.2_14: P13 y P14

## Contexto

Cierra dos de los pendientes que dejó la revisión de [WT-0.4.2_09](WT-0.4.2_09.md): P13 (Kick) y P14 (Twitch).
Base: `origin/master` en `4f0617c`.

## Cambios

- **P13, `syon-platform-kick/src/connector.rs`:** si Kick rechazaba la suscripción al primer feed (el del chat),
  el conector se quedaba en `Connected` sin recibir nada hasta que el silencio lo diera por muerto, más de un
  minuto después. Ahora devuelve un error y la sesión se reconecta con el `Backoff` de siempre. Si falla uno de
  los otros tres feeds solo se avisa, porque el chat funciona sin ellos. Documentado en el
  [ADR-0015](../adr/0015-conexion-al-feed-de-kick.md) y en el README del crate.
- **P14, [ADR-0017](../adr/0017-conexion-a-eventsub-de-twitch.md):** sin cambios de código. La documentación
  de EventSub (consultada el 2026-11-29) exige crear **una** suscripción dentro de los 10 s siguientes a la
  bienvenida, no todas; por eso crear las ocho en serie es válido y no hace falta paralelizar. Se anota en el
  ADR, con lo que pasa si la primera tarda más: Twitch cierra con el código 4003, las demás fallan y, al no
  crearse ninguna, la sesión se reintenta.

## Parches

- `0001-docs-estado-anotar-el-frente-de-P13-y-P14.patch`
- `0002-fix-kick-reconectar-si-Kick-rechaza-la-suscripci-n-a.patch`
- `0003-docs-twitch-confirmar-el-plazo-de-EventSub-tras-la-b.patch`
- `0004-docs-walkthrough-cerrar-P13-y-P14.patch`

## Verificación ejecutada

- Linux, Rust 1.91.1, sobre `origin/master` (`4f0617c`) con los parches aplicados: `fmt --check`,
  `clippy --all-targets -D warnings`, `test --workspace --locked` con **445 pruebas aprobadas, 0 fallidas**
  (dos más que antes, las de P13), `xtask docs-check`, `xtask arch-check`, `cargo deny check` (0.22.2) y
  `cargo machete` (0.10.1), todos sin problemas. `syon-tts-rodio` quedó fuera de `clippy` y de las pruebas
  porque necesita las librerías de audio del sistema.
- La prueba de reconexión de P13 se hizo fallar a propósito sin el arreglo: con el silencio largo que fija
  la prueba, el segundo `handshake` vence su plazo de 5 s. La otra prueba fija que un feed del canal
  rechazado no reconecta.

## Límites

- P13 reconecta con la espera creciente, no al instante: si Kick rechazara el feed del chat de forma
  permanente (un `chatroom_id` equivocado, por ejemplo), la conexión reintentaría para siempre con esperas de
  hasta 30 s y un aviso en el registro cada vez. Detectar esos ids mal puestos es P22.
- P14 se apoya en la documentación de Twitch, que avisa de que el plazo puede cambiar. No se probó contra el
  servicio real.
