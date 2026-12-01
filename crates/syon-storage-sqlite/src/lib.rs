//! Adaptador de [`RewardStore`](syon_app::RewardStore) sobre un archivo `rewards.sqlite3` (ADR-0023 y
//! ADR-0024). Las asociaciones de recompensas son datos del usuario y viven en SQLite, separadas de los
//! ajustes. La apertura de la conexión y el control de la versión del esquema están en un módulo propio
//! para que otros almacenes SQLite de SYON los reutilicen.

#![warn(missing_docs)]

mod db;
mod store;

pub use store::{SCHEMA_VERSION, SqliteRewardStore};
