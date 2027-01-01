//! Puertos y casos de uso de SYON. Solo depende de `syon-domain`; los adaptadores
//! implementan estos traits en otros crates.

#![warn(missing_docs)]

mod audio_output;
mod auth_page;
mod avatar_directory;
mod avatar_fetcher;
mod avatar_resolver;
mod avatar_store;
mod backoff;
mod builtin;
mod builtin_activation;
mod chat_content;
mod chat_sender;
mod command_names;
mod command_rules;
mod contributors;
mod cover_store;
mod credential_store;
mod event_sink;
mod gif;
mod image_store;
mod import;
mod media;
mod music;
mod music_player;
mod music_source;
mod music_store;
mod obs;
mod overlay;
mod platform_connector;
mod report;
mod reward_admin;
mod reward_catalog;
mod rewards;
mod settings;
mod settings_store;
mod system_voice;
mod timers;
mod tts;
mod ui_settings;
mod update;
mod voice;
mod webhooks;
mod widget_layout;
mod widgets;

pub use audio_output::OutputSelection;
pub use auth_page::{AuthPage, auth_page};
pub use avatar_directory::{
    AvatarDirectory, AvatarLookupError, AvatarLookupFuture, AvatarUrl, MAX_LOOKUP_BATCH,
    is_trusted_avatar_url,
};
pub use avatar_fetcher::{AvatarFetchError, AvatarFetchFuture, AvatarFetcher, FetchedAvatar};
pub use avatar_resolver::{AvatarResolver, FAILURE_RETRY_MS, MISSING_RETRY_MS, Resolution};
pub use avatar_store::{
    AVATAR_KEEP_FOR_MS, AVATAR_REFRESH_AFTER_MS, AvatarFormat, AvatarKey, AvatarStore,
    AvatarStoreError, MAX_AVATAR_BYTES, StoredAvatar, prune_cutoff,
};
pub use backoff::{Backoff, STABLE_AFTER};
pub use builtin::{BuiltinCommand, BuiltinRule};
pub use builtin_activation::{enable_commands_of_new_widgets, enable_tts_command, widget_command};
pub use chat_content::{ChatLink, ChatSegment, emote_image_url, find_link, split_message};
pub use chat_sender::{ChatSender, ChatText, MAX_CHAT_LENGTH, SendError, SendFuture, SentMessage};
pub use command_names::resolve_command_names;
pub use command_rules::{MAX_COMMAND_COOLDOWN_SECONDS, check_command, check_commands};
pub use contributors::{Contributor, ContributorAvatar, ContributorSource, ContributorsFuture};
pub use cover_store::{CoverStore, cover_download_url, is_trusted_cover_url};
pub use credential_store::{CredentialError, CredentialStore, Credentials};
pub use event_sink::EventSink;
pub use gif::{GifConfig, GifError, GifFuture, GifRating, GifSearch, giphy_link_id};
pub use image_store::{EmoteImage, ImageError, ImageFuture, ImageStore, MAX_IMAGE_BYTES};
pub use import::{
    ImportCategory, ImportIssue, ImportIssueKind, ImportOptions, ImportOutcome, ImportPlan,
    LeftOut, LeftOutKind, Tally, apply_import, preview_import, roles_from_minimum,
};
pub use media::{MediaCommand, MediaSession};
pub use music::{
    EnqueueError, HISTORY_LIMIT, HistoryEntry, MAX_QUERY_CHARS, MusicLimits, MusicQuery,
    MusicQueue, PlayOutcome, QueryError, QueueEntry, RepeatMode, Requester, Track, VIDEO_ID_LEN,
    VideoId, classify_music_query,
};
pub use music_player::{MAX_VOLUME, MusicPlayFuture, MusicPlayer, MusicPlayerError, TrackAudio};
pub use music_source::{TrackSource, TrackSourceError, TrackSourceFuture};
pub use music_store::{
    MAX_PLAYLIST_NAME_CHARS, MAX_PLAYLIST_TRACKS, MusicState, MusicStore, MusicStoreError,
    Playlist, PlaylistNameError, PlaylistSummary, TopTrack,
};
pub use obs::{OBS_DEFAULT_PORT, ObsSettings, ObsStatus};
pub use overlay::{
    NowPlaying, OverlayChatLine, OverlayEvent, OverlayPublisher, OverlayToken, OverlayTokenError,
};
pub use platform_connector::{ConnectionStatus, PlatformConnector};
pub use report::{
    MAX_REPORT_BYTES, MAX_REPORT_CONTACT_CHARS, MAX_REPORT_DESCRIPTION_CHARS, MAX_REPORT_IMAGES,
    Report, ReportError, ReportFile, ReportFuture, ReportKind, ReportSink,
};
pub use reward_admin::{
    Added, AdminError, AdminNote, DurationChange, Edited, MappingEdit, NewMapping, add_mapping,
    edit_mapping, load_editable, remove_mapping,
};
pub use reward_catalog::{
    CatalogError, CatalogFuture, CreateFuture, NewReward, PlatformReward, RewardCatalog,
    sort_rewards,
};
pub use rewards::{
    AlertOverlay, MediaKind, OverlayError, RewardAlert, RewardBook, RewardDisplay, RewardError,
    RewardKey, RewardMapping, RewardPosition, RewardReplaceError, RewardStore, RewardStoreError,
    RewardsLoad, THUMBNAIL_MAX_SIZE, ThumbnailError, ThumbnailFuture, ThumbnailGenerator,
};
pub use settings::{
    ChatCommand, ChatSettings, ChatUserFilter, KickSettings, LogLevel, LoggingSettings,
    MinimumChatRole, MusicCommandNames, MusicSettings, OverlayAccent, OverlayAppearanceSettings,
    OverlayChatFlow, OverlayChatSettings, OverlayChattersSettings, OverlayComboSettings,
    OverlayExplosionSettings, OverlayMusicLayout, OverlayMusicSettings, OverlaySettings,
    OverlayTheme, OverlayWidgetStyle, OverlayWidgetsSettings, SCHEMA_VERSION, Settings,
    TtsAudioSettings, TtsEngineKind, TtsSettings, TtsSupertonicSettings, TtsVoiceChoice,
    TwitchSettings, YouTubeSettings,
};
pub use settings_store::{SettingsError, SettingsLoad, SettingsStore};
pub use system_voice::{SharedVoiceChoice, SystemVoice};
pub use timers::{
    ChatTimer, MAX_TIMER_INTERVAL_MINUTES, MAX_TIMER_LINES, MAX_TIMER_MESSAGES,
    MAX_TIMER_NAME_CHARS, MAX_TIMERS, MIN_TIMER_INTERVAL_MINUTES, TIMER_RETRY_AFTER, TimerClock,
    TimerError, validate_timers,
};
pub use tts::{
    AudioClip, AudioPlayer, MAX_SPEECH_CHARS, PlayError, PlayFuture, SpeechText, SynthFuture,
    TtsEngine, TtsError,
};
pub use ui_settings::UiSettings;
pub use update::{
    DownloadError, DownloadFuture, NotesFuture, Release, UpdateDownloader, UpdateError,
    UpdateFuture, UpdateSource, UpdateStatus, Version,
};
pub use voice::{VoiceEntry, VoiceGender};
pub use webhooks::{
    DeliveryResponse, MAX_WEBHOOK_NAME_CHARS, SUBSCRIBABLE_WEBHOOK_EVENTS, WebhookEndpoint,
    WebhookEndpointError, WebhookEndpointStore, WebhookEvent, WebhookEventType, WebhookFormat,
    WebhookLane, WebhookListError, WebhookPlatform, WebhookSecret, WebhookSendFuture,
    WebhookSender, WebhookStoreError, WebhookUrl, WebhookValue, validate_endpoints,
};
pub use widget_layout::{WidgetLayoutError, WidgetLayoutStore, WidgetPlacement};
pub use widgets::{
    ChatterCount, ChatterDay, ClockError, ClockPhase, ClockState, Countdown, DeathCounter,
    EmoteBurst, EmoteCombo, EmoteRef, PollState, Score, Shoutout, Stopwatch, TopChatters, Widget,
    WidgetEvent, WidgetPersistentState, WidgetStateError, WidgetStateStore,
};
