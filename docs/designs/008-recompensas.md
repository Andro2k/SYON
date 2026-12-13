# Diseño 008: recompensas (F5)

- Estado: Implementado (verificado en vivo el 2026-12-13). Aceptado el 2026-11-30 (D1 a D7); implementados los parches 2 a 5 y 7 del plan (P28, [WT-0.5.0_11](../walkthroughs/WT-0.5.0_11.md)); las miniaturas (parche 6) son de F9 (P38)
- Fase: F5
- Fecha: 2026-11-29
- Origen: P5 de `docs/estado.md` (hecho al proponer este diseño; su aceptación sigue pendiente en P27)

## 1. Objetivo y alcance

Paridad con la función «Recompensas, con miniaturas» de MiniKick
([paridad](../requirements/paridad.md)): cuando alguien canjea una recompensa de puntos del canal, SYON
busca qué medio (vídeo, imagen o audio) está asociado a ella y lo manda a una pantalla de overlay con el
volumen, la escala y la posición configurados.

**Dentro:** el modelo de una asociación recompensa → medio, su almacenamiento, el servicio del engine que
reacciona al canje, el puerto hacia el overlay, el contrato de las miniaturas y un plan de parches.

**Fuera:** el servidor del overlay y su página (F6, que lo comparte con alertas, música y chat), la
interfaz de edición (F9), el registro de canjes para estadísticas y la gestión remota de recompensas
(crear, editar y borrar en Kick y Twitch; sección 7). Lo último necesita permisos nuevos y una decisión del
autor antes de entrar en un parche.

## 2. Qué hace MiniKick

Leído en su código (`e4d7502`, 2026-11-25), para saber qué se pide de paridad y qué no conviene copiar:

| Pieza | Archivo de MiniKick | Comportamiento |
|-------|---------------------|----------------|
| Asociación | `backend/database/rewards_storage.py` | Tabla SQLite `obs_rewards`. Clave `plataforma:título`. Guarda ruta del medio, volumen, escala, `pos_x`, `pos_y`, posición aleatoria, miniatura (PNG en un BLOB) y, copiados de la plataforma, `reward_id`, coste, descripción, color y si pide texto |
| Servicio | `backend/services/rewards/rewards_service.py` | Busca la asociación por plataforma y título; comprueba que el archivo exista; dispara el overlay; registra el canje |
| Canje | `frontend/window/rewards_handler.py` | Descarta un canje repetido (clave plataforma, usuario, título y `int(reloj / 8)`), muestra un aviso, escribe una línea en el chat, procesa y, si el archivo falta, avisa con otro aviso |
| Overlay | `assets/overlays/rewards/rewards.html` | Cola de 50 alertas; una a la vez. Imagen con duración (5 s por defecto), vídeo y audio hasta que terminan; vigilante que corta lo atascado. Posición en `px` o, si es aleatoria, entre el 0 % y el 70 % de la pantalla |
| Miniaturas | `backend/services/rewards/thumbnail_service.py` | PNG de hasta 128 px; imagen escalada, vídeo con un fotograma, audio sin miniatura; regeneración en segundo plano |
| Gestión remota | `rewards_controller.py` y los proveedores de Kick y Twitch | Lista, crea, edita y borra recompensas en la plataforma (título, coste, descripción, color, pide texto) |

Lo que **no** se copia tal cual:

- **La ventana de 8 s para deduplicar** parte el tiempo en cubos fijos: dos canjes iguales con un segundo
  de diferencia que caen a ambos lados del límite suenan los dos, y un canje legítimo repetido dentro de
  los mismos 8 s se pierde. El adaptador de Twitch ya descarta mensajes repetidos por su id
  (`syon-platform-twitch/src/messages.rs`); para Kick no se sabe si hace falta. Propuesta: no
  deduplicar en el servicio y confirmarlo en vivo (decisión D5).
- **Los BLOB de miniaturas en la base de datos.** Se guardan como archivos de la caché (sección 6).
- **Mezclar la copia de la recompensa remota con la asociación local.** Coste, color y descripción son
  datos de la plataforma, no de la asociación (sección 7).

## 3. Punto de partida en SYON

