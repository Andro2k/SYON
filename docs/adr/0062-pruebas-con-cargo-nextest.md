# ADR-0062: pruebas de `verify` con cargo-nextest

- Estado: Aceptado
- Fecha: 2026-12-31

## Contexto

Una prueba colgada dejaba `cargo xtask verify` y la CI parados sin decir cuál era: `cargo test` no limita el tiempo
de cada prueba y `verify` captura su salida.

## Decisión

`xtask verify` ejecuta las pruebas con cargo-nextest 0.9.154, con un límite de 120 s por prueba en
`.config/nextest.toml`, y los doctests con `cargo test --doc`.

## Alternativas consideradas

Poner en xtask un límite a todo el paso: no siempre nombra la prueba y en Windows su proceso puede quedar vivo.

## Consecuencias

Hay que instalar cargo-nextest para usar `verify`. Cada prueba corre en un proceso propio, así que una que dependa de
compartir estado con otra fallará. No es una dependencia del binario.
