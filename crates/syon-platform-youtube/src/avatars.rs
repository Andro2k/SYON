//! Fotos de perfil de YouTube. No hay a quién preguntar por ellas sin cuenta, así que se recuerdan las que trae
//! cada mensaje del chat.

use std::{
    collections::HashMap,
    sync::{Mutex, MutexGuard, PoisonError},
};
use syon_app::{AvatarDirectory, AvatarLookupFuture, AvatarUrl, is_trusted_avatar_url};
use syon_domain::Platform;

/// Autores recordados; al llenarse se empieza de nuevo y cada uno vuelve con su siguiente mensaje.
const MAX_REMEMBERED: usize = 2_000;

/// Direcciones de foto vistas en el chat, por identificador de canal.
#[derive(Debug, Default)]
pub struct YouTubeAvatars {
    seen: Mutex<HashMap<String, String>>,
}

impl YouTubeAvatars {
    /// Anota la foto de `channel_id`. Lo que no sea una dirección de confianza se ignora.
    pub(crate) fn remember(&self, channel_id: &str, url: &str) {
        if channel_id.is_empty() || !is_trusted_avatar_url(Platform::YouTube, url) {
            return;
        }
        let mut seen = self.seen();
        if seen.len() >= MAX_REMEMBERED && !seen.contains_key(channel_id) {
            seen.clear();
        }
        seen.insert(channel_id.to_owned(), url.to_owned());
    }

    fn seen(&self) -> MutexGuard<'_, HashMap<String, String>> {
        self.seen.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn found(&self, user_ids: &[String]) -> Vec<AvatarUrl> {
        let seen = self.seen();
        user_ids
            .iter()
            .filter_map(|id| {
                seen.get(id).map(|url| AvatarUrl {
                    user_id: id.clone(),
                    url: url.clone(),
                })
            })
            .collect()
    }
}

impl AvatarDirectory for YouTubeAvatars {
    fn platform(&self) -> Platform {
        Platform::YouTube
    }

    fn lookup<'a>(&'a self, user_ids: &'a [String]) -> AvatarLookupFuture<'a> {
        Box::pin(async move { Ok(self.found(user_ids)) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn entrega_solo_las_fotos_de_confianza_que_vio_en_el_chat() {
        let avatars = YouTubeAvatars::default();
        avatars.remember("UCa", "https://yt4.ggpht.com/a");
        avatars.remember("UCb", "https://evil.com/b");

        let ids = ["UCa".to_owned(), "UCb".to_owned(), "UCc".to_owned()];
        let found = avatars.lookup(&ids).await.unwrap();

        assert_eq!(found.len(), 1);
        assert_eq!(found[0].user_id, "UCa");
        assert_eq!(found[0].url, "https://yt4.ggpht.com/a");
    }
}