- `EventKind::RewardRedeemed { user, title, input }` existe y lo producen los traductores de Kick y de
  Twitch, ya contrastados en vivo el 2026-11-28. **No lleva el id de la recompensa**, solo el título.
- El bus de eventos admite consumidores independientes que no se bloquean entre sí
  ([ADR-0003](../adr/0003-arquitectura-hexagonal-workspace.md) y regla «El bus nunca bloquea»); los comandos
  de F3 ya son uno (`syon-engine/src/commands.rs`).
- Los permisos actuales bastan para **recibir** canjes: Twitch pide `channel:read:redemptions`; Kick no
  necesita ninguno para el feed. Para **gestionar** recompensas harían falta `channel:manage:redemptions`
  en Twitch y los permisos de recompensas de Kick (por confirmar en su documentación); hoy Kick pide solo
  `user:read`, `channel:read` y `chat:write`.
- Ya hay un puerto de reproducción de audio (`AudioPlayer`, [ADR-0022](../adr/0022-reproduccion-de-audio-con-rodio.md)),
  pensado para la voz del TTS.

## 4. Modelo en `syon-app`

Tipos puros y sus puertos, sin I/O. Las asociaciones son datos del usuario, no preferencias, así que van
en su propio almacén y no en `settings.toml`.

```rust
/// Recompensa de una plataforma, por plataforma y título. La comparación recorta los espacios y no
/// distingue mayúsculas (decisión D6).
pub struct RewardKey { pub platform: Platform, pub title: String }

/// Cómo se muestra el medio. Los valores fuera de rango se acotan al leer los ajustes, no al mostrarlos.
pub struct RewardMapping {
    pub key: RewardKey,
    pub media: PathBuf,            // la ruta puede no existir: se comprueba al canjear
    pub volume: f32,               // 0.0..=1.0
    pub scale: f32,                // > 0
    pub position: RewardPosition,
    pub duration: Option<Duration>, // solo para imágenes
}

pub enum RewardPosition { At { x: i32, y: i32 }, Random }

pub enum MediaKind { Image, Video, Audio }   // por extensión, como el overlay de MiniKick

/// Lo que recibe el overlay. Lleva la ruta resuelta y el tipo, y no el usuario ni el texto escrito.
pub struct RewardAlert { pub title: String, pub media: PathBuf, pub kind: MediaKind, /* volumen, escala, posición, duración */ }

pub trait RewardStore: Send + Sync {            // SQLite, detrás del adaptador de almacenamiento
    fn load(&self) -> Result<Vec<RewardMapping>, RewardStoreError>;
    fn save(&self, mappings: &[RewardMapping]) -> Result<(), RewardStoreError>;
}

pub trait AlertOverlay: Send + Sync {            // lo implementa el servidor de F6
    fn show(&self, alert: &RewardAlert) -> Result<(), OverlayError>;
}
```

`MediaKind::from_extension` replica las listas de MiniKick (imágenes: png, jpg, jpeg, gif, webp, svg, bmp,
avif; audio: mp3, wav, ogg, flac, m4a, aac, wma; el resto, vídeo). Una extensión desconocida se rechaza
al guardar la asociación y no al canjear.

## 5. Engine: `RewardService`

Un consumidor del bus, como el de comandos, en `syon-engine/src/rewards.rs`:

1. Recibe `RewardRedeemed`; ignora el resto. Con título en blanco no hace nada.
2. Busca la `RewardKey` en las asociaciones cargadas al arrancar (se recargan con una llamada del engine,
   no vigilando el archivo). Sin asociación: `log::info!("recompensas: sin asociación para …")` y termina,
   como MiniKick, porque la mayoría de recompensas no tiene medio.
3. Comprueba que el archivo exista **fuera del hilo del runtime** (`spawn_blocking`): si falta, deja un
   `log::warn!` con la ruta y devuelve un resultado que la interfaz de F9 convertirá en aviso.
4. Llama a `AlertOverlay::show`. Un fallo se registra y no detiene el servicio.

El texto que el usuario escribe al canjear (`input`) **no** se manda al overlay en F5: MiniKick tampoco lo
hace. Es dato de terceros y quedaría para una decisión posterior.

**Sin cola propia.** La cola de 50 alertas y el vigilante de lo atascado son del overlay (F6), porque el
fin de un vídeo solo lo sabe quien lo reproduce. El puerto es de envío: `show` no espera a que termine. Si
F6 decide otra cosa, este diseño se corrige antes de F6.

