//! Pantalla de ajustes con el componente Settings de GPUI Kit, en cuatro páginas: General (segundo plano, salir y
//! acceso a los archivos de la aplicación), Apariencia (tema e idioma), Conexiones (una tarjeta por plataforma y los webhooks) y Acerca de
//! (versión, enlaces y créditos). Lo que se elige se guarda en `[ui]` de `settings.toml` (ADR-0044); el tema, el idioma y
//! el segundo plano se aplican cuando el engine avisa de que los ajustes se recargaron, así que el interruptor y el
//! selector reflejan siempre lo guardado.

use crate::scroll::bounded;
use crate::views::obs::ObsPanel;
use crate::views::overlay_server::OverlayServerPanel;
use crate::{
    appearance,
    assets::{SYON_MARK, brand},
    bridge::EngineBridge,
    i18n::t,
    models::{LoginState, Remote, StartState, UiState, UpdateState},
    views::{
        chat::image_format,
        connect_dialog::ConnectDialog,
        connections::{Tone, login_label, platform_name, start_lines, status_label},
        import::ImportPanel,
        webhooks::WebhooksPanel,
    },
};
use gpui_kit::ScrollHandle;
use gpui_kit::assets::IconName as CatalogIcon;
use gpui_kit::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _, Theme, ThemeConfig,
    ThemeRegistry, WindowExt as _,
    avatar::Avatar,
    button::{Button, ButtonVariants as _},
    group_box::GroupBoxVariant,
    h_flex,
    input::{Input, InputState},
    separator::Separator,
    setting::{SettingField, SettingGroup, SettingItem, SettingPage, Settings},
    tag::Tag,
    text::TextView,
    v_flex,
};
use gpui_kit::{
    App, AppContext, Context, Div, Entity, Hsla, Image, IntoElement, ParentElement, Render,
    SharedString, Styled, Subscription, Window, div, prelude::*, px, rgb,
};
use std::{
    path::{Path, PathBuf},
    rc::Rc,
    sync::Arc,
};
use syon_app::LoggingSettings;
use syon_app::{ConnectionStatus, Contributor, UiSettings, UpdateStatus};
use syon_domain::Platform;
use syon_engine::{AppPaths, PlatformCredentials};

/// Repositorio del proyecto, para «Acerca de».
const REPOSITORY_URL: &str = "https://github.com/Andro2k/syon";
/// Documentación del proyecto: los diseños, las decisiones y el estado.
const DOCS_URL: &str = "https://github.com/Andro2k/syon/tree/master/docs";
/// Licencia del proyecto.
const LICENSE_URL: &str = "https://github.com/Andro2k/syon/blob/master/LICENSE";
/// Sitio de GPUI Kit, los componentes con los que se dibuja la interfaz.
const GPUI_KIT_URL: &str = "https://gpui-kit.com";
/// De donde salen los temas que trae la aplicación.
const THEMES_URL: &str = "https://github.com/longbridge/gpui-kit/tree/main/themes";

/// Lo que la pantalla de ajustes muestra y abre de la propia aplicación.
pub(crate) struct AppInfo {
    /// Carpetas y archivos de la aplicación.
    pub(crate) paths: AppPaths,
    /// Versión de SYON.
    pub(crate) version: &'static str,
}

/// Ancho de los botones de acción de las filas de Ajustes («Abrir», «Abrir carpeta»…), para que sean todos iguales.
pub(crate) const ACTION_BUTTON_WIDTH: f32 = 132.0;

/// Ancho máximo de la columna de Ajustes, para que cada control quede cerca de su texto en ventanas anchas.
const COLUMN_MAX_WIDTH: f32 = 760.0;

/// Tamaño de la maqueta de cada tema en la galería.
const MOCKUP_WIDTH: f32 = 152.0;
const MOCKUP_HEIGHT: f32 = 96.0;

/// Las plataformas que se muestran en la página de conexiones, en este orden.
const PLATFORMS: [Platform; 2] = [Platform::Kick, Platform::Twitch];

/// Lo que una tarjeta de plataforma necesita para dibujarse.
struct PlatformCard {
    platform: Platform,
    status: ConnectionStatus,
    /// Lo que le pasa a la conexión, y si es un problema.
    lines: Vec<(String, bool)>,
}

/// Lo que los botones de las tarjetas necesitan para conectar y desconectar.
#[derive(Clone)]
struct ConnectionActions {
    state: Entity<UiState>,
    bridge: Rc<EngineBridge>,
    credentials: PlatformCredentials,
}

/// La tarjeta de una plataforma: el símbolo con su color de marca, el nombre, el estado y el botón.
fn platform_card(card: &PlatformCard, actions: &ConnectionActions, cx: &App) -> Div {
    let platform = card.platform;
    let button = if card.status == ConnectionStatus::Disconnected {
        let ConnectionActions {
            state,
            bridge,
            credentials,
        } = actions.clone();
        Button::new(("settings-connect", platform as usize))
            .small()
            .primary()
            .label(t!("settings-connections-connect"))
            .on_click(move |_, window, cx| {
                ConnectDialog::open(
                    platform,
                    state.clone(),
                    Rc::clone(&bridge),
                    credentials.clone(),
                    window,
                    cx,
                );
            })
    } else {
        let bridge = Rc::clone(&actions.bridge);
        let credentials = actions.credentials.clone();
        Button::new(("settings-disconnect", platform as usize))
            .small()
            .label(t!("settings-connections-disconnect"))
            .on_click(move |_, _, _| {
                if let Err(error) = bridge.disconnect_platform(platform, credentials.clone()) {
                    log::warn!("conexiones: no se pudo desconectar: {error}");
                }
            })
    };
    card_frame(card, button, cx)
}

