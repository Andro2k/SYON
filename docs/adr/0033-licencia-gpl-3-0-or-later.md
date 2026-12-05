# ADR-0033: SYON se publica bajo GPL-3.0-or-later

- Estado: Aceptada por el autor el 2026-12-04
- Fecha: 2026-12-04

## Contexto

El repositorio no declaraba ninguna licencia, y sin ella nadie más puede usar, copiar ni modificar el código (todos los
derechos reservados). El autor quiere que otras personas puedan mejorar SYON y que esas mejoras vuelvan a estar
disponibles. Al diseñar la música ([diseño 011](../designs/011-musica-y-playlists.md), sección 10) apareció además la
pregunta de qué licencia podía llevar SYON si se tomaba código de [Sonora](https://github.com/sonorahq/sonora), que es
GPL-3.0-or-later.

## Decisión

1. Todo el código de SYON se licencia como **GPL-3.0-or-later**. El texto está en [`LICENSE`](../../LICENSE) y cada
   crate del workspace lo declara con `license.workspace = true` (valor `GPL-3.0-or-later` en `[workspace.package]`).
2. La regla de [AGENTS.md](../../AGENTS.md) sobre Sonora no cambia: sigue siendo referencia de ideas y no se copia su
   código. Que ahora las licencias sean compatibles no autoriza a copiar sin decidirlo.
3. La política de dependencias no cambia: las licencias copyleft de las dependencias siguen pidiendo un ADR
   ([ADR-0004](0004-politica-de-dependencias.md)) y `cargo deny` sigue comprobando la lista de `deny.toml`.

## Alternativas consideradas

- **MIT o Apache-2.0.** Permisivas y habituales en Rust, pero permiten que alguien publique una versión mejorada
  cerrada, que es justo lo que el autor quiere evitar.
- **AGPL-3.0.** Cubre también el uso como servicio en red, que SYON no ofrece: es una aplicación de escritorio.
- **Sin licencia.** No permite que otros contribuyan ni usen el código.

## Consecuencias

- Las dependencias actuales (MIT, Apache-2.0, BSD, ISC, Zlib, Unicode-3.0 y MPL-2.0) se pueden combinar con una obra
  GPL-3.0. Esto no es asesoría legal.
- Quien distribuya SYON, o una versión modificada, debe ofrecer el código fuente con esa misma licencia.
- **Sigue pendiente [P50](../estado.md#pendientes-por-tomar):** los pesos de Supertonic-3 tienen licencia OpenRAIL-M, con
  restricciones de uso que la GPL no admite como condición adicional sobre el programa. Mientras el modelo se distribuya
  como un paquete de datos aparte, que SYON descarga o instala, y no como parte del código, la pregunta es qué términos
  acompañan a ese paquete; conviene leer la licencia completa antes de distribuir.
- El prototipo histórico `kick-console` no declaraba licencia; su carpeta se retiró en WT-0.8.0_02 (2026-12-05).
