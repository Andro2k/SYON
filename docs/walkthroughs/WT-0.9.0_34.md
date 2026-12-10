# WT-0.9.0_34: crear recompensas desde SYON (P92)

## Contexto

El autor pidió crear la recompensa en la plataforma desde el formulario de asociación.

## Cambios por capa

- `syon-app`: `NewReward` y `RewardCatalog::create`.
- Kick y Twitch: `POST` de recompensas con un reintento tras renovar el token; permisos `channel:rewards:write` y
  `channel:manage:redemptions`.
- `syon-engine`: `create_platform_reward`, que crea y devuelve la lista actualizada.
- `syon-ui`: `create_reward` en el puente y el modo «Crear una nueva» en el formulario.

## Antes de probar

- Volver a ejecutar `syon login kick` y `syon login twitch`.
- La aplicación de Kick debe tener habilitado el permiso de escritura de recompensas.
- Twitch solo admite recompensas en canales afiliados o socios.

## Fuera de alcance

Color de fondo, editar y borrar recompensas de la plataforma, y pruebas nuevas del `POST`.

## Verificación

`rustfmt --check` (1.97). No ejecutado: compilación, `clippy` ni pruebas.

Agente: Claude-C