/// La tarjeta de YouTube: en lugar de iniciar sesión se pega el enlace del directo o el `@usuario`.
fn youtube_card(
    card: &PlatformCard,
    input: &Entity<InputState>,
    actions: &ConnectionActions,
    cx: &App,
) -> Div {
    let bridge = Rc::clone(&actions.bridge);
    let credentials = actions.credentials.clone();
    let connected = card.status != ConnectionStatus::Disconnected;
    let button = if connected {
        Button::new("settings-youtube-disconnect")
            .small()
            .label(t!("settings-connections-disconnect"))
            .on_click(move |_, _, _| {
                if let Err(error) =
                    bridge.disconnect_platform(Platform::YouTube, credentials.clone())
                {
                    log::warn!("conexiones: no se pudo desconectar: {error}");
                }
            })
    } else {
        let input = input.clone();
        Button::new("settings-youtube-connect")
            .small()
            .primary()
            .label(t!("settings-connections-connect"))
            .on_click(move |_, _, cx| {
                let video = input.read(cx).value().trim().to_owned();
                if let Err(error) =
                    bridge.connect_platform(Platform::YouTube, credentials.clone(), Some(video))
                {
                    log::warn!("conexiones: no se pudo conectar: {error}");
                }
            })
    };
    card_frame(card, button, cx).child(Input::new(input).disabled(connected))
}

/// El marco común de las tarjetas.
fn card_frame(card: &PlatformCard, button: Button, cx: &App) -> Div {
    let theme = cx.theme();
    let (border, muted, danger, secondary) = (
        theme.border,
        theme.muted_foreground,
        theme.danger,
        theme.secondary,
    );
    let (name, icon, color) = brand(card.platform);
    let brand_color: Hsla = rgb(color).into();
    let (label, tone) = status_label(card.status);
    let tag = match tone {
        Tone::Good => Tag::success(),
        Tone::Pending => Tag::warning(),
        Tone::Idle => Tag::secondary(),
    }
    .child(label);
    let mut panel = v_flex()
        .flex_1()
        .min_w(px(280.0))
        .gap_3()
        .p_4()
        .border_1()
        .border_color(border)
        .rounded_lg()
        .child(
            h_flex()
                .gap_3()
                .items_center()
                .child(
                    div()
                        .size(px(44.0))
                        .flex_none()
                        .rounded_lg()
                        .bg(brand_color.opacity(0.15))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(Icon::default().path(icon).size_6().text_color(brand_color)),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .min_w(px(0.0))
                        .gap_1()
                        .child(div().font_semibold().child(name))
                        .child(h_flex().child(tag)),
                )
                .child(button),
        );
    for (line, problem) in &card.lines {
        panel = panel.child(
            div()
                .p_2()
                .rounded_md()
                .bg(secondary)
                .text_sm()
                .text_color(if *problem { danger } else { muted })
                .child(SharedString::from(line.clone())),
        );
    }
    panel
}

/// Un grupo de Ajustes: una tarjeta centrada en la columna.
fn group() -> SettingGroup {
    SettingGroup::new()
        .w_full()
        .max_w(px(COLUMN_MAX_WIDTH))
        .mx_auto()
}

/// Las filas con una línea entre cada par. Las líneas no tienen palabras clave, así que al buscar desaparecen.
pub(crate) fn divided(items: impl IntoIterator<Item = SettingItem>) -> Vec<SettingItem> {
    let mut rows = Vec::new();
    for item in items {
        if !rows.is_empty() {
            rows.push(SettingItem::render(|_, _, _| Separator::horizontal()));
        }
        rows.push(item);
    }
    rows
}

/// Vista de la pantalla de ajustes.
pub(crate) struct SettingsView {
    state: Entity<UiState>,
    bridge: Rc<EngineBridge>,
    credentials: PlatformCredentials,
    info: AppInfo,
    /// Plataformas cuya sesión guardada no tiene todos los permisos que SYON pide ahora.
    outdated: Vec<Platform>,
    /// Los webhooks salientes: cuelgan de la página de conexiones, no tienen pantalla propia.
    webhooks: Entity<WebhooksPanel>,
    /// La importación de un respaldo de MiniKick: Ajustes tiene el botón y el diálogo es de esta vista.
    import: Entity<ImportPanel>,
    overlay_server: Entity<OverlayServerPanel>,
    obs: Entity<ObsPanel>,
    /// El estado de OBS se dibuja en esta pantalla.
    _obs_changes: Subscription,
    /// El enlace del directo o el `@usuario` de YouTube.
    youtube: Entity<InputState>,
    /// Redibuja la pantalla cuando cambian los modelos (el estado de las conexiones y los ajustes recargados).
    _changes: Subscription,
    /// El aviso del servidor de overlays se dibuja aquí, así que sus cambios también redibujan la pantalla.
    _overlay_changes: Subscription,
}

