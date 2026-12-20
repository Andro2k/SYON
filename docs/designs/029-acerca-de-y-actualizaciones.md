# Diseño 029: «Acerca de» y actualizaciones

- Estado: Aceptado
- Fecha: 2026-12-17
- Fase: F9 (interfaz) y F10 (distribución)

## Contexto

«Acerca de» solo muestra la versión, un botón de buscar y enlaces. El autor quiere, como en Sonora, ver las notas de la
versión, elegir si SYON se actualiza solo y ver quién contribuye. Completa el [diseño 020](020-distribucion.md) (D3) y
el [diseño 016](016-interfaz-gpui-kit.md).

## Decisiones

- **D1. Notas de versión de GitHub.** Las de la versión instalada salen de `releases/tags/vX.Y.Z` y las de la nueva, del
  cuerpo de `releases/latest`, así se leen antes de instalar. Se muestran como Markdown. Se piden una sola vez por
  sesión, al abrir Ajustes por primera vez; no al arrancar.
- **D2. Instalar automáticamente.** Ajuste opcional, desactivado, que solo actúa con «Buscar actualizaciones al abrir»
  activo y en Windows. Instala solo cuando la búsqueda del arranque encuentra una versión nueva, nunca con SYON ya en
  marcha, y muestra el aviso «Actualizando SYON». Cambia la parte de D3 que exigía confirmación
  ([ADR-0055](../adr/0055-instalar-actualizaciones-sin-preguntar.md)).
- **D3. Colaboradores.** Hasta 10 cuentas de usuario (sin bots) de `contributors`, con su imagen de 96 px bajada por el
  engine: solo de `avatars.githubusercontent.com`, hasta 256 KB y por el formato real de los bytes. Sin imagen se
  muestran las iniciales.
- **D4. Distribución de la página.** Cabecera; Actualizaciones (versión y estado, **Buscar**, buscar al abrir, instalar
  automáticamente); Novedades; Proyecto; Hecho con ♥ por; Créditos. «Buscar al abrir» se mueve de General a esta página.
- **D5. Fuera de alcance.** El canal Estable/Beta necesita versiones con sufijo y listar releases: va aparte. El autor lo canceló el 2026-12-20 (P125): no se hará.

## Riesgos

- GitHub limita a 60 peticiones por hora sin autenticar: se hacen 3 + 10 imágenes por sesión, y todo falla en silencio.
- Sin red, las notas y los colaboradores muestran un aviso; el resto de la página funciona.
