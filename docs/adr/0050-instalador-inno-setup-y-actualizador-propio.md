# ADR-0050: instalador con Inno Setup y actualizador propio

- Estado: Aceptado
- Fecha: 2026-12-14

## Contexto

F10 pide instalar y actualizar SYON en Windows. El autor quiere que la persona no descargue nada aparte, y la voz
necesita un modelo de unos 145 MB. SignPath no concedió la firma gratuita, así que el instalador va sin firmar.

## Decisión

Se distribuye un instalador de Inno Setup, que descarga el modelo de voz al instalar, y SYON consulta GitHub
Releases para actualizarse ejecutando el instalador nuevo. El detalle está en el
[diseño 020](../designs/020-distribucion.md).

## Alternativas consideradas

- Velopack: añade una dependencia y no se ha comprobado su encaje con la firma.
- ZIP portable: no cumple el criterio de la fase.
- Meter el modelo en el instalador: cada actualización lo arrastraría.

## Consecuencias

- Hay un crate nuevo (`syon-update-github`) y código propio de actualización que mantener.
- Instalar la voz necesita internet.
- Windows avisa con SmartScreen al ejecutar un instalador sin firma.
- Cada versión descarga el instalador completo, sin el modelo.
- Las dependencias nuevas de Rust se registran en `docs/deps.md` en el parche que las añada.