impl SettingsView {
    pub(crate) fn new(
        state: Entity<UiState>,
        bridge: Rc<EngineBridge>,
        credentials: PlatformCredentials,
        info: AppInfo,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        // El archivo de credenciales solo se relee cuando cambia algún inicio de sesión.
        let mut logins = Vec::new();
        let changes = cx.observe(&state, move |this: &mut Self, state, cx| {
            let current: Vec<_> = state
                .read(cx)
                .connections
                .entries()
                .iter()
                .map(|entry| entry.login.clone())
                .collect();
            if current != logins {
                logins = current;
                this.check_permissions();
            }
            cx.notify();
        });
        let webhooks = {
            let (state, bridge) = (state.clone(), Rc::clone(&bridge));
            cx.new(|cx| WebhooksPanel::new(state, bridge, cx))
        };
        let import = {
            let (state, bridge) = (state.clone(), Rc::clone(&bridge));
            cx.new(|_| ImportPanel::new(state, bridge))
        };
        let obs = {
            let (state, bridge) = (state.clone(), Rc::clone(&bridge));
            cx.new(|cx| ObsPanel::new(state, bridge, window, cx))
        };
        let obs_changes = cx.observe(&obs, |_, _, cx| cx.notify());
        let overlay_server = {
            let (state, bridge) = (state.clone(), Rc::clone(&bridge));
            cx.new(|cx| OverlayServerPanel::new(state, bridge, window, cx))
        };
        let saved = state.read(cx).settings.settings.youtube.video.clone();
        let youtube = cx
            .new(|cx| InputState::new(window, cx).placeholder(t!("settings-youtube-placeholder")));
        youtube.update(cx, |input, cx| input.set_value(saved, window, cx));
        let overlay_changes = cx.observe(&overlay_server, |_, _, cx| cx.notify());
        let mut view = Self {
            youtube,
            overlay_server,
            obs,
            _obs_changes: obs_changes,
            _overlay_changes: overlay_changes,
            state,
            bridge,
            credentials,
            info,
            outdated: Vec::new(),
            webhooks,
            import,
            _changes: changes,
        };
        view.check_permissions();
        view
    }

    fn check_permissions(&mut self) {
        for platform in PLATFORMS {
            if let Some(missing) = self.bridge.missing_permissions(platform) {
                self.outdated.retain(|other| *other != platform);
                if missing {
                    self.outdated.push(platform);
                }
            }
        }
    }

    /// El estado de YouTube y lo que le pasa. No tiene permisos ni inicio de sesión.
    fn youtube_card(&self, cx: &App) -> PlatformCard {
        let entry = self.state.read(cx).connections.get(Platform::YouTube);
        let mut lines = vec![(t!("settings-youtube-help"), false)];
        if let Some(entry) = entry {
            let failed = matches!(entry.start, StartState::Failed(_));
            lines.extend(
                start_lines(&entry.start)
                    .into_iter()
                    .map(|line| (line, failed)),
            );
        }
        PlatformCard {
            platform: Platform::YouTube,
            status: entry.map_or(ConnectionStatus::Disconnected, |entry| entry.status),
            lines,
        }
    }

    /// Una tarjeta por plataforma (su marca, su estado, lo que le pasa y su botón de conectar o desconectar, ADR-0045) y,
    /// debajo, los webhooks salientes.
    fn connections_page(&self, cx: &App) -> SettingPage {
        let cards: Vec<PlatformCard> = PLATFORMS
            .into_iter()
            .map(|platform| {
                let name = platform_name(platform);
                let entry = self.state.read(cx).connections.get(platform).cloned();
                let status = entry
                    .as_ref()
                    .map_or(ConnectionStatus::Disconnected, |entry| entry.status);
                // Cada línea dice si es un problema (se pinta en rojo) o solo un dato.
                let mut lines = Vec::new();
                if let Some(entry) = &entry {
                    if matches!(entry.login, LoginState::Failed(_)) {
                        lines.push((login_label(&entry.login), true));
                    }
                    let failed = matches!(entry.start, StartState::Failed(_));
                    lines.extend(
                        start_lines(&entry.start)
                            .into_iter()
                            .map(|line| (line, failed)),
                    );
                }
                if self.outdated.contains(&platform) {
                    lines.push((t!("connections-missing-permissions", platform = name), true));
                }
                PlatformCard {
                    platform,
                    status,
                    lines,
                }
            })
            .collect();
        let actions = ConnectionActions {
            state: self.state.clone(),
            bridge: Rc::clone(&self.bridge),
            credentials: self.credentials.clone(),
        };
        let youtube = self.youtube_card(cx);
        let input = self.youtube.clone();
        let items = [SettingItem::render(move |_, _, cx| {
            let mut grid = h_flex().w_full().gap_3().flex_wrap().items_start();
            for card in &cards {
                grid = grid.child(platform_card(card, &actions, cx));
            }
            grid.child(youtube_card(&youtube, &input, &actions, cx))
        })];
        SettingPage::new(t!("settings-page-connections"))
            .icon(IconName::Network)
            .group(
                group()
                    .variant(GroupBoxVariant::Normal)
                    .title(t!("settings-connections-group"))
                    .description(t!("settings-connections-description"))
                    .items(items),
            )
            .group(ObsPanel::rows(
                &self.obs,
                group()
                    .variant(GroupBoxVariant::Normal)
                    .title(t!("obs-group"))
                    .description(t!("obs-description")),
                cx,
            ))
            .group(
                group()
                    .variant(GroupBoxVariant::Normal)
                    .title(t!("settings-webhooks-group"))
                    .description(t!("settings-webhooks-description"))
                    .item(SettingItem::render({
                        let panel = self.webhooks.clone();
                        move |_, _, _| panel.clone()
                    })),
            )
    }

