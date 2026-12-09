# Recursos de la aplicación

Archivos que no son código y que usa la aplicación ([ADR-0041](../docs/adr/0041-recursos-de-la-aplicacion-en-assets.md)).

| Carpeta | Qué contiene | Quién lo usa |
|---------|--------------|--------------|
| `i18n/<idioma>/` | Textos de la interfaz en Fluent (`.ftl`), un archivo por pantalla | `crates/syon-ui/build.rs` los incrusta al compilar |
| `icons/` | `syon.ico` (ejecutable de Windows) y `syon-1024.png`, el original | `crates/syon/syon.rc` |
| [`fonts/`](fonts/README.md) | Tipografías propias; hoy no hay | Nadie todavía |
| [`themes/`](themes/README.md) | Temas propios; hoy no hay | Nadie todavía |

Las páginas de los overlays se quedan en `crates/syon-overlay-http/src/pages/`: son el código de ese adaptador. Los
logos del README del repositorio siguen en `.github/images/`.
