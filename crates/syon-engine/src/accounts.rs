//! Las cuentas con las que SYON tiene sesión, para mostrarlas en la interfaz.

use crate::Engine;
use std::sync::{Arc, PoisonError};
use syon_domain::Platform;
use syon_platform_twitch as twitch;

/// Una cuenta con sesión.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    /// Su plataforma.
    pub platform: Platform,
    /// Nombre del canal.
    pub name: String,
    /// Id en la plataforma, con el que se pide su avatar; `None` si aún no se conoce.
    pub user_id: Option<String>,
}

impl Engine {
    /// Entrega a `done` las cuentas con sesión, desde el runtime del engine: la de Twitch hay que preguntarla.
    pub fn fetch_accounts(&self, done: impl FnOnce(Vec<Account>) + Send + 'static) {
        let kick = self.kick_session.as_ref().map(|session| Account {
            platform: Platform::Kick,
            name: self.settings.kick.channel.clone(),
            user_id: session.own_user_id().map(|id| id.to_string()),
        });
        let tokens = self
            .twitch_tokens
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
            .map(Arc::clone);
        self.runtime.spawn(async move {
            let mut accounts: Vec<Account> = kick.into_iter().collect();
            if let Some(tokens) = tokens {
                match twitch::own_account(&tokens).await {
                    Ok((name, id)) => accounts.push(Account {
                        platform: Platform::Twitch,
                        name,
                        user_id: Some(id),
                    }),
                    Err(error) => log::warn!("engine: no se supo de quién es Twitch: {error}"),
                }
            }
            done(accounts);
        });
    }
}
