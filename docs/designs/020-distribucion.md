# Diseño 020: distribución (instalador y actualizador)

- Estado: Aceptado (aceptado el 2026-12-14; SignPath no se concedió, ver D6; la firma de `SHA256SUMS` pasó a Actions el 2026-12-19, ver D4)
- Fase: F10
- Fecha: 2026-12-14
- Origen: petición del autor. Ya eligió Inno Setup con actualizador propio y que la persona no descargue nada aparte.

## 1. Alcance

Instalar y actualizar SYON en Windows x64 con un solo archivo, publicado en GitHub Releases. Criterio de salida del
[roadmap](../roadmap.md): instalación y actualización probadas en Windows.

Quedan fuera: Linux, ARM, la Microsoft Store, actualizaciones por diferencias y canales beta.

## 2. Enfoques considerados

| Enfoque | A favor | En contra | Resultado |
|---|---|---|---|
| Velopack | Instalador y actualizador juntos, con diferencias | Dependencia nueva; sin comprobar su encaje con SignPath | Descartado |
| Inno Setup y actualizador propio | La firma va en dos pasos claros | Hay que escribir el actualizador; cada versión se baja entera | **Elegido por el autor** |
| ZIP portable y aviso | Lo más rápido | No instala ni actualiza | Descartado |

## 3. Qué se instala

En `{localappdata}\Programs\SYON`, por usuario y sin permisos de administrador:

| Archivo | Origen |
|---|---|
| `syon.exe` | `cargo build --release -p syon --locked` |
| `sherpa-onnx-c-api.dll`, `onnxruntime.dll` | El mismo archivo de sherpa-onnx, con versión y SHA-256 fijos, que usa la CI |
| `LICENSE`, avisos de terceros ([ADR-0031](../adr/0031-reproduccion-de-musica-con-rodio-y-symphonia.md)) | Repositorio y dependencias |
| `resources\tts\supertonic-3-int8-2026-05-11\` | El modelo y su licencia OpenRAIL-M, descargados al instalar |

El engine ya busca el modelo en esa carpeta, así que no cambia. El acceso directo abre `syon.exe` sin argumentos.
`ffmpeg` sigue siendo opcional y no se incluye.

### 3.1 Modelo de voz

Los siete archivos del modelo y la licencia se publican como adjuntos de un release propio,
`modelo-voz-supertonic-3-int8-2026-05-11`, **marcado como preliminar** para que GitHub no lo dé como la última
versión de SYON. Lo crea el workflow `modelo-voz.yml` desde el archivo oficial de sherpa-onnx, comprobando cada
SHA-256 del [manifiesto](../tts-package-manifest.example.json) (unos 145 MB).

`cargo xtask package` genera desde ese manifiesto el código que el instalador usa para descargar solo lo que
falte, con la página de descarga de Inno Setup. Si falla, avisa, instala SYON sin voz y ejecutar otra vez el
instalador la completa.

## 4. Construcción

El workflow `release.yml` corre en un ejecutor de Windows de GitHub:

1. En `master`, comprueba que la versión del workspace aún no tiene release y que existen sus notas en `docs/releases/`.
2. Compila con las credenciales de las plataformas, que solo recibe este trabajo ([ADR-0018](../adr/0018-credenciales-de-aplicacion-incrustadas.md)).
3. Ejecuta `cargo xtask package` y obtiene el instalador y `SHA256SUMS`.
4. Firma `SHA256SUMS` con minisign (D4), comprueba la firma con la clave pública de la aplicación y crea el release en borrador con `SHA256SUMS.minisig` adjunto; lanzado a mano (`workflow_dispatch`), solo deja el instalador como artefacto.
5. El autor revisa el borrador, prueba el instalador y publica.

## 5. Actualizador

```text
syon-app            puerto UpdateSource y tipos Version y Release
syon-update-github  adaptador nuevo: consulta, descarga y verificación
syon-engine         decide cuándo consultar y lanza el instalador
syon-ui             aviso, progreso y ajuste en «Acerca de»
```

`xtask/src/arch_check.rs` necesita el prefijo `syon-update-`.

1. Al abrir, sin frenar el arranque, consulta la última versión publicada. Sin red solo queda una línea en el log.
2. Si es mayor, muestra un aviso. Nada se descarga sin que la persona acepte.
3. Descarga a `~/.SYON/cache/updates` y verifica firma y SHA-256. Si no coinciden, borra y avisa.
4. Lanza el instalador en modo silencioso y cierra SYON del todo, aunque esté activo el segundo plano.
5. El instalador reemplaza los archivos y vuelve a abrir SYON. El modelo que ya existe no se baja otra vez.

Los datos de `~/.SYON` no se tocan al actualizar ni al desinstalar.

## 6. Decisiones

| Id | Decisión | Recomendación |
|----|----------|---------------|
| D1 | Instalador | Inno Setup, por usuario, sin administrador (elegido) |
| D2 | Modelo de voz | Lo descarga el instalador; si falla, SYON se instala sin voz |
| D3 | Cuándo actualizar | Consulta al abrir, avisa y pide confirmación; se puede desactivar |
| D4 | Verificación de la descarga | Firma minisign de `SHA256SUMS`; añade `minisign-verify`. La clave estaba solo en el equipo del autor; desde el 2026-12-19 la guarda el entorno `release` de GitHub y firma el workflow ([ADR-0058](../adr/0058-firmar-sha256sums-en-github-actions.md)) |
| D5 | Versión | Única, en `[workspace.package]`; la primera pública es `0.10.0` |
| D6 | Firma de Windows | Sin firma: SignPath no se concedió (cambio del 2026-12-14). Windows avisará con SmartScreen |
| D7 | Al desinstalar | Conservar `~/.SYON` |
| D8 | Plataforma | Solo Windows x64 en esta fase |

Sobre D4: un SHA-256 publicado junto al instalador detecta descargas dañadas, pero no protege si alguien entra en la
cuenta de GitHub. La firma sí. Al principio costaba un paso manual en cada release; con ADR-0058 lo hace el workflow y a cambio la clave secreta vive en GitHub: quien tenga permisos de administrador en el repositorio puede usarla. Como el autor es la única persona con acceso, se acepta.

## 7. Por comprobar

- El guion de Inno Setup y los dos workflows no se han ejecutado todavía.
- Que la descarga del modelo, su fallo y la desinstalación se comporten como dice la sección 3.
- Las DLL necesarias en un Windows limpio, incluido el runtime de Visual C++.

## 8. Bloqueos antes de publicar (autor)

P50 (licencia del modelo, que también cubre publicar sus archivos), los avisos de licencias de terceros y el cierre
de F9. El 2026-12-21 el autor decidió que los términos de Kick, Twitch y YouTube no bloquean la publicación; siguen
sin verificar ([ADR-0018](../adr/0018-credenciales-de-aplicacion-incrustadas.md)).

## 9. Plan de parches

1. Versión única del workspace.
2. Guion de Inno Setup y `cargo xtask package`.
3. Workflows `release.yml` y `modelo-voz.yml`.
4. Prueba en un Windows limpio (autor) y correcciones.
5. Puerto `UpdateSource` y adaptador, con pruebas sobre respuestas fijas.
6. Engine e interfaz del actualizador.
7. Prueba de actualizar de una versión a la siguiente y cierre.
