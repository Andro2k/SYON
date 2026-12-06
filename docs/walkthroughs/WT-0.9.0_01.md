# WT-0.9.0_01: diseño 016 de la interfaz con GPUI Kit (F9) y cierre de F4

## Contexto

El autor comprobó el 2026-12-06 que la voz se oye y funciona, `read_own_messages` incluido, y dio F4 por cerrada. Pidió
después el plan de F9 con GPUI Kit. Las reglas de `AGENTS.md` piden un diseño antes del código y un ADR por cada
dependencia nueva, así que este cambio solo escribe documentación: no toca ningún crate ni `Cargo.toml`.

«GPUI Kit» es `gpui-kit` de Longbridge (0.12.0 el 2026-12-06, Apache-2.0). Lo que se dice de él sale de su ficha en
crates.io y del código publicado de `gpui-kit`, `gpui-base`, `gpui-component` y `gpui-pre` 0.3.15, descargados y leídos;
no se compiló nada de él en este repositorio.

## Cambios

**Documentación**

- F4 pasa a «Cerrada» en `docs/estado.md` y su fila de la paridad a «Hecho»; P57 pasa a «Hecho». P41 (paquete de Windows) y
  P50 (licencia OpenRAIL-M) no se tocan y siguen abiertos.
- [ADR-0036](../adr/0036-gpui-kit-para-la-interfaz.md) (propuesta): GPUI a través de `gpui-kit =0.12.0` en un crate
  `syon-ui`. Concreta el ADR-0005 sin contradecirlo; el ADR-0005 y el índice lo enlazan.
- [Diseño 016](../designs/016-interfaz-gpui-kit.md) (propuesta): alcance, arquitectura de `syon-ui` (app, puente con el
  bus, modelos y vistas), pantallas con la API del engine que usa cada una, spike con sus seis criterios y su puerta de
  decisión, plan de trece parches, dependencias y decisiones D1 a D9 (P61).
- El diseño incluye la pantalla de webhooks porque F8 quedó implementada mientras se escribía (`WT-0.8.0_03`); el ADR-0035 de
  webhooks ya existía, por eso el de la interfaz es el 0036.
- Índice de diseños, roadmap, paridad y fase F9 de `docs/estado.md` al día; pendientes nuevos P61 (decidir) y P62
  (ejecutar, bloqueado por P61).

## Parches

1. `docs(estado)`: tomar el frente de F9 y reservar este walkthrough.
2. `docs(estado)`: cerrar F4 y P57 por decisión del autor.
3. `docs(design)`: proponer el diseño 016 y el ADR-0036 y sincronizar los índices (van juntos porque se enlazan).
4. `docs(walkthrough)`: este walkthrough y el cierre de la fila del frente.

## Archivos afectados

`docs/estado.md`, `docs/requirements/paridad.md`, `docs/roadmap.md`, `docs/adr/0005-ui-gpui-directo.md`,
`docs/adr/0036-gpui-kit-para-la-interfaz.md` (nuevo), `docs/adr/README.md`, `docs/designs/016-interfaz-gpui-kit.md`
(nuevo), `docs/designs/README.md` y `docs/walkthroughs/WT-0.9.0_01.md` (nuevo).

## Verificación

- `cargo xtask docs-check`: sin problemas.
- `cargo xtask arch-check`: sin problemas (16 crates), sobre un clon limpio de `origin/master` (`3e0c086`) con los cuatro parches aplicados con `git am` sin `-3`.
- No ejecutadas: `fmt`, `clippy`, `test`, `deny` y `machete`, porque el cambio no toca código ni dependencias.

## Riesgos conocidos

- GPUI Kit y `gpui-pre` no declaran `rust-version`: con el toolchain `1.91.1` puede no compilar. Es lo primero que mide
  el parche 2 del plan; subir el toolchain es una decisión del autor (D9).
- Todo lo afirmado sobre la biblioteca está sin probar aquí; el spike es la prueba.
- La cuenta de trece parches es una estimación.
- P41 y P50 siguen abiertos aunque F4 esté cerrada: el autor solo confirmó que la voz se oye y funciona.

## Firma

Firmado: Claude-B · 2026-12-06 · base 3e0c086 · parches 0001 a 0004 · concluido
