# WT-0.11.2_02: rastro de los avatares que faltan y atajos para las IAs

## Contexto

Probada la WT-0.11.2_01 en Windows, todo va bien salvo que siguen sin verse las fotos de dos cuentas. El autor pide
además quitar lo que cada IA repite o vuelve a buscar. Base: `009903b` de `ui/0.11.2`. Agente: Claude-C.

## Cambios por capa

- Avatares: queda en Registros cuando la plataforma no da foto, cuando su dirección se rechaza y cuando se guarda
  una. No es un arreglo: sirve para encontrar la causa.
- `scripts/entorno-ia.sh`: instala Rust 1.100.1 y las bibliotecas en Ubuntu.
- Guías: `AGENTS.md` gana «Atajos para IAs»; `docs/estado.md` y `docs/desarrollo.md` dejan de copiar sus reglas.

## Parches

1. `fix(chat)`: registro de los avatares.
2. `build(repo)`: script de entorno.
3. `docs(agents)`: atajos y guías sin repeticiones.

## Archivos afectados

`crates/syon-app`, `syon-engine`, `syon-platform-kick`, `syon-platform-twitch`, `scripts/entorno-ia.sh`, `AGENTS.md`,
`docs/estado.md`, `docs/desarrollo.md` y este walkthrough.

## Verificación

- `fmt --check`, `clippy -D warnings` de los cuatro crates tocados y sus pruebas salvo las de `syon-engine`
  (239, 118 y 100 pruebas), `docs-check` y `arch-check`.
- El script instaló el toolchain en una carpeta vacía y compiló un programa mínimo; las bibliotecas ya estaban.
- No ejecutados: `cargo xtask verify`, `deny`, `machete` y la prueba en Windows.

## Notas propuestas para la 0.11.2

`docs/releases/v0.11.2.md` no existe; las líneas, cuando el autor pida crearlo:

- Se puede usar SYON sin la rueda del ratón: barras laterales siempre visibles y clic central.
- El chat se puede abrir en una ventana aparte.
- Los enlaces del chat se pueden pulsar.

## Riesgos conocidos

Las fotos de perfil siguen sin resolver.

## Firma

Firmado: Claude-C · 2026-12-24 · base 009903b · parches 0001 a 0003 · parcial: avatares, anotado aquí y en `docs/estado.md`