## 6. Almacén y miniaturas

- **`rewards.sqlite3`** en la carpeta de datos (`~/.SYON/data`, [ADR-0020](../adr/0020-carpeta-personal-punto-syon.md)),
  con el esquema y las escrituras protegidos por transacciones. El adaptador vive en `syon-storage-sqlite`,
  separado de `syon-storage-toml`; la decisión de usar SQLite está en [ADR-0023](../adr/0023-almacen-sqlite-para-recompensas.md).
  Una asociación inválida se descarta una a una y se registra; no impide cargar las demás.
- **Miniaturas como archivos** en `~/.SYON/cache/rewards/<hash-de-la-ruta>.png`, de hasta 128 px, no como
  BLOB. Son datos derivados y se regeneran; borrar la caché es seguro.
- **Quién las genera** (D4): imágenes con una librería de decodificación; vídeo con un fotograma, que sin
  una librería de vídeo exigiría `ffmpeg` como **proceso externo detrás de un trait** (regla de
  dependencias de AGENTS.md, como el TTS); audio sin miniatura. Generarlas solo hace falta cuando exista la
  interfaz, así que el contrato (`ThumbnailGenerator`, ruta de la caché y regeneración en segundo plano)
  se define en F5 y las implementaciones pueden esperar a F9.

## 7. Gestión remota de recompensas (propuesta aparte)

MiniKick crea, edita y borra recompensas desde su ventana. Separar esto del resto porque:

- Pide **permisos nuevos**, así que las sesiones guardadas dejan de valer y hay que volver a iniciar
  sesión en cada plataforma (por confirmar en la documentación de ambas).
- En Twitch, las recompensas creadas por la API solo las puede editar o borrar **la misma aplicación
  (`client_id`) que las creó** (por confirmar en la documentación de Helix). SYON usa su propia aplicación,
  así que **no podrá gestionar las recompensas creadas con MiniKick**, aunque sí leerlas y mostrarlas.
- Necesita la interfaz para tener sentido (F9) y un puerto nuevo por plataforma.

Propuesta: F5 se queda en lo local (secciones 4 a 6), que no pide permisos nuevos, y la gestión remota se
diseña como un anexo (diseño 009) cuando el autor decida D3. Los datos de la plataforma (coste, color,
descripción, `reward_id`) **no** se copian a la asociación local: se consultan cuando se necesiten.

## 8. El binario `syon`

Mientras no haya interfaz ni overlay, F5 es comprobable solo por consola:

- `syon rewards list`: asociaciones, con el aviso de las que apuntan a un archivo que no existe.
- `syon rewards add <plataforma> "<título>" <archivo> [--volume N] [--scale N] [--pos X,Y|--random]` y
  `syon rewards remove <plataforma> "<título>"`.
- `syon run` registra cada canje con su asociación (o sin ella) por la consola de eventos, sin overlay. El
  resultado llega por un observador opcional del `RewardService` (`Engine::observe_rewards`, P39), que recibe
  el evento y el `RewardOutcome`; el binario lo formatea en una línea bajo la del canje. `run` lee las
  asociaciones solo al arrancar y nadie llama a `Engine::reload_rewards` hasta F9 (decisión del autor,
  2026-12-02).

La edición completa vive en F9; estos comandos existen para contrastar F5 en vivo sin depender de ella.

## 9. Dependencias

SQLite es el almacén elegido ([ADR-0023](../adr/0023-almacen-sqlite-para-recompensas.md)) y la biblioteca Rust
que lo conecta es `rusqlite` 0.42.0, con `bundled` y sin funciones por defecto
([ADR-0024](../adr/0024-biblioteca-sqlite-para-recompensas.md), con su fila en `docs/deps.md` y `cargo deny` en
verde sin tocar `deny.toml`). También requieren ADR y fila en `docs/deps.md` una librería de imágenes para las
miniaturas (D4) y `ffmpeg` como programa externo para los fotogramas de vídeo. Las miniaturas se difieren a F9.

## 10. Plan de parches

