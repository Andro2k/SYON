//! Adaptadores SQLite de SYON, cada uno sobre su propio archivo:
//!
//! - las asociaciones de recompensas ([`RewardStore`](syon_app::RewardStore), `rewards.sqlite3`;
//!   ADR-0023 y ADR-0024), que son datos del usuario y no ajustes;
//! - el estado duradero de los widgets ([`WidgetStateStore`](syon_app::WidgetStateStore),
//!   `widgets.sqlite3`; diseño 009): muertes, marcador y chatters por día UTC;
//! - lo de la música ([`MusicStore`](syon_app::MusicStore), `music.sqlite3`; diseño 011): la cola y el volumen
//!   entre arranques, el historial, las playlists y las búsquedas resueltas, solo con datos de pistas;
//! - los avatares de los usuarios del chat ([`AvatarStore`](syon_app::AvatarStore), `avatars.sqlite3`; ADR-0043):
//!   la imagen como BLOB por plataforma y usuario, con limpieza explícita de los viejos.
//!
//! La apertura de la conexión y el control de la versión del esquema están en un módulo propio para que
//! todos los almacenes SQLite de SYON los reutilicen.

#![warn(missing_docs)]

mod avatars;
mod db;
mod music;
mod store;
mod widget_state;

pub use avatars::{AVATARS_SCHEMA_VERSION, SqliteAvatarStore};
pub use music::{MUSIC_SCHEMA_VERSION, SqliteMusicStore};
pub use store::{SCHEMA_VERSION, SqliteRewardStore};
pub use widget_state::{SqliteWidgetStateStore, WIDGETS_SCHEMA_VERSION};
