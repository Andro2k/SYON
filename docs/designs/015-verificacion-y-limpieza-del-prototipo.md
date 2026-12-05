# Diseño 015: verificación unificada y retirada del prototipo

- Estado: Implementado
- Fase: Transversal
- Fecha: 2026-12-05
- Origen: petición del autor; el prototipo `kick-console` ya no se usa y el flujo de validación está duplicado entre `validar.sh`, la CI y la documentación.

## Objetivo

Ofrecer un comando portable, breve y canónico para que cualquier persona o IA compruebe el workspace, y hacer que la CI ejecute ese mismo flujo en Linux y Windows. Retirar el prototipo de Kick, que ya fue migrado al workspace.

## Alcance

- Añadir `cargo xtask verify`, que ejecute formato, `cargo check`, Clippy, pruebas, `docs-check` y `arch-check` en orden y se detenga ante el primer fallo.
- Usar las funciones internas existentes de `docs-check` y `arch-check`, sin invocar xtask recursivamente.
- Capturar la salida de las herramientas: mostrar solo el paso y el resumen al tener éxito; ante un fallo, mostrar el comando, el código de salida y las últimas líneas útiles.
- Hacer que el job `check` de CI invoque `cargo xtask verify` después de preparar las bibliotecas nativas de TTS.
- Mantener `cargo-deny` y `cargo-machete` en el job de auditoría independiente, que instala esas herramientas.
- Eliminar `validar.sh` y `prototypes/kick-console`, retirar la exclusión obsoleta de Cargo y limpiar sus pasos de CI, caché, tabla de dependencias, aviso ignorado de `chrono` y documentación operativa.
- Conservar las menciones históricas del prototipo en walkthroughs ya cerrados.

## Fuera de alcance

- Cambiar las reglas, el orden o la cobertura de las comprobaciones actuales del workspace.
- Fusionar la auditoría de dependencias con compilación y pruebas.
- Cambiar los comandos de verificación histórica que aparecen en walkthroughs.
- Añadir dependencias.

## Enfoques considerados

1. **`cargo xtask verify` portable (elegido):** aprovecha la herramienta Rust existente, funciona en Windows y Linux y permite que CI y agentes compartan el mismo comando. Mantiene la auditoría en su job especializado.
2. **Conservar `validar.sh` como orquestador:** implica Bash en las máquinas locales y adaptar la CI de Windows a Bash; mantiene otro script con una lista paralela de comandos.

Se elige el primer enfoque para tener una interfaz multiplataforma y una sola definición ejecutable de las comprobaciones principales.

## Criterios de salida

- `cargo xtask verify` ejecuta cada comprobación vigente, conserva el código de salida y detiene la secuencia ante el primer fallo.
- La salida exitosa es compacta; el fallo conserva información suficiente para localizarlo.
- CI llama a `cargo xtask verify` en Ubuntu y Windows y conserva la auditoría de dependencias.
- No hay referencias operativas al prototipo ni al script retirados.
- El diseño y el índice pasan a `Implementado` al completar el cambio.
