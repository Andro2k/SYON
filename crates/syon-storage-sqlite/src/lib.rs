//! Adaptadores SQLite de SYON. Música, recompensas y widgets comparten `syon.sqlite3` (ADR-0048), con un
//! prefijo de tabla por dominio; los avatares van aparte porque son caché:
//!
//! - las asociaciones de recompensas ([`RewardStore`](syon_app::RewardStore), tabla `reward_mappings`;
//!   ADR-0023 y ADR-0024), que son datos del usuario y no ajustes;
//! - el estado duradero de los widgets ([`WidgetStateStore`](syon_app::WidgetStateStore), tablas `widget_*`;
//!   diseño 009): muertes, marcador y chatters por día UTC;
//! - lo de la música ([`MusicStore`](syon_app::MusicStore), tablas `music_*`; diseño 011): la cola y el volumen
//!   entre arranques, el historial, las playlists y las búsquedas resueltas, solo con datos de pistas;
//! - los avatares de los usuarios del chat ([`AvatarStore`](syon_app::AvatarStore), `avatars.sqlite3`; ADR-0043):
//!   la imagen como BLOB por plataforma y usuario, con limpieza explícita de los viejos.
//!
//! La apertura de la conexión y el control de la versión del esquema están en un módulo propio para que
//! todos los almacenes SQLite de SYON los reutilicen.

#![warn(missing_docs)]

mod avatars;
mod db;
mod legacy;
mod music;
mod schema;
mod store;
mod widget_state;

pub use avatars::{AVATARS_SCHEMA_VERSION, SqliteAvatarStore};
pub use legacy::{LegacyDatabase, LegacyError, migrate_legacy};
pub use music::SqliteMusicStore;
pub use schema::DATABASE_SCHEMA_VERSION;
pub use store::SqliteRewardStore;
pub use widget_state::SqliteWidgetStateStore;
