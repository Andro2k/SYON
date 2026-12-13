//! Adaptador del almacén de imágenes de emotes ([ADR-0042](../../../docs/adr/0042-imagenes-de-emotes-en-disco.md)).
//!
//! Implementa el puerto `ImageStore` de `syon-app`: baja la imagen del CDN de su plataforma con `reqwest`, comprueba
//! por sus primeros bytes que es una imagen que la interfaz sabe dibujar (PNG, GIF, WebP o JPEG) y la guarda en
//! `<caché>/images/<plataforma>/<id>.<extensión>`. Con el archivo ya guardado no vuelve a pedir nada.
//!
//! Solo pide direcciones de `EmoteImage`, que salen de los CDN fijos de Kick y Twitch con un identificador validado:
//! nada que escriba un espectador llega a ser una URL ni una ruta. No sigue redirecciones, limita el tamaño de lo que
//! recibe y guarda en un archivo temporal que renombra al terminar, así que la caché nunca tiene archivos a medias.

#![warn(missing_docs)]

mod avatars;
mod covers;
mod giphy;
mod sniff;
mod store;

#[cfg(test)]
mod test_support;

pub use avatars::HttpAvatarFetcher;
pub use covers::HttpCoverStore;
pub use giphy::HttpGifSearch;
pub use store::{CONNECT_TIMEOUT, HttpImageStore, REQUEST_TIMEOUT, USER_AGENT};
