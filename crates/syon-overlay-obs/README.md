# syon-overlay-obs

Adaptador de OBS (diseño 032). Cliente mínimo de **obs-websocket 5** que mantiene la conexión con OBS en segundo plano,
informa su estado mediante `watch::Sender<ObsStatus>` de `syon-app` y, al conectar, recarga las fuentes de navegador que
apuntan al servidor local de overlays de SYON. Al soltar `ObsLink` se cancela la tarea y se cierra la conexión.

## Protocolo con obs-websocket

Se conecta a `ws://127.0.0.1:<port>` con `rpcVersion: 1` y `eventSubscriptions: 0`. Si el mensaje `Hello` (`op: 0`)
incluye `challenge` y `salt`, responde en `Identify` (`op: 1`) con el reto autenticado (doble SHA-256 en base64).

Una vez identificado (`op: 2`), ejecuta estas peticiones (`op: 6` / respuesta `op: 7`, con un plazo de 10 s por
respuesta):

1. `GetInputList` con `{ "inputKind": "browser_source" }`.
2. `GetInputSettings` por cada fuente para comprobar que no es un archivo local (`is_local_file != true`) y que su `url`
   empieza por `http://127.0.0.1:<overlay_port>/` o `http://localhost:<overlay_port>/`.
3. `PressInputPropertiesButton` con `{ "inputName": "<nombre>", "propertyName": "refreshnocache" }` en cada coincidencia.

Si OBS responde con el código `207` (todavía cargando), reintenta la petición hasta 30 veces esperando 1 s entre
intentos. Tras recargar, informa `ObsStatus::Connected { refreshed }` y mantiene la conexión abierta para detectar cuándo
se cierra OBS.

### Reintentos y estados

- **`ObsStatus::Waiting`:** estado inicial y tras cualquier cierre o fallo de conexión; reintenta cada **5 s**.
- **`ObsStatus::BadPassword`:** contraseña vacía cuando OBS la exige, o cierre con código `4009`; reintenta cada **30 s**.
- **`ObsStatus::Connected { refreshed }`:** conectado y con las fuentes de SYON recargadas.

## Qué no hace

- No escribe nunca en el registro la contraseña ni las direcciones de las fuentes (que llevan el token).
- No registra nada si OBS no está abierto: lo trata como el caso normal.
- No recarga archivos locales ni fuentes de navegador externas al servidor de overlays de SYON.
- No se suscribe a eventos de OBS ni modifica los ajustes de las fuentes.
