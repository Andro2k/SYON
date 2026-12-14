# Diseño 019: distribución (instalador y actualizador)

- Estado: Propuesta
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
versión de SYON. Tamaños y SHA-256 salen del [manifiesto](../tts-package-manifest.example.json) (unos 145 MB); una
prueba de `xtask` exige que el guion del instalador coincida con él.

Cada archivo es una entrada de `[Files]` con `external download ignoreversion onlyifdoesntexist`, `Hash`,
`DestName` y `ExternalSize`
([documentación](https://jrsoftware.org/inno-setup/documentation/topic_filessection.htm)). Si falla la descarga,
SYON debe quedar instalado, sin voz, y ejecutar otra vez el instalador debe completarla.

## 4. Construcción y firma

Un workflow `release.yml`, lanzado por una etiqueta `vX.Y.Z` en un ejecutor de GitHub:

1. Comprueba que la etiqueta coincide con la versión del workspace.
2. Compila con las credenciales de las plataformas, que solo recibe este trabajo ([ADR-0018](../adr/0018-credenciales-de-aplicacion-incrustadas.md)).
3. Envía `syon.exe` a SignPath; el autor aprueba la petición.
4. Construye el instalador con el ejecutable firmado y lo envía a firmar (segunda aprobación).
5. Crea el release en borrador con el instalador y `SHA256SUMS`.
6. El autor firma `SHA256SUMS` en su equipo (D4), adjunta la firma y publica.

Las DLL de terceros no se firman en nombre de SYON. La política de firma se publica en `docs/` y se enlaza desde el
README.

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

## 6. Decisiones a aceptar

| Id | Decisión | Recomendación |
|----|----------|---------------|
| D1 | Instalador | Inno Setup, por usuario, sin administrador (elegido) |
| D2 | Modelo de voz | Lo descarga el instalador; si falla, SYON se instala sin voz |
| D3 | Cuándo actualizar | Consulta al abrir, avisa y pide confirmación; se puede desactivar |
| D4 | Verificación de la descarga | Firma minisign de `SHA256SUMS` con una clave que solo tiene el autor; añade `minisign-verify` |
| D5 | Versión | Única, en `[workspace.package]`; la primera pública es `0.10.0` |
| D6 | Firma de Windows | SignPath desde GitHub Actions, con dos aprobaciones por release |
| D7 | Al desinstalar | Conservar `~/.SYON` |
| D8 | Plataforma | Solo Windows x64 en esta fase |

Sobre D4: un SHA-256 publicado junto al instalador detecta descargas dañadas, pero no protege si alguien entra en la
cuenta de GitHub. La firma sí, a cambio de un paso manual en cada release y de guardar bien la clave.

## 7. Por comprobar

- Que un fallo de descarga en `[Files]` permita terminar la instalación; si no, se usa `[Code]` de Inno Setup.
- Que `onlyifdoesntexist` evite la descarga, y no solo la copia, y que desinstalar borre lo descargado.
- Las DLL necesarias en un Windows limpio, incluido el runtime de Visual C++.
- Cómo firmar el desinstalador con un firmante remoto.
- Que la solicitud a SignPath esté aprobada y qué exige sobre los componentes de terceros.

## 8. Bloqueos antes de publicar (autor)

P50 (licencia del modelo, que también cubre publicar sus archivos), los términos de Kick y Twitch sobre secretos
incrustados, los de YouTube, y el cierre de F9.

## 9. Plan de parches

1. Versión única del workspace y prueba de coherencia del manifiesto.
2. Guion de Inno Setup y `cargo xtask package`; probar instalación y desinstalación en un Windows limpio.
3. Workflow `release.yml` sin firma, a un release en borrador.
4. Firma con SignPath y política de firma.
5. Puerto `UpdateSource` y adaptador, con pruebas sobre respuestas fijas.
6. Engine e interfaz del actualizador.
7. Prueba de actualizar de una versión a la siguiente y cierre.
