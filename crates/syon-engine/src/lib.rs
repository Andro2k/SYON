//! Ensamblado de SYON: aquí viven las piezas que conectan los puertos de `syon-app` con
//! el mundo real. Por ahora, el arranque, el bus de eventos, las rutas de datos, el registro de diagnóstico, el runtime asíncrono y
//! el registro de conectores de plataforma.

#![warn(missing_docs)]

mod accounts;
mod avatars;
mod builtin;
mod chat;
mod commands;
mod connectors;
mod credentials;
mod crypto;
mod engine;
mod event_bus;
mod gif;
mod images;
mod import;
mod kick_session;
mod layout;
mod log_file;
mod log_reader;
mod logging;
mod login;
mod music;
mod obs;
mod overlay;
mod overlay_chat;
mod overlay_token;
mod panic_hook;
mod paths;
mod platforms;
mod redact;
mod report_pack;
mod reports;
mod reward_catalog;
mod rewards;
mod settings_loading;
mod subscriber;
mod thumbnails;
mod timers;
mod tts;
mod updates;
mod voices;
mod webhook_events;
mod webhooks;
mod widget_layout;
mod widgets;

pub use accounts::Account;
pub use chat::{ChatHandle, SendResult};
pub use commands::check_pattern;
pub use credentials::{AppCredentials, PlatformCredentials};
pub use engine::{Engine, StartError};
pub use event_bus::EventBus;
pub use gif::ChatGif;
pub use import::{ImportError, ImportReport, import_files, preview_files, read_minikick};
pub use layout::{LayoutNote, migrate_layout};
pub use log_reader::{LogEntry, LogFilter, parse_log, read_log};
pub use logging::{LoggingConfig, LoggingError, init as init_logging};
pub use login::{LoginError, LoginOutcome};
pub use music::{
    BlockingMusic, MusicError, MusicHandle, NowPlayingInfo, PlaylistError, PlaylistPlay, Requested,
};
pub use overlay::{OverlayPage, OverlayUrls, overlay_urls};
pub use overlay_token::{OverlayTokenFileError, load_or_create as load_or_create_overlay_token};
pub use paths::{AppPaths, PathsError};
pub use platforms::{
    CatalogStart, CatalogStartError, PlatformStart, PlatformStartError, PlatformStartWarning,
    required_scopes,
};
pub use reports::{ReportDraft, Reports};
pub use rewards::{LogOverlay, RewardObserver, RewardOutcome, RewardService};
pub use subscriber::SubscriberStats;
pub use syon_tts_rodio::output_device_names as audio_output_devices;
pub use timers::TimerStatus;
pub use tts::TtsHandle;
pub use updates::Updates;
pub use voices::Voices;
pub use webhook_events::{generate_webhook_secret, new_webhook_endpoint_id, webhook_test_event};
pub use webhooks::{WebhookStats, WebhookTestReport};