    /// El tema (los de la carpeta `themes` y el del sistema) y el idioma.
    fn appearance_page(&self) -> SettingPage {
        let gallery = SettingItem::render({
            let (state, bridge) = (self.state.clone(), Rc::clone(&self.bridge));
            let folder = self.info.paths.config_dir().join("themes");
            move |_, _, cx| theme_gallery(&state, &bridge, &folder, cx)
        });
        let language = SettingItem::new(
            t!("settings-language-title"),
            SettingField::dropdown(
                appearance::language_choices(),
                {
                    let state = self.state.clone();
                    move |cx: &App| SharedString::from(ui_of(&state, cx).language)
                },
                {
                    let (state, bridge) = (self.state.clone(), Rc::clone(&self.bridge));
                    move |value: SharedString, cx: &mut App| {
                        save(&state, &bridge, cx, |ui| ui.language = value.to_string());
                    }
                },
            ),
        )
        .description(t!("settings-language-description"));
        SettingPage::new(t!("settings-page-appearance"))
            .icon(IconName::Palette)
            .group(
                group()
                    .title(t!("settings-theme-group"))
                    .description(t!("settings-theme-description"))
                    .item(gallery),
            )
            .group(group().title(t!("settings-language-group")).item(language))
    }

    /// El segundo plano y el botón para salir de verdad.
    fn general_page(&self, cx: &App) -> SettingPage {
        let paths = &self.info.paths;
        let background = SettingItem::new(
            t!("settings-background-title"),
            SettingField::switch(
                {
                    let state = self.state.clone();
                    move |cx: &App| ui_of(&state, cx).keep_in_background
                },
                {
                    let (state, bridge) = (self.state.clone(), Rc::clone(&self.bridge));
                    move |value: bool, cx: &mut App| {
                        save(&state, &bridge, cx, |ui| ui.keep_in_background = value);
                    }
                },
            ),
        )
        .description(t!("settings-background-description"));
        let quit = SettingItem::new(
            t!("settings-quit-title"),
            SettingField::render(|_, _, _| {
                Button::new("settings-quit")
                    .small()
                    .w(px(ACTION_BUTTON_WIDTH))
                    .danger()
                    .label(t!("settings-quit-button"))
                    .on_click(|_, window, cx| crate::app::ask_to_quit(window, cx))
            }),
        )
        .description(t!("settings-quit-description"));
        let welcome = SettingItem::new(
            t!("settings-welcome-title"),
            SettingField::render({
                let (state, bridge) = (self.state.clone(), Rc::clone(&self.bridge));
                move |_, _, _| {
                    let (state, bridge) = (state.clone(), Rc::clone(&bridge));
                    Button::new("settings-welcome")
                        .small()
                        .w(px(ACTION_BUTTON_WIDTH))
                        .label(t!("settings-welcome-button"))
                        .on_click(move |_, _, cx| {
                            // El armazón ve el cambio y vuelve a mostrar el menú.
                            save(&state, &bridge, cx, |ui| ui.onboarding_done = false);
                        })
                }
            }),
        )
        .description(t!("settings-welcome-description"));
        let keep_days = self.logging_item(
            t!("settings-log-days-title"),
            [1, 3, 7, 14, 30]
                .map(|days| (days, t!("settings-log-days-option", days = days)))
                .to_vec(),
            |logging| logging.keep_days,
            |logging, value| logging.keep_days = value,
        );
        let max_size = self.logging_item(
            t!("settings-log-size-title"),
            [16, 32, 64, 128]
                .map(|size| (size, format!("{size} MB")))
                .to_vec(),
            |logging| logging.max_size_mb,
            |logging, value| logging.max_size_mb = value,
        );
        SettingPage::new(t!("settings-page-general"))
            .icon(IconName::Settings)
            .group(
                group()
                    .title(t!("settings-window-group"))
                    .items(divided([background, quit])),
            )
            .group(group().title(t!("settings-welcome-group")).item(welcome))
            .group(
                group()
                    .title(t!("settings-log-group"))
                    .description(t!("settings-log-description"))
                    .items(divided([keep_days, max_size])),
            )
            .group(
                group()
                    .title(t!("settings-files-group"))
                    .description(t!("settings-files-description"))
                    .items(divided([
                        self.file_item(
                            "settings-open-config",
                            t!("settings-files-config-title"),
                            paths.config_dir().to_path_buf(),
                            t!("settings-open-folder"),
                        ),
                        self.file_item(
                            "settings-open-settings-file",
                            t!("settings-files-settings-title"),
                            paths.settings_file(),
                            t!("settings-show-file"),
                        ),
                        self.file_item(
                            "settings-open-log",
                            t!("settings-files-log-title"),
                            paths.log_file(),
                            t!("settings-show-file"),
                        ),
                    ])),
            )
            .group(OverlayServerPanel::rows(
                &self.overlay_server,
                group()
                    .title(t!("overlay-server-group"))
                    .description(t!("overlay-server-description")),
                cx,
            ))
            .group(
                group()
                    .title(t!("import-group"))
                    .description(t!("import-group-description"))
                    .item(
                        SettingItem::new(t!("import-item-title"), {
                            let panel = self.import.clone();
                            SettingField::render(move |_, _, _| {
                                let panel = panel.clone();
                                Button::new("import-choose")
                                    .small()
                                    .w(px(ACTION_BUTTON_WIDTH))
                                    .label(t!("import-choose"))
                                    .on_click(move |_, window, cx| {
                                        panel.update(cx, |panel, cx| panel.pick(window, cx));
                                    })
                            })
                        })
                        .description(t!("import-item-description")),
                    ),
            )
    }