1. `docs(design)`: aceptación del diseño 008 y [ADR-0023](../adr/0023-almacen-sqlite-para-recompensas.md); antes de usar una biblioteca SQLite se añade su ADR y fila de dependencia.
2. `feat(app)`: `RewardKey`, `RewardMapping`, `MediaKind`, `RewardAlert`, los puertos `RewardStore`,
   `AlertOverlay` y `ThumbnailGenerator`, con las pruebas del modelo (acotado, extensiones, comparación de claves).
3. `feat(storage)`: crate adaptador `syon-storage-sqlite` y archivo `rewards.sqlite3`, con una asociación
   inválida descartada sin perder las demás.
4. `feat(engine)`: `RewardService` con un `AlertOverlay` falso en las pruebas (con asociación, sin ella,
   archivo ausente, fallo del overlay y título en blanco).
5. `feat(syon)`: `syon rewards list|add|remove` y la línea de canje en la consola.
6. `feat`: miniaturas, según D4.
7. `docs`: walkthrough de cierre, paridad y estado.

Estado del plan: hechos el 2 ([WT-0.5.0_07](../walkthroughs/WT-0.5.0_07.md)), el 3, el 4 (con `LogOverlay`, hasta F6) y
el 5 y el 7 ([WT-0.5.0_11](../walkthroughs/WT-0.5.0_11.md)). Del 5 queda fuera la línea de canje con su
asociación en la consola de `run` (P39). El 6, las miniaturas, se difiere a F9 (P38).

## 11. Criterio de salida

- Un canje con asociación llama una vez a `AlertOverlay::show` con el medio, el tipo y los valores de la
  asociación; sin asociación o con título en blanco no llama; con el archivo ausente no llama y deja una
  advertencia con la ruta.
- Un fallo del overlay no detiene el servicio ni a los demás consumidores del bus.
- Una asociación inválida en SQLite no impide cargar las demás.
- Contraste en vivo (autor): canjear una recompensa en Kick y en Twitch y ver la línea de la asociación
  correcta en la consola. El overlay completo se contrasta con F6.

## 12. Riesgos y pendientes

- **El canje solo trae el título.** Si el streamer renombra la recompensa en la plataforma, la asociación
  deja de coincidir sin aviso. Con el id de la recompensa en `RewardRedeemed` se evitaría, pero cambia el
  dominio (F1) y los dos traductores, que ya están contrastados: queda como D7, no entra por defecto.
- **Títulos repetidos** en una misma plataforma: las dos plataformas lo permiten o lo prohíben de forma
  distinta (por confirmar). Con claves repetidas gana la primera y se registra el aviso al cargar.
- **Rutas absolutas** guardadas en SQLite se rompen si se mueve la carpeta de medios; se aceptan, como en
  MiniKick, y se avisa al listar.
- **El overlay no existe hasta F6.** Hasta entonces `AlertOverlay` solo tiene la implementación de pruebas y
  una que registra la alerta en el log; no se puede oír ni ver un canje en un directo.
- **Los medios son datos de terceros.** El overlay de F6 no debe servir cualquier ruta del disco, solo las
  de asociaciones registradas (MiniKick lo hace con un token de sesión y una lista de archivos).

## 13. Decisiones acordadas con el autor

| Id | Decisión | Acuerdo |
|----|----------|---------|
| D1 | Almacén de las asociaciones | SQLite, como MiniKick; decisión registrada en [ADR-0023](../adr/0023-almacen-sqlite-para-recompensas.md). La biblioteca Rust se decide con ADR antes de incorporarla. |
| D2 | Quién reproduce el medio | Solo el overlay de F6; `AudioPlayer` queda como alternativa si el overlay no se usa. |
| D3 | Gestión remota de recompensas | Fuera de F5; diseño 009 aparte, tras decidir los permisos nuevos y la limitación del `client_id` de Twitch. |
| D4 | Miniaturas: qué librería y cuándo | Contrato en F5; imágenes con una librería y vídeo con `ffmpeg` externo, ambos en F9 con su ADR. |
| D5 | Deduplicar canjes | No; confirmar en vivo si Kick entrega duplicados. |
| D6 | Comparación de títulos | Recortar espacios y no distinguir mayúsculas. |
| D7 | Añadir el id de la recompensa a `RewardRedeemed` | No en F5; se reabre si el renombrado resulta un problema real. |
