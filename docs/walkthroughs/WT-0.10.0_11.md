# WT-0.10.0_11: revocar la sesión de Kick al desconectar (P118)

## Contexto

El 2026-12-17 Kick cambió `/oauth/revoke`: exige las credenciales de la aplicación por Basic Auth, el token va en el
cuerpo del formulario y revocar uno de los dos tokens revoca ambos. SYON no avisaba a Kick al desconectar la cuenta, así
que el token seguía siendo válido hasta caducar. Base: `d4b6d36` de `ui/design-system`.

## Cambios

- **`syon-platform-kick`:** `OAuthClient::revoke` envía el token de renovación (o el de acceso si no hay) con
  `token_type_hint`, y repite una vez si Kick responde 503. Cuatro pruebas nuevas con el servidor falso.
- **`syon-engine`:** `Engine::forget_session` recibe las credenciales de la aplicación y, en Kick, lanza la revocación en
  segundo plano antes de borrar la sesión local, que se borra aunque la revocación falle.
- **`syon-ui`:** `Bridge::disconnect_platform` recibe las credenciales y el botón «Desconectar» de Ajustes se las pasa.
- **Documentos:** P118 (por probar) y P119 (libre: aceptar o rechazar canjes con la API oficial de Kick).

La `redirect_uri` que SYON envía ya coincide exactamente con la registrada si es `http://localhost:8080/auth/callback`;
no hizo falta cambiar el código por la nueva regla de coincidencia exacta.

## Parches

`0001` el código y `0002` los documentos y este walkthrough (el `WT-0.10.0_10` lo tomó el estilo de los widgets).

## Verificación

Ejecutado con Rust 1.100.1: las cuatro pruebas nuevas de `oauth_client.rs` (`revocar_*`), `cargo check` de
`syon-engine` y `syon-ui`, `cargo fmt --check` y `cargo clippy --all-targets -D warnings` de `syon-platform-kick`,
`syon-engine` y `syon-ui`. No ejecutado, por indicación del autor: `cargo test --workspace --locked`, `xtask arch-check`,
`deny` y `machete`.

## Riesgos conocidos

- La revocación es de mejor esfuerzo: si se cierra SYON justo después de desconectar, puede no llegar a enviarse.
- Falta probarla contra Kick real (P118).

## Firma

Firmado: Claude-C · 2026-12-17 · base d4b6d36 · parches 0001 y 0002 · concluido
