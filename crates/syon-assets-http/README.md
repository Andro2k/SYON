# syon-assets-http

Adaptador del almacén de imágenes de emotes de SYON (F9, [ADR-0042](../../docs/adr/0042-imagenes-de-emotes-en-disco.md)).
Implementa el puerto `ImageStore` de `syon-app`: dado un `EmoteImage`, devuelve la ruta de un archivo local con su imagen.
Si ya está en la caché no pide nada; si no, la baja del CDN de su plataforma, la comprueba y la guarda.

## Cómo se conecta

```mermaid
flowchart LR
    ui["syon-ui<br/>bridge.fetch_emote_images"]:::ui
    engine["syon-engine<br/>Engine::fetch_emote_image"]:::eng
    port["ImageStore<br/>syon-app"]:::app
    subgraph crate["syon-assets-http"]
        store["HttpImageStore"]:::adp
        sniff["sniff<br/>PNG, GIF, WebP, JPEG"]:::adp
    end
    cdn["CDN de Kick y Twitch"]:::ext
    disk["~/.SYON/cache/images"]:::ext
    ui --> engine
    engine --> port
    port --> store
    store --> sniff
    store -->|"GET"| cdn
    store -->|"guarda"| disk
    classDef ui fill:#e9d8fd,stroke:#6b46c1,color:#1a202c
    classDef eng fill:#fefcbf,stroke:#b7791f,color:#1a202c
    classDef app fill:#bee3f8,stroke:#2b6cb0,color:#1a202c
    classDef adp fill:#c6f6d5,stroke:#2f855a,color:#1a202c
    classDef ext fill:#fed7d7,stroke:#c53030,color:#1a202c
```

## Qué hace

- **Solo pide direcciones de `EmoteImage`**, que salen de `static-cdn.jtvnw.net` y `files.kick.com` con un identificador
  validado (letras, cifras, guion y guion bajo, hasta 64 caracteres). Nada que escriba un espectador llega a ser una URL
  ni una ruta.
- **Guarda en `<caché>/images/<plataforma>/<id>.<extensión>`**; la extensión sale de los primeros bytes (PNG, GIF, WebP o
  JPEG), no de la cabecera `Content-Type`. Lo que no es una imagen se rechaza y no se guarda.
- **Limita el tamaño** a `MAX_IMAGE_BYTES` (2 MiB), tanto si el servidor anuncia la longitud como si no.
- **Sin redirecciones**, con plazo de conexión de 3 s y total de 10 s, y `User-Agent: SYON-Assets/1`.
- **Sin archivos a medias:** escribe en un temporal y lo renombra; si dos descargas del mismo emote coinciden, sirve el archivo
  que dejó la primera.
- **No reintenta ni caduca ni limpia la caché por tamaño:** eso queda para más adelante.

## Pruebas

Un servidor HTTP local (`test_support`) sustituye al CDN, así que las pruebas no salen a internet: descarga y guardado,
caché que sobrevive a un almacén nuevo, extensión por bytes, estados de error, tope de tamaño (con y sin longitud),
archivos temporales y servidor caído.
