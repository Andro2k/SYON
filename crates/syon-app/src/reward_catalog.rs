//! Las recompensas de puntos del canal que cada plataforma ya tiene creadas, para elegir una al asociarla con un
//! medio en lugar de escribir su título a mano.

use std::{error::Error, fmt, future::Future, pin::Pin};
use syon_domain::Platform;

/// Una recompensa de puntos del canal tal como la lista la plataforma.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlatformReward {
    /// Identificador que le da la plataforma.
    pub id: String,
    /// Título tal como lo ve quien canjea; es el que SYON compara al recibir un canje.
    pub title: String,
    /// Coste en puntos, si la plataforma lo informa.
    pub cost: Option<u64>,
    /// Si la recompensa está activada en el canal. Una desactivada no se puede canjear.
    pub enabled: bool,
    /// Texto explicativo; vacío si no tiene.
    pub description: String,
    /// Color de fondo `#RRGGBB`; vacío si la plataforma no lo informa.
    pub color: String,
    /// Si el espectador debe escribir un texto al canjear.
    pub requires_input: bool,
    /// Si SYON puede modificarla. Twitch solo deja cambiar las que creó la propia aplicación.
    pub editable: bool,
}

/// Datos de una recompensa que se va a crear en la plataforma.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewReward {
    /// Título que verá quien canjea.
    pub title: String,
    /// Coste en puntos del canal.
    pub cost: u64,
    /// Texto explicativo; vacío si no lleva.
    pub description: String,
    /// Si el espectador debe escribir un texto al canjear.
    pub requires_input: bool,
    /// Color de fondo `#RRGGBB`; vacío para dejar el de la plataforma.
    pub color: String,
}

/// Futuro en caja de [`RewardCatalog::create`]; el error es el texto que se le enseña a la persona.
pub type CreateFuture<'a> = Pin<Box<dyn Future<Output = Result<(), String>> + Send + 'a>>;

/// Motivo por el que no se pudo listar las recompensas de una plataforma.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CatalogError {
    /// La plataforma no está activa o no tiene sesión iniciada (`syon login <plataforma>`).
    NotAvailable,
    /// La sesión guardada no tiene el permiso que hace falta; hay que volver a iniciar sesión.
    MissingPermission(String),
    /// La plataforma rechazó la consulta o falló la red. Sin tokens ni secretos.
    Failed(String),
}

impl fmt::Display for CatalogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAvailable => f.write_str(
                "la plataforma no está activa o no tiene sesión iniciada (`syon login`)",
            ),
            Self::MissingPermission(detail) => f.write_str(detail),
            Self::Failed(detail) => write!(f, "no se pudieron leer las recompensas: {detail}"),
        }
    }
}

impl Error for CatalogError {}

/// Futuro en caja que devuelve [`RewardCatalog::list`] para que el trait sea un objeto.
pub type CatalogFuture<'a> =
    Pin<Box<dyn Future<Output = Result<Vec<PlatformReward>, CatalogError>> + Send + 'a>>;

/// Puerto de consulta de las recompensas de puntos de una plataforma.
pub trait RewardCatalog: Send + Sync {
    /// Plataforma a la que consulta.
    fn platform(&self) -> Platform;

    /// Pide a la plataforma las recompensas del canal. Devuelve todas, activadas o no, ordenadas por título
    /// sin distinguir mayúsculas y, a igualdad, por identificador, para que su número en una lista sea estable.
    fn list<'a>(&'a self) -> CatalogFuture<'a>;

    /// Cambia la recompensa `id`. Por defecto, la plataforma no lo admite.
    fn update<'a>(&'a self, _id: &'a str, _reward: &'a NewReward) -> CreateFuture<'a> {
        Box::pin(async { Err("esta plataforma no permite editar recompensas".to_owned()) })
    }

    /// Crea `reward` en el canal. Por defecto, la plataforma no lo admite.
    fn create<'a>(&'a self, _reward: &'a NewReward) -> CreateFuture<'a> {
        Box::pin(async { Err("esta plataforma no permite crear recompensas".to_owned()) })
    }
}

/// Ordena como pide [`RewardCatalog::list`].
pub fn sort_rewards(rewards: &mut [PlatformReward]) {
    rewards.sort_by(|a, b| {
        a.title
            .to_lowercase()
            .cmp(&b.title.to_lowercase())
            .then_with(|| a.id.cmp(&b.id))
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reward(id: &str, title: &str) -> PlatformReward {
        PlatformReward {
            id: id.to_owned(),
            title: title.to_owned(),
            cost: Some(100),
            enabled: true,
            description: String::new(),
            color: String::new(),
            requires_input: false,
            editable: true,
        }
    }

    #[test]
    fn el_orden_ignora_mayusculas_y_desempata_por_identificador() {
        let mut rewards = vec![
            reward("3", "baile"),
            reward("1", "Zumba"),
            reward("2", "Baile"),
            reward("0", "agua"),
        ];
        sort_rewards(&mut rewards);
        let ids: Vec<&str> = rewards.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, ["0", "2", "3", "1"]);
    }

    #[test]
    fn los_errores_se_explican_en_espanol() {
        assert!(
            CatalogError::NotAvailable
                .to_string()
                .contains("syon login")
        );
        assert_eq!(
            CatalogError::MissingPermission("falta el permiso".into()).to_string(),
            "falta el permiso"
        );
        assert!(
            CatalogError::Failed("sin red".into())
                .to_string()
                .contains("sin red")
        );
    }
}
