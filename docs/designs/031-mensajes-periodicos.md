# Diseño 031: Mensajes periódicos (temporizadores de chat)

- Estado: Aceptado
- Fecha: 2026-12-19
- Fase: F3 (chat) y F9 (interfaz)

## Contexto

MiniKick manda mensajes al chat cada cierto tiempo (el enlace de una red, el usuario de un juego). El respaldo de
muestra trae tres, cada uno con un solo mensaje y un intervalo de 15 a 25 minutos. SYON no los tiene, y el
[diseño 030](030-importar-configuracion-de-minikick.md) decidió importarlos, así que hay que crearlos primero.

El autor lo aceptó el 2026-12-19 y precisó el alcance: un temporizador solo tiene que enviar un mensaje cada cierto
tiempo, indicando en qué plataforma, sin necesitar la categoría ni el título del directo (D3 y D8). Ese mismo día
acotó D1: hasta 5 mensajes por temporizador y hasta 10 temporizadores.

Cada temporizador de MiniKick tiene nombre, mensajes, activo, `interval_online` y `interval_offline` (minutos con el
canal en directo y sin él; vacío no envía), `chat_lines` (líneas de chat mínimas desde el último envío), `keywords`,
`categories` (solo con esa categoría en directo) y las plataformas donde actúa. **SYON hoy no sabe si el canal está en
directo ni su categoría**: no consulta ese dato a Kick ni a Twitch.

## Decisiones

- **D1. Modelo.** Un temporizador tiene nombre (único), de 1 a 5 mensajes de hasta 500 caracteres, intervalo en minutos
  (de 1 a 1 440), líneas de chat mínimas (de 0 a 1 000; 0 no exige), las plataformas donde envía (Kick, Twitch o las dos;
  al menos una, por defecto las dos) y si está activo. Hasta 10 temporizadores.
- **D2. Cuándo envía.** Un temporizador activo envía cuando pasó su intervalo desde el último envío y, si exige líneas,
  llegaron al menos esas desde entonces. Las líneas son los mensajes de personas en las plataformas del temporizador, sin
  contar los de SYON. El primer envío es un intervalo completo después de arrancar SYON, nunca al arrancar. Una plataforma
  sin conexión se salta y se vuelve a probar en el siguiente ciclo: los envíos no se acumulan.
- **D3. Sin estado del directo.** Confirmada por el autor. Un solo intervalo, sin distinguir «en directo» de «fuera de
  directo», y sin filtros por categoría, título ni palabras clave: el temporizador manda mientras SYON esté abierto, y se
  supone que se abre para transmitir. Saber si el canal está en directo y qué juego tiene va en un diseño aparte.
- **D4. Rotación.** Con varios mensajes sale uno por envío, en orden, y vuelve al primero. El turno no se guarda al cerrar
  SYON.
- **D5. Envío.** Por el `ChatSender` de cada plataforma, con el texto validado como `ChatText`, y respetando la espera
  mínima que SYON ya guarda entre mensajes propios a una plataforma (`chat.platform_interval_seconds`): si dos
  temporizadores coinciden, salen uno tras otro. El texto es literal, sin variables.
- **D6. Dónde se guardan.** En `settings.toml`, como `[[chat.timers]]`, igual que los comandos. Un archivo sin la sección da
  una lista vacía y no hace falta subir `schema_version`.
- **D7. Interfaz.** Una pantalla «Temporizadores» junto a Comandos: la lista con un interruptor por temporizador y cuánto
  falta para su próximo envío y en qué plataformas envía, y un formulario para crear o editar (nombre, mensajes,
  intervalo, líneas, plataformas).
- **D8. Importación.** Del respaldo de MiniKick se traen el nombre, los mensajes, `interval_online`, `chat_lines`,
  `apply_kick`, `apply_twitch` e `is_active` (YouTube se ignora). Los que traen `categories` o `keywords` (en la muestra,
  «Valorant») se importan igual, sin ese filtro, y el informe lo avisa: mandarán su mensaje con cualquier juego.
- **D9. Fuera de alcance.** El estado del directo y la categoría, variables en el texto y un mensaje al abrir SYON.

## Plan de parches

1. `feat(app)`: `ChatTimer` y sus reglas (validación, cuándo toca enviar y rotación), sin dependencias.
2. `feat(storage-toml)`: leer y escribir `[[chat.timers]]`.
3. `feat(engine)`: servicio que despierta cada pocos segundos, cuenta las líneas del bus de eventos y envía; pruebas con
   un reloj falso.
4. `feat(ui)`: pantalla «Temporizadores».
5. La categoría de temporizadores del importador del diseño 030.

## Riesgos

- Sin saber si el canal está en directo, un temporizador sigue mandando con SYON abierto y el directo apagado. La
  pantalla lo avisa y los activa el usuario.
- Un temporizador importado con filtro de categoría («Valorant») manda su mensaje con cualquier juego. El autor lo aceptó
  y el informe de la importación lo señala.
- Un intervalo corto puede parecer spam y las plataformas pueden limitar o silenciar la cuenta: el mínimo es 1 minuto y
  rige la espera entre mensajes propios.
- Los intervalos y el turno de los mensajes viven en memoria: al reiniciar SYON, la cuenta empieza de nuevo.
