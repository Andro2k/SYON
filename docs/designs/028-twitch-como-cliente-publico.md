# Diseño 028: Twitch como cliente público con PKCE

- Estado: Propuesto
- Fecha: 2026-12-17
- Fase: F10

## Objetivo

Que el instalador no lleve ningún `client_secret` de Twitch. Hoy lo incrusta
([ADR-0018](../adr/0018-credenciales-de-aplicacion-incrustadas.md)) y el acuerdo de desarrollador de Twitch pide mantener
las claves en secreto.

## Decisiones propuestas

- **D1. Código de autorización con PKCE y aplicación «Public».** Twitch lo documenta para aplicaciones de escritorio
  ([Getting OAuth Access Tokens](https://dev.twitch.tv/docs/authentication/getting-tokens-oauth/)). Se conservan el
  navegador, el callback local y la página de confirmación. El flujo de código de dispositivo se descarta: obliga a
  cambiar la interfaz sin ganar nada en un escritorio con navegador.
- **D2. Sin secreto en ningún punto.** Ni el canje del código ni la renovación envían `client_secret`.
- **D3. Sin convivencia.** No se mantiene el flujo confidencial como alternativa: quien desarrolla usa también una
  aplicación «Public».
- **D4. Kick no cambia.** Ya usa PKCE y sigue enviando su secreto
  ([ADR-0014](../adr/0014-oauth-de-kick.md)).

## Cambios

| Dónde | Cambio |
| --- | --- |
| `syon-platform-twitch` (`config.rs`, `oauth_client.rs`) | Quitar `client_secret`; generar `code_verifier` y `code_challenge` (S256) por cada inicio de sesión y enviarlos como hace Kick |
| `syon-engine` (`credentials.rs`, `engine.rs`) | Las credenciales de Twitch son solo el `client_id`; las de Kick siguen siendo una pareja |
| `syon` (`credentials.rs`, `build.rs`) | Retirar `SYON_TWITCH_CLIENT_SECRET` |
| `.github/workflows/release.yml` | Retirar el secreto de Twitch |
| Documentos | ADR nuevo que sustituye a ADR-0018 en lo de Twitch, `README.md` y `docs/desarrollo.md` |

`syon-platform-twitch` necesita `sha2`, que ya está en el workspace.

## Renovación de la sesión

En un cliente público el `refresh_token` sirve una sola vez y caduca a los 30 días sin usarse
([Refreshing Access Tokens](https://dev.twitch.tv/docs/authentication/refresh-tokens)). `session.rs` ya guarda las
credenciales tras renovar y serializa la renovación dentro del proceso. Quedan dos casos:

- Dos procesos a la vez (la interfaz y `syon run`) pueden gastar el mismo token. Ante un rechazo, se vuelve a leer el
  almacén antes de pedir un inicio de sesión.
- Si el rechazo persiste, la pantalla de conexiones pide iniciar sesión de nuevo con un mensaje claro.

## Pasos del autor

1. Registrar en la consola de Twitch una aplicación nueva de tipo «Public» con la misma URL de callback: el tipo de la
   actual no se puede cambiar.
2. Cambiar `SYON_TWITCH_CLIENT_ID` en los secretos de GitHub.
3. Tras publicar el cambio, revocar el secreto anterior o borrar la aplicación anterior. Las versiones antiguas dejan de
   poder iniciar sesión.

Los usuarios vuelven a iniciar sesión una vez. Las recompensas creadas por la aplicación anterior solo las puede editar
esa aplicación, así que hay que comprobarlo antes de borrarla y recrearlas con la nueva si hace falta.

## Criterio de salida

- Ni el binario ni el workflow de release contienen un secreto de Twitch.
- Las pruebas de `oauth_client.rs` comprueban `code_challenge`, `code_verifier` y que no se envía `client_secret`.
- En vivo: inicio de sesión desde cero, renovación tras caducar el token y gestión de recompensas.
