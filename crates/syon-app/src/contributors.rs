//! Quién ha contribuido a SYON, para la pantalla «Acerca de».

use crate::{AvatarFormat, UpdateError};
use std::{future::Future, pin::Pin, sync::Arc};

/// La imagen de perfil de una persona.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContributorAvatar {
    /// Formato de `bytes`.
    pub format: AvatarFormat,
    /// La imagen ya descargada.
    pub bytes: Arc<[u8]>,
}

/// Una persona que ha contribuido al repositorio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contributor {
    /// Su usuario de GitHub.
    pub login: String,
    /// Su página de perfil.
    pub page: String,
    /// Su imagen, si se pudo bajar.
    pub avatar: Option<ContributorAvatar>,
}

/// Futuro de [`ContributorSource::contributors`].
pub type ContributorsFuture<'a> =
    Pin<Box<dyn Future<Output = Result<Vec<Contributor>, UpdateError>> + Send + 'a>>;

/// Dónde se consulta quién contribuye.
pub trait ContributorSource: Send + Sync {
    /// Las personas con más contribuciones primero, con su imagen cuando se pudo bajar.
    fn contributors(&self) -> ContributorsFuture<'_>;
}
