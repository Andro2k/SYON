# Diseño 017: comando `!gif` con GIPHY en el chat

- Estado: Aceptado (el autor lo aceptó el 2026-12-12 con D1 a D6)
- Fase: Transversal
- Fecha: 2026-12-12
- Origen: petición del autor: que `!gif` muestre en el chat GIF de GIPHY.

## 1. Alcance

`!gif <búsqueda>` busca en GIPHY y muestra un GIF animado bajo el mensaje, en la interfaz y en el overlay de chat.
Quedan fuera: enlaces a otros sitios y clips.

## 2. Flujo

1. El engine reconoce el comando como los de música (`parse_command`), después de los filtros del chat y de la
   comprobación de rol, y nunca para mensajes propios.
2. Aplica las esperas (global y por usuario) antes de gastar una petición.
3. El puerto `GifSearch` (`syon-app`) devuelve identificador y dirección de una versión reducida.
4. El adaptador (`syon-assets-http`, con el `reqwest` que ya tiene) baja la imagen a la caché con las mismas
   comprobaciones que los emotes: host fijo de GIPHY, tipo por los primeros bytes y tamaño máximo.
5. Se publica «GIF listo para el mensaje X»; la interfaz y el overlay lo añaden a esa línea. Si el mensaje se borró
   o el usuario fue expulsado, se descarta.

El bus no espera a la red. Sin clave, sin resultados o con HTTP 429 no se muestra nada y queda un aviso en el log.

## 3. Restricciones de GIPHY

- Una clave nueva es beta: 100 llamadas por hora.
- Es obligatorio mostrar «Powered By GIPHY» donde se use la API.
- La búsqueda se hace desde el cliente, que es el caso de una aplicación de escritorio.

Fuente: <https://developers.giphy.com/docs/api/>, consultada el 2026-12-12.

## 4. Decisiones a aceptar

| Id | Decisión | Recomendación |
|----|----------|---------------|
| D1 | Clave de API | La crea cada usuario en developers.giphy.com; se define en `SYON_GIPHY_API_KEY` (cambio del autor del 2026-12-13) |
| D2 | Clasificación del contenido | `rating=g` por defecto, ajustable hasta `pg-13` |
| D3 | Quién puede usarlo | Desactivado hasta poner la clave; rol mínimo configurable, por defecto todos |
| D4 | Esperas | 3 s global, 10 s por usuario y como mucho 90 búsquedas por hora (cambio del autor del 2026-12-13) |
| D5 | Dónde se ve | Interfaz y overlay de chat; la interfaz primero |
| D6 | Enlaces de espectadores | Solo de GIPHY, con `!gif` o sueltos, sujetos a la clasificación (cambio del autor del 2026-12-13) |

## 5. Plan de parches

1. Clave y opciones en las variables `SYON_GIPHY_*`, como las credenciales de las plataformas (ADR-0018).
2. Puerto `GifSearch` y adaptador de GIPHY con pruebas sobre respuestas fijas.
3. Comando, esperas y evento en el engine.
4. Fila del chat de la interfaz con la atribución (la imagen necesita `.id()` para animarse).
5. Overlay de chat.
6. Ajustes en la interfaz para la clave y las opciones.

## 6. Criterios de salida

Con clave, `!gif gato` muestra un GIF animado en los dos chats; sin clave no hace ninguna petición; el log no
contiene la clave (que viaja en la URL, así que los errores de `reqwest` se registran sin ella).