    /// Un desplegable sobre un número de `[logging]`.
    fn logging_item(
        &self,
        title: String,
        options: Vec<(u32, String)>,
        read: fn(&LoggingSettings) -> u32,
        write: fn(&mut LoggingSettings, u32),
    ) -> SettingItem {
        let choices = options
            .into_iter()
            .map(|(value, label)| (value.to_string().into(), label.into()))
            .collect();
        let (current, state, bridge) = (
            self.state.clone(),
            self.state.clone(),
            Rc::clone(&self.bridge),
        );
        SettingItem::new(
            title,
            SettingField::dropdown(
                choices,
                move |cx: &App| {
                    SharedString::from(
                        read(&current.read(cx).settings.settings.logging).to_string(),
                    )
                },
                move |value: SharedString, cx: &mut App| {
                    let Ok(value) = value.parse() else { return };
                    let mut logging = state.read(cx).settings.settings.logging;
                    write(&mut logging, value);
                    if let Err(error) = bridge.save_logging(logging) {
                        log::warn!("ajustes: no se pudo guardar el registro: {error}");
                    }
                },
            ),
        )
    }

    /// Una fila con la ruta de un archivo o carpeta de la aplicación y un botón que la muestra en el explorador.
    fn file_item(
        &self,
        id: &'static str,
        title: String,
        path: PathBuf,
        label: String,
    ) -> SettingItem {
        let description = path.display().to_string();
        action_item(id, title, description, label, reveal(path))
    }

    /// La fila que busca una versión nueva y, si la hay, abre su página de descarga. No instala nada.
    fn update_item(&self, cx: &App) -> SettingItem {
        let update = self.state.read(cx).update.clone();
        let description = match &update {
            UpdateState::Idle => t!("settings-update-idle"),
            UpdateState::Checking => t!("settings-update-checking"),
            UpdateState::Done(UpdateStatus::UpToDate) => t!("settings-update-current"),
            UpdateState::Done(UpdateStatus::NoReleases) => t!("settings-update-none"),
            UpdateState::Done(UpdateStatus::Available(release)) => t!(
                "settings-update-available",
                version = release.version.to_string()
            ),
            UpdateState::Failed(error) => t!("settings-update-failed", error = error.clone()),
            UpdateState::Downloading => t!("settings-update-downloading"),
            UpdateState::Installing => t!("settings-update-installing"),
        };
        let title = t!("settings-update-title");
        // Solo en Windows hay instalador; en el resto se abre la página de la versión.
        if let UpdateState::Done(UpdateStatus::Available(release)) = &update
            && cfg!(windows)
        {
            let (bridge, version) = (Rc::clone(&self.bridge), release.version);
            return action_item(
                "settings-update-install",
                title,
                description,
                t!("settings-update-install"),
                move |_| {
                    if let Err(error) = bridge.install_update(version) {
                        log::warn!("actualizaciones: no se pudo instalar: {error}");
                    }
                },
            );
        }
        if let UpdateState::Done(UpdateStatus::Available(release)) = update {
            let page = release.page;
            return action_item(
                "settings-update-download",
                title,
                description,
                t!("settings-update-download"),
                move |cx| cx.open_url(&page),
            );
        }
        let bridge = Rc::clone(&self.bridge);
        let version = self.info.version;
        action_item(
            "settings-update-check",
            title,
            description,
            t!("settings-update-check"),
            move |_| {
                if let Err(error) = bridge.check_update(version) {
                    log::warn!("actualizaciones: no se pudo buscar: {error}");
                }
            },
        )
    }

    /// La versión, los enlaces del proyecto y los créditos.
    fn about_page(&self, cx: &App) -> SettingPage {
        let header = SettingItem::render(|_, _, cx| {
            let (border, muted) = {
                let theme = cx.theme();
                (theme.border, theme.muted_foreground)
            };
            v_flex()
                .w_full()
                .items_center()
                .gap_2()
                .py_4()
                .child(
                    div()
                        .w(px(64.0))
                        .h(px(64.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_2xl()
                        .border_1()
                        .border_color(border)
                        .child(Icon::default().path(SYON_MARK).size_8()),
                )
                .child(div().text_lg().font_semibold().child("SYON"))
                .child(
                    div()
                        .text_sm()
                        .text_center()
                        .text_color(muted)
                        .child(t!("settings-about-description")),
                )
        });
        let version = self.info.version;
        let version_item = SettingItem::new(
            t!("settings-about-version-title"),
            SettingField::render(move |_, _, cx| {
                let muted = cx.theme().muted_foreground;
                div().text_sm().text_color(muted).child(version)
            }),
        );
        let check_updates = SettingItem::new(
            t!("settings-check-updates-title"),
            SettingField::switch(
                {
                    let state = self.state.clone();
                    move |cx: &App| ui_of(&state, cx).check_updates
                },
                {
                    let (state, bridge) = (self.state.clone(), Rc::clone(&self.bridge));
                    move |value: bool, cx: &mut App| {
                        save(&state, &bridge, cx, |ui| ui.check_updates = value);
                    }
                },
            ),
        )
        .description(t!("settings-check-updates-description"));
        let auto_install_updates = SettingItem::new(
            t!("settings-auto-install-title"),
            SettingField::switch(
                {
                    let state = self.state.clone();
                    move |cx: &App| ui_of(&state, cx).auto_install_updates
                },
                {
                    let (state, bridge) = (self.state.clone(), Rc::clone(&self.bridge));
                    move |value: bool, cx: &mut App| {
                        save(&state, &bridge, cx, |ui| ui.auto_install_updates = value);
                    }
                },
            ),
        )
        .description(t!("settings-auto-install-description"));
        let (about, update) = {
            let state = self.state.read(cx);
            (state.about.clone(), state.update.clone())
        };
        // Las notas de la versión nueva, si GitHub las trae, van antes que las de la instalada.
        let mut notes = Vec::new();
        if let UpdateState::Done(UpdateStatus::Available(release)) = &update
            && !release.notes.is_empty()
        {
            notes.push(notes_item(
                "about-notes-new",
                t!(
                    "settings-about-notes-new",
                    version = release.version.to_string()
                ),
                NotesBody::Text(release.notes.clone()),
            ));
        }
        notes.push(notes_item(
            "about-notes-current",
            t!("settings-about-notes-current", version = version.to_owned()),
            notes_body(&about.notes),
        ));
        SettingPage::new(t!("settings-page-about"))
            .icon(IconName::Info)
            .group(group().variant(GroupBoxVariant::Normal).item(header))
            .group(
                group()
                    .title(t!("settings-about-updates-group"))
                    .items(divided([
                        version_item,
                        self.update_item(cx),
                        check_updates,
                        auto_install_updates,
                    ])),
            )
            .group(
                group()
                    .title(t!("settings-about-notes-group"))
                    .items(divided(notes)),
            )
            .group(
                group()
                    .title(t!("settings-about-links-group"))
                    .items(divided([
                        link_item(
                            "settings-about-repository",
                            t!("settings-about-repository-title"),
                            t!("settings-about-repository-description"),
                            REPOSITORY_URL,
                        ),
                        link_item(
                            "settings-about-docs",
                            t!("settings-about-docs-title"),
                            t!("settings-about-docs-description"),
                            DOCS_URL,
                        ),
                        link_item(
                            "settings-about-license",
                            t!("settings-about-license-title"),
                            t!("settings-about-license-description"),
                            LICENSE_URL,
                        ),
                    ])),
            )
            .group(
                group()
                    .title(t!("settings-about-contributors-group"))
                    .item(contributors_item(&about.contributors)),
            )
            .group(
                group()
                    .title(t!("settings-about-credits-group"))
                    .items(divided([
                        link_item(
                            "settings-about-ui",
                            t!("settings-about-ui-title"),
                            t!("settings-about-ui-description"),
                            GPUI_KIT_URL,
                        ),
                        link_item(
                            "settings-about-themes",
                            t!("settings-about-themes-title"),
                            t!("settings-about-themes-description"),
                            THEMES_URL,
                        ),
                    ])),
            )
            .group(
                group()
                    .variant(GroupBoxVariant::Normal)
                    .item(copyright_item()),
            )
    }
}

/// Lo que muestra una fila de notas de versión.
#[derive(Clone)]
enum NotesBody {
    /// Las notas, en Markdown.
    Text(String),
    /// Por qué no hay notas que mostrar.
    Message(String),
}

/// Lo que se muestra de las notas de la versión instalada mientras llegan, si llegan.
fn notes_body(notes: &Remote<String>) -> NotesBody {
    match notes {
        Remote::Idle | Remote::Loading => NotesBody::Message(t!("settings-about-notes-loading")),
        Remote::Ready(text) if text.is_empty() => {
            NotesBody::Message(t!("settings-about-notes-empty"))
        }
        Remote::Ready(text) => NotesBody::Text(text.clone()),
        Remote::Failed(_) => NotesBody::Message(t!("settings-about-notes-failed")),
    }
}

/// Ancho del diálogo de las novedades.
const NOTES_DIALOG_WIDTH: f32 = 640.0;

/// Alto máximo del cuerpo del diálogo de las novedades; si el texto lo pasa, se desplaza.
const NOTES_BODY_MAX_HEIGHT: f32 = 420.0;

/// Una fila con el título de una versión: con notas, un botón abre un diálogo que las muestra con formato; sin ellas,
/// la fila dice por qué.
fn notes_item(id: &'static str, title: String, body: NotesBody) -> SettingItem {
    SettingItem::render(move |_, _, cx| {
        let muted = cx.theme().muted_foreground;
        match &body {
            NotesBody::Text(text) => {
                let (dialog_title, text) = (SharedString::from(title.clone()), text.clone());
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(div().font_semibold().child(title.clone()))
                    .child(
                        Button::new(id)
                            .small()
                            .label(t!("settings-about-notes-open"))
                            .on_click(move |_, window, cx| {
                                let (dialog_title, text) = (dialog_title.clone(), text.clone());
                                let scroll = ScrollHandle::new();
                                window.open_dialog(cx, move |dialog, _, _| {
                                    dialog
                                        .title(dialog_title.clone())
                                        .width(px(NOTES_DIALOG_WIDTH))
                                        .child(bounded(
                                            "about-notes-body",
                                            NOTES_BODY_MAX_HEIGHT,
                                            &scroll,
                                            TextView::markdown("about-notes-text", text.clone()),
                                        ))
                                });
                            }),
                    )
                    .into_any_element()
            }
            NotesBody::Message(message) => v_flex()
                .w_full()
                .gap_2()
                .child(div().font_semibold().child(title.clone()))
                .child(div().text_sm().text_color(muted).child(message.clone()))
                .into_any_element(),
        }
    })
}

/// La fila de las personas que contribuyen: imagen y usuario, y un clic abre su perfil.
fn contributors_item(people: &Remote<Vec<Contributor>>) -> SettingItem {
    let people = people.clone();
    SettingItem::render(move |_, _, cx| {
        let muted = cx.theme().muted_foreground;
        let message = |text: String| {
            div()
                .w_full()
                .text_sm()
                .text_center()
                .text_color(muted)
                .child(text)
                .into_any_element()
        };
        match &people {
            Remote::Ready(list) if !list.is_empty() => h_flex()
                .w_full()
                .flex_wrap()
                .justify_center()
                .gap_4()
                .children(
                    list.iter()
                        .enumerate()
                        .map(|(index, person)| contributor(index, person)),
                )
                .into_any_element(),
            Remote::Ready(_) => message(t!("settings-about-contributors-empty")),
            Remote::Failed(_) => message(t!("settings-about-contributors-failed")),
            Remote::Idle | Remote::Loading => message(t!("settings-about-contributors-loading")),
        }
    })
}

/// Una persona: su imagen (o sus iniciales) y su usuario.
fn contributor(index: usize, person: &Contributor) -> impl IntoElement {
    let avatar = Avatar::new()
        .name(SharedString::from(person.login.clone()))
        .size_10();
    let avatar = match &person.avatar {
        Some(image) => avatar.src(Arc::new(Image::from_bytes(
            image_format(image.format),
            image.bytes.to_vec(),
        ))),
        None => avatar,
    };
    let page = person.page.clone();
    v_flex()
        .w(px(104.0))
        .items_center()
        .gap_1()
        .child(avatar)
        .child(
            Button::new(("contributor", index))
                .ghost()
                .xsmall()
                .label(person.login.clone())
                .on_click(move |_, _, cx| cx.open_url(&page)),
        )
}

/// El aviso de derechos del pie de la página.
fn copyright_item() -> SettingItem {
    SettingItem::render(|_, _, cx| {
        let muted = cx.theme().muted_foreground;
        div()
            .w_full()
            .text_xs()
            .text_color(muted)
            .child(t!("settings-about-copyright"))
    })
}

/// Los colores con los que se dibuja la maqueta de un tema.
#[derive(Clone, Copy)]
struct Swatch {
    background: Hsla,
    foreground: Hsla,
    sidebar: Hsla,
    primary: Hsla,
    muted: Hsla,
}

impl Swatch {
    /// Los colores con los que la aplicación se vería con `config`. Se resuelven como al aplicarlo, así que
    /// lo que el tema no define sale de sus propios colores o de los de su modo, nunca del tema activo.
    fn of(config: &Rc<ThemeConfig>) -> Self {
        let mut theme = Theme::default();
        theme.apply_config(config);
        Self {
            background: theme.background,
            foreground: theme.foreground,
            sidebar: theme.sidebar,
            primary: theme.primary,
            muted: theme.muted,
        }
    }
}

/// Una barra redondeada, para sugerir texto.
fn mock_bar(color: Hsla, width: f32) -> Div {
    div().h(px(4.0)).w(px(width)).rounded_full().bg(color)
}

/// Un cuadrado, para sugerir una tarjeta.
fn mock_tile(color: Hsla) -> Div {
    div().size(px(22.0)).rounded_sm().bg(color)
}

/// La maqueta de una ventana con los colores de un tema: barra lateral, título, tarjetas y un punto de acento.
fn mockup(swatch: Swatch) -> Div {
    h_flex()
        .w(px(MOCKUP_WIDTH))
        .h(px(MOCKUP_HEIGHT))
        .flex_none()
        .bg(swatch.background)
        .child(
            v_flex()
                .w(px(34.0))
                .h_full()
                .flex_none()
                .gap_1()
                .p_2()
                .bg(swatch.sidebar)
                .child(mock_bar(swatch.foreground.opacity(0.45), 20.0))
                .child(mock_bar(swatch.foreground.opacity(0.25), 14.0))
                .child(mock_bar(swatch.foreground.opacity(0.25), 18.0)),
        )
        .child(
            v_flex()
                .flex_1()
                .gap_2()
                .p_2()
                .child(mock_bar(swatch.foreground.opacity(0.55), 52.0))
                .child(
                    h_flex()
                        .gap_1()
                        .child(mock_tile(swatch.primary))
                        .child(mock_tile(swatch.muted))
                        .child(mock_tile(swatch.muted)),
                )
                .child(div().size(px(6.0)).rounded_full().bg(swatch.primary)),
        )
}

/// La maqueta de «Sistema»: la mitad izquierda con el tema claro por defecto y la derecha con el oscuro.
fn system_mockup(light: Swatch, dark: Swatch) -> Div {
    let half = px(MOCKUP_WIDTH / 2.0);
    div()
        .relative()
        .w(px(MOCKUP_WIDTH))
        .h(px(MOCKUP_HEIGHT))
        .flex_none()
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .w(half)
                .h_full()
                .overflow_hidden()
                .child(mockup(light)),
        )
        .child(
            div()
                .absolute()
                .top_0()
                .right_0()
                .w(half)
                .h_full()
                .overflow_hidden()
                .child(div().ml(-half).child(mockup(dark))),
        )
}

/// La galería de temas: una maqueta por tema (el del sistema, los que trae la aplicación y los importados) y, al final,
/// un recuadro que abre la carpeta donde se importan. Tocar una maqueta aplica el tema.
fn theme_gallery(
    state: &Entity<UiState>,
    bridge: &Rc<EngineBridge>,
    folder: &Path,
    cx: &App,
) -> Div {
    let (primary, border, foreground, muted) = {
        let theme = cx.theme();
        (
            theme.primary,
            theme.border,
            theme.foreground,
            theme.muted_foreground,
        )
    };
    let current = ui_of(state, cx).theme;
    let registry = ThemeRegistry::global(cx);
    let system = system_mockup(
        Swatch::of(registry.default_light_theme()),
        Swatch::of(registry.default_dark_theme()),
    );
    let mut choices: Vec<(String, String, Div)> = vec![(
        UiSettings::SYSTEM.to_owned(),
        t!("settings-theme-system"),
        system,
    )];
    choices.extend(
        registry
            .sorted_themes()
            .into_iter()
            .filter(|theme| !theme.is_default)
            .map(|theme| {
                (
                    theme.name.to_string(),
                    theme.name.to_string(),
                    mockup(Swatch::of(theme)),
                )
            }),
    );

    let mut gallery = h_flex().w_full().gap_4().flex_wrap().items_start().py_2();
    for (index, (value, label, preview)) in choices.into_iter().enumerate() {
        let selected = value == current;
        let (state, bridge) = (state.clone(), Rc::clone(bridge));
        gallery = gallery.child(
            v_flex()
                .id(("settings-theme", index))
                .gap_2()
                .items_center()
                .cursor_pointer()
                .on_click(move |_, _, cx| {
                    save(&state, &bridge, cx, |ui| ui.theme = value.clone());
                })
                .child(
                    div()
                        .rounded_lg()
                        .overflow_hidden()
                        .border_2()
                        .border_color(if selected { primary } else { border })
                        .child(preview),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(if selected { foreground } else { muted })
                        .child(SharedString::from(label)),
                ),
        );
    }
    let folder = folder.to_path_buf();
    gallery.child(
        v_flex()
            .id("settings-theme-folder")
            .gap_2()
            .items_center()
            .cursor_pointer()
            .on_click(move |_, _, cx| cx.reveal_path(&folder))
            .child(
                div()
                    .w(px(MOCKUP_WIDTH + 4.0))
                    .h(px(MOCKUP_HEIGHT + 4.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_lg()
                    .border_2()
                    .border_dashed()
                    .border_color(border)
                    .text_color(muted)
                    .child(Icon::new(CatalogIcon::FolderPlus).size_6()),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .child(t!("settings-theme-open-folder")),
            ),
    )
}

/// Una fila con un botón que hace `action`: abrir una carpeta, mostrar un archivo o abrir un enlace.
fn action_item(
    id: &'static str,
    title: String,
    description: String,
    label: String,
    action: impl Fn(&mut App) + 'static,
) -> SettingItem {
    let action = Rc::new(action);
    SettingItem::new(
        title,
        SettingField::render(move |_, _, _| {
            let action = Rc::clone(&action);
            Button::new(id)
                .small()
                .w(px(ACTION_BUTTON_WIDTH))
                .label(label.clone())
                .on_click(move |_, _, cx| action(cx))
        }),
    )
    .description(description)
}

/// Una fila con un enlace que se abre en el navegador.
fn link_item(
    id: &'static str,
    title: String,
    description: String,
    url: &'static str,
) -> SettingItem {
    action_item(id, title, description, t!("settings-open"), move |cx| {
        cx.open_url(url);
    })
}

/// La acción de mostrar `path` en el explorador de archivos del sistema.
fn reveal(path: PathBuf) -> impl Fn(&mut App) + 'static {
    move |cx| cx.reveal_path(&path)
}

/// Los ajustes de la interfaz que tiene guardados el modelo.
pub(crate) fn ui_of(state: &Entity<UiState>, cx: &App) -> UiSettings {
    state.read(cx).settings.settings.ui.clone()
}

/// Cambia un ajuste de la interfaz sobre lo que hay guardado y lo manda guardar; si no se puede, lo deja en el registro.
pub(crate) fn save(
    state: &Entity<UiState>,
    bridge: &EngineBridge,
    cx: &mut App,
    edit: impl FnOnce(&mut UiSettings),
) {
    let mut ui = ui_of(state, cx);
    edit(&mut ui);
    if let Err(error) = bridge.save_ui(ui) {
        log::warn!("ajustes: no se pudo guardar la interfaz: {error}");
    }
}

impl Render for SettingsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().flex().flex_col().size_full().min_h_0().child(
            Settings::new("syon-settings")
                .with_group_variant(GroupBoxVariant::Fill)
                .pages([
                    self.general_page(cx),
                    self.appearance_page(),
                    self.connections_page(cx),
                    self.about_page(cx),
                ]),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::component::ThemeMode;

    #[test]
    fn la_miniatura_de_un_tema_no_depende_del_que_esta_activo() {
        let theme = |mode: ThemeMode, background: &str| {
            let mut config = ThemeConfig::default();
            config.mode = mode;
            config.colors.background = Some(background.to_owned().into());
            Rc::new(config)
        };

        // Sin color de barra lateral, sale del fondo del propio tema.
        let light = Swatch::of(&theme(ThemeMode::Light, "#FFFFFF"));
        let dark = Swatch::of(&theme(ThemeMode::Dark, "#101010"));

        assert!(light.sidebar.l > 0.8, "{:?}", light.sidebar);
        assert!(dark.sidebar.l < 0.2, "{:?}", dark.sidebar);
    }
}
