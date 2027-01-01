//! Pantalla de Chat: el chat unificado de Kick y Twitch, el envío y el panel lateral de [`ChatSidePanel`].
//!
//! La lista es un `MessageScroller`: pinta solo las filas visibles, mide su altura (un mensaje largo ocupa varias
//! líneas) y sigue al último mensaje mientras no se suba a leer. Los datos viven en `UiState.chat`; la vista solo
//! mantiene el número de filas del scroller al día con el modelo. Esa cuenta, el color del autor, a quién se envía y
//! qué emotes lleva cada mensaje están en funciones puras al principio del archivo para probarlas sin GPUI.
//!
//! Los emotes ([ADR-0042](../../../../docs/adr/0042-imagenes-de-emotes-en-disco.md)): un mensaje con emotes se parte con
//! `split_message` y se dibuja como una fila que salta de línea, con el texto por palabras y cada emote como imagen de
//! alto fijo. La imagen sale del archivo que el engine dejó en la caché; mientras no está (o si falla) se ve el nombre
//! del emote con la misma altura, para que la fila no cambie de alto cuando llega. Al llegar filas nuevas la vista pide
//! al engine las imágenes que aún no se han pedido.

use crate::assets::brand;
use crate::badge::solid_badge;
use crate::i18n::t;
use crate::press::pressable;
use crate::scroll::MiddleScroll;
use crate::toasts::Toast;
use crate::views::chat_panel::{ChatSidePanel, mute};
use crate::views::connections::platform_name;
use crate::views::push_toast;
use crate::{
    bridge::EngineBridge,
    models::{
        AvatarsModel, ChatFilter, ChatLine, EmoteImageState, EmoteImagesModel, PLATFORMS, UiState,
    },
};
use gpui_kit::assets::IconName as CatalogIcon;
use gpui_kit::component::{
    ActiveTheme, Disableable as _, Icon, IconName, Sizable as _, StyledExt,
    avatar::Avatar,
    badge::Badge,
    button::{Button, ButtonVariants, DropdownButton},
    h_flex,
    input::{Input, InputEvent, InputState},
    menu::PopupMenuItem,
    message_scroller::{MessageScroller, MessageScrollerState},
    tag::Tag,
    tooltip::Tooltip,
    v_flex,
};
use gpui_kit::{
    AnyElement, AnyWindowHandle, App, Bounds, Context, Entity, Global, Hsla, Image, ImageFormat,
    IntoElement, ObjectFit, ParentElement, Render, Role, SharedString, StyleRefinement, Styled,
    Subscription, TitlebarOptions, Window, WindowBounds, WindowOptions, div, img, prelude::*, px,
    rgb, size,
};
use jiff::tz::TimeZone;
use std::{path::Path, rc::Rc, sync::Arc};
use syon_app::{
    AvatarFormat, AvatarKey, ChatLink, ChatSegment, ConnectionStatus, EmoteImage, find_link,
    split_message,
};
use syon_domain::{ChatEmote, ChatRoles, Platform};

/// Tiempo máximo entre dos mensajes seguidos del mismo usuario para agruparlos (2 minutos).
const GROUP_WINDOW_MS: i64 = 2 * 60 * 1000;

/// Posición de una fila dentro de una racha de mensajes consecutivos del mismo autor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct GroupPos {
    /// Hay un mensaje previo del mismo grupo justo encima.
    continues_prev: bool,
    /// Hay un mensaje siguiente del mismo grupo justo debajo.
    continues_next: bool,
}

impl GroupPos {
    const fn is_first(self) -> bool {
        !self.continues_prev
    }

    const fn is_last(self) -> bool {
        !self.continues_next
    }
}

/// Indica si `current` continúa el grupo visual de `previous`.
fn same_message_group(previous: &ChatLine, current: &ChatLine) -> bool {
    if previous.platform != current.platform || previous.is_self != current.is_self {
        return false;
    }
    let same_author = match (&previous.author_id, &current.author_id) {
        (Some(a), Some(b)) => a == b,
        _ => previous.author == current.author,
    };
    let delta_ms = current
        .received_at
        .as_unix_ms()
        .saturating_sub(previous.received_at.as_unix_ms());
    same_author && (0..=GROUP_WINDOW_MS).contains(&delta_ms)
}

/// Plataformas a las que se envía con este filtro: la elegida, o todas.
fn send_targets(filter: ChatFilter) -> Vec<Platform> {
    match filter {
        ChatFilter::All => PLATFORMS.to_vec(),
        ChatFilter::Only(platform) => vec![platform],
    }
}

/// De las plataformas del filtro, las que están conectadas y por tanto pueden recibir un mensaje.
fn connected_targets(state: &UiState, filter: ChatFilter) -> Vec<Platform> {
    send_targets(filter)
        .into_iter()
        .filter(|platform| {
            state
                .connections
                .get(*platform)
                .is_some_and(|entry| entry.status == ConnectionStatus::Connected)
        })
        .collect()
}

/// Qué muestra la etiqueta de destino junto al campo de texto.
fn target_label(filter: ChatFilter) -> String {
    match filter {
        ChatFilter::All => t!("chat-target-all"),
        ChatFilter::Only(platform) => {
            t!("chat-target-one", platform = platform_name(platform))
        }
    }
}

/// Opciones del desplegable del botón de enviar, en orden: el texto de cada una y el filtro que fija. El filtro de la
/// lista y el destino del envío son lo mismo, así que elegir una opción cambia ambas cosas.
pub(crate) fn send_choices() -> [(String, ChatFilter); 3] {
    [
        (t!("chat-both-platforms"), ChatFilter::All),
        (
            platform_name(Platform::Kick).to_owned(),
            ChatFilter::Only(Platform::Kick),
        ),
        (
            platform_name(Platform::Twitch).to_owned(),
            ChatFilter::Only(Platform::Twitch),
        ),
    ]
}

/// Color `#rrggbb` de la plataforma como número `0xrrggbb`; `None` si no tiene ese formato.
fn parse_hex_color(text: &str) -> Option<u32> {
    let digits = text.strip_prefix('#')?;
    if digits.len() != 6 || !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(digits, 16).ok()
}

/// Calcula (fondo, texto, borde) con contraste garantizado en tema claro y oscuro.
fn author_tag_colors(hex: u32, is_dark: bool) -> (Hsla, Hsla, Hsla) {
    let base: Hsla = rgb(hex).into();
    let mut fg = base;
    fg.l = if is_dark {
        fg.l.max(0.72)
    } else {
        fg.l.min(0.34)
    };
    (base.opacity(0.14), fg, base.opacity(0.32))
}

/// Etiqueta con el nombre del autor, legible tanto en tema claro como oscuro.
fn author_tag(author: &str, color: Option<&str>, is_dark: bool) -> Tag {
    let tag = match color.and_then(parse_hex_color) {
        Some(hex) => {
            let (bg, fg, border) = author_tag_colors(hex, is_dark);
            Tag::custom(bg, fg, border)
        }
        None => Tag::secondary(),
    };
    tag.small()
        .font_semibold()
        .rounded_full()
        .child(SharedString::from(author.to_owned()))
}

/// Roles del autor, en español y de mayor a menor peso.
fn role_badges(roles: ChatRoles) -> Vec<RoleBadge> {
    [
        (
            roles.broadcaster,
            CatalogIcon::Crown,
            0x00e9_1916,
            t!("chat-role-broadcaster"),
        ),
        (
            roles.moderator,
            CatalogIcon::Sword,
            0x0000_ad03,
            t!("chat-role-moderator"),
        ),
        (
            roles.vip,
            CatalogIcon::Gem,
            0x00e0_05b9,
            t!("chat-role-vip"),
        ),
        (
            roles.subscriber,
            CatalogIcon::Star,
            0x00a9_70ff,
            t!("chat-role-subscriber"),
        ),
    ]
    .into_iter()
    .filter_map(|(has, icon, color, label)| has.then_some(RoleBadge { icon, color, label }))
    .collect()
}

/// Un rol del autor, dibujado como icono con su nombre al pasar el ratón.
struct RoleBadge {
    icon: CatalogIcon,
    /// Color `0xrrggbb`.
    color: u32,
    label: String,
}

/// Hora local `HH:MM` de un instante en milisegundos Unix; vacía si el instante no se puede representar.
fn clock(unix_ms: i64, zone: &TimeZone) -> String {
    jiff::Timestamp::from_millisecond(unix_ms)
        .map(|instant| {
            instant
                .to_zoned_datetime(zone.clone())
                .strftime("%H:%M")
                .to_string()
        })
        .unwrap_or_default()
}

/// Alto con el que se dibuja un emote, en píxeles. El nombre que se ve mientras no hay imagen tiene el mismo alto.
const EMOTE_HEIGHT: f32 = 24.0;
/// Alto de un GIF, fijo para que la fila no cambie mientras se decodifica.
const GIF_HEIGHT: f32 = 140.0;

/// Imágenes que hay que tener para dibujar los emotes de un mensaje de `platform`. Un emote con un identificador que no
/// sirve para armar su dirección se deja fuera: se verá su nombre.
fn emote_images(platform: Platform, emotes: &[ChatEmote]) -> Vec<EmoteImage> {
    emotes
        .iter()
        .filter_map(|emote| EmoteImage::new(platform, &emote.id))
        .collect()
}

/// Trozos del mensaje si lleva algún emote; `None` si es solo texto, que se dibuja de una pieza y conserva el ajuste de
/// línea y la selección normales.
fn body_segments(text: &str, emotes: &[ChatEmote]) -> Option<Vec<ChatSegment>> {
    let segments = split_message(text, emotes);
    let needs_parts = segments.iter().any(|segment| match segment {
        ChatSegment::Emote { .. } => true,
        ChatSegment::Text(text) => text
            .split_whitespace()
            .any(|word| find_link(word).is_some()),
    });
    needs_parts.then_some(segments)
}

/// Lo que el scroller sabe del modelo: con qué filtro, cuántas filas y cuántas salieron ya por el tope.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Snapshot {
    filter: ChatFilter,
    len: usize,
    evicted: u64,
}

/// Qué hay que hacerle al scroller para que vuelva a coincidir con el modelo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Plan {
    /// Nada: las mismas filas.
    Keep,
    /// Empezar de nuevo con esta cantidad de filas (cambió el filtro o la cuenta no cuadra).
    Reset(usize),
    /// Quitar filas por arriba (las descartó el tope) y añadir otras por abajo.
    Edit { drop_front: usize, append: usize },
}

/// Compara la última foto con la de ahora. Conservar el scroller (en vez de reiniciarlo) mantiene la posición de
/// lectura de quien subió a ver mensajes antiguos mientras siguen llegando otros.
fn plan_sync(before: Snapshot, now: Snapshot) -> Plan {
    if before.filter != now.filter {
        return Plan::Reset(now.len);
    }
    let dropped = usize::try_from(now.evicted.saturating_sub(before.evicted)).unwrap_or(usize::MAX);
    if dropped > before.len {
        return Plan::Reset(now.len);
    }
    let kept = before.len - dropped;
    if now.len < kept {
        return Plan::Reset(now.len);
    }
    let append = now.len - kept;
    if dropped == 0 && append == 0 {
        Plan::Keep
    } else {
        Plan::Edit {
            drop_front: dropped,
            append,
        }
    }
}

/// Emote dibujado: su imagen si ya está en la caché y, si no (todavía llega, falló o el archivo no se puede leer), su
/// nombre atenuado con la misma altura. `key` identifica este emote dentro del chat: GPUI solo anima un GIF o un WebP
/// cuyo elemento tiene identificador, porque ahí guarda el fotograma por el que va.
fn emote_element(
    key: SharedString,
    platform: Platform,
    id: &str,
    name: &str,
    images: &EmoteImagesModel,
    muted: Hsla,
) -> AnyElement {
    let name = SharedString::from(name.to_owned());
    let placeholder = move || {
        div()
            .h(px(EMOTE_HEIGHT))
            .flex()
            .items_center()
            .text_color(muted)
            .child(name.clone())
            .into_any_element()
    };
    let path =
        EmoteImage::new(platform, id).and_then(|emote| images.path(&emote).map(Path::to_path_buf));
    match path {
        Some(path) => img(path)
            .h(px(EMOTE_HEIGHT))
            .flex_none()
            .object_fit(ObjectFit::Contain)
            .with_fallback(placeholder)
            .id(key)
            .into_any_element(),
        None => placeholder(),
    }
}

/// El GIF de `!gif` con la atribución que exige GIPHY. El identificador hace que GPUI lo anime.
fn gif_element(line: usize, path: &Path, muted: Hsla) -> impl IntoElement {
    let key = SharedString::from(format!("gif-{line}"));
    v_flex()
        .gap_1()
        .child(
            img(path.to_path_buf())
                .h(px(GIF_HEIGHT))
                .max_w_full()
                .object_fit(ObjectFit::Contain)
                .id(key),
        )
        .child(div().text_xs().text_color(muted).child("Powered By GIPHY"))
}

/// Cuerpo de un mensaje con emotes: una fila que salta de línea con el texto por palabras y cada emote como imagen.
fn message_body(
    line: usize,
    platform: Platform,
    segments: Vec<ChatSegment>,
    images: &EmoteImagesModel,
    muted: Hsla,
    link_color: Option<Hsla>,
) -> impl IntoElement {
    let mut row = h_flex().flex_wrap().items_center().gap_x_1().min_w(px(0.0));
    for (position, segment) in segments.into_iter().enumerate() {
        match segment {
            ChatSegment::Text(text) => {
                for (index, word) in text.split_whitespace().enumerate() {
                    row = row.child(match (link_color, find_link(word)) {
                        (Some(color), Some(link)) => {
                            let key = SharedString::from(format!("link-{line}-{position}-{index}"));
                            link_word(key, word, link, color)
                        }
                        _ => SharedString::from(word.to_owned()).into_any_element(),
                    });
                }
            }
            ChatSegment::Emote { id, name } => {
                let key = SharedString::from(format!("emote-{line}-{position}"));
                row = row.child(emote_element(key, platform, &id, &name, images, muted));
            }
        }
    }
    row
}

/// Ancho de la columna del avatar; las filas que continúan un grupo dejan el mismo hueco.
/// Una palabra con un enlace: al pulsarlo se abre el navegador.
fn link_word(key: SharedString, word: &str, link: ChatLink, color: Hsla) -> AnyElement {
    let part = |range: std::ops::Range<usize>| {
        SharedString::from(word.get(range).unwrap_or_default().to_owned())
    };
    let url = SharedString::from(link.url);
    let tooltip = url.clone();
    h_flex()
        .max_w_full()
        .min_w(px(0.0))
        .child(part(0..link.start))
        .child(
            div()
                .id(key)
                .min_w(px(0.0))
                .role(Role::Link)
                .cursor_pointer()
                .underline()
                .text_color(color)
                .tooltip(move |window, cx| Tooltip::new(tooltip.clone()).build(window, cx))
                .on_click(move |_, _, cx| cx.open_url(&url))
                .child(part(link.start..link.end)),
        )
        .child(part(link.end..word.len()))
        .into_any_element()
}

const AVATAR_COLUMN: f32 = 40.0;
/// Separación entre el avatar y la burbuja.
const AVATAR_GAP: f32 = 8.0;
/// Ancho del panel lateral.
const PANEL_WIDTH: f32 = 320.0;
/// Alto de la franja superior, igual en la lista y en el panel.
pub(crate) const HEADER_HEIGHT: f32 = 44.0;

/// Por debajo de este ancho, la ventana aparte quita los avatares.
const COMPACT_WIDTH: f32 = 480.0;

/// Si la vista se dibuja compacta; solo la ventana aparte lo hace.
fn is_compact(popped: bool, width: f32) -> bool {
    popped && width < COMPACT_WIDTH
}

/// Cómo se dibuja una fila.
#[derive(Debug, Clone, Copy)]
struct RowLayout {
    group: GroupPos,
    /// Sin avatar: la plataforma se indica con su icono en la cabecera.
    compact: bool,
}

/// Color del icono de una plataforma sobre el color de su marca.
fn platform_ink(platform: Platform) -> Hsla {
    match platform {
        Platform::Kick => rgb(0x000000).into(),
        Platform::Twitch | Platform::YouTube => rgb(0xffffff).into(),
    }
}

/// Una fila del chat, siempre alineada a la izquierda: avatar con el badge de su plataforma, cabecera
/// con los roles, el nombre y la hora, y la burbuja con el texto y sus emotes. Los mensajes seguidos
/// del mismo usuario se agrupan bajo una sola cabecera.
fn chat_row(
    index: usize,
    line: &ChatLine,
    layout: RowLayout,
    images: &EmoteImagesModel,
    avatars: &AvatarsModel,
    moderation: &Moderation,
    cx: &App,
) -> impl IntoElement {
    let RowLayout { group, compact } = layout;
    let theme = cx.theme();
    let muted = theme.muted_foreground;
    let is_dark = theme.is_dark();
    let own = line.is_self == Some(true);

    let text = div()
        .min_w(px(0.0))
        .when(line.deleted, |this| this.line_through().text_color(muted));
    let text = match body_segments(&line.text, &line.emotes) {
        Some(segments) => text.child(message_body(
            index,
            line.platform,
            segments,
            images,
            muted,
            // Lo de un mensaje borrado no se puede abrir.
            (!line.deleted).then_some(theme.link),
        )),
        None => text.child(SharedString::from(line.text.clone())),
    };
    let text = match &line.gif {
        Some(path) if !line.deleted => v_flex()
            .gap_1()
            .child(text)
            .child(gif_element(index, path, muted)),
        _ => text,
    };
    // La cabecera va sola encima, para que el avatar quede a la altura de la primera burbuja.
    let header = group.is_first().then(|| {
        let mut header = h_flex()
            .gap_1p5()
            .items_center()
            .when(!compact, |this| this.pl(px(AVATAR_COLUMN + AVATAR_GAP)));
        if compact {
            let (name, icon, color) = brand(line.platform);
            header = header.child(solid_badge(
                ("chat-platform", index),
                Icon::default().path(icon).size_3(),
                rgb(color).into(),
                platform_ink(line.platform),
                name,
            ));
        }
        for (slot, role) in role_badges(line.roles).into_iter().enumerate() {
            header = header.child(solid_badge(
                ("chat-role", index * 4 + slot),
                Icon::new(role.icon).size_3(),
                rgb(role.color).into(),
                rgb(0xffffff).into(),
                role.label,
            ));
        }
        header = header
            .child(author_tag(&line.author, line.color.as_deref(), is_dark))
            .child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .child(SharedString::from(clock(
                        line.received_at.as_unix_ms(),
                        &TimeZone::system(),
                    ))),
            );
        if !own && !line.roles.broadcaster {
            header = header.child(moderation.mute_button(index, line, cx));
        }
        header
    });
    let avatar = div()
        .w(px(AVATAR_COLUMN))
        .flex_none()
        .when(group.is_first(), |this| {
            this.child(author_avatar(line, avatars))
        });
    // La primera burbuja mide al menos lo que el avatar, con el texto centrado.
    let bubble = v_flex()
        .max_w_full()
        .when(group.is_first() && !compact, |this| {
            this.min_h(px(AVATAR_COLUMN)).justify_center()
        })
        .px_3()
        .py_1()
        .rounded(theme.radius_lg)
        .bg(if own {
            theme.primary.opacity(0.16)
        } else {
            theme.secondary
        })
        .child(text);
    let mut content = v_flex()
        .flex_1()
        .min_w(px(0.0))
        .items_start()
        .gap_1()
        .child(bubble);
    if line.deleted {
        content = content.child(
            div()
                .text_xs()
                .text_color(muted)
                .child(t!("chat-deleted-by-platform")),
        );
    }

    v_flex()
        .id(("chat-line", index))
        .role(Role::ListItem)
        .group("chat-row")
        .w_full()
        .gap_1()
        .px_3()
        .when(group.is_first() && !compact, |this| this.pt_3())
        .when(group.is_first() && compact, |this| this.pt_2())
        .when(!group.is_first(), |this| this.pt_1())
        .when(group.is_last(), |this| this.pb_1())
        .children(header)
        .child(
            h_flex()
                .w_full()
                .items_start()
                .gap(px(AVATAR_GAP))
                .when(!compact, |this| this.child(avatar))
                .child(content),
        )
}

/// Lo que hace falta para silenciar a alguien desde su mensaje.
struct Moderation {
    state: Entity<UiState>,
    bridge: Rc<EngineBridge>,
}

impl Moderation {
    /// Botón que aparece al pasar el ratón por la fila.
    fn mute_button(&self, index: usize, line: &ChatLine, cx: &App) -> impl IntoElement {
        let (state, bridge) = (self.state.clone(), self.bridge.clone());
        let (id, name) = (line.author_id.clone(), line.author.clone());
        let muted = self
            .state
            .read(cx)
            .settings
            .settings
            .chat
            .ignored_users
            .iter()
            .any(|user| {
                (id.is_some() && user.author_id == id)
                    || user
                        .name
                        .as_deref()
                        .is_some_and(|other| other.eq_ignore_ascii_case(&name))
            });
        div()
            .when(!muted, |this| {
                this.invisible()
                    .group_hover("chat-row", |style| style.visible())
            })
            .child(
                Button::new(("chat-mute", index))
                    .ghost()
                    .xsmall()
                    .icon(Icon::new(CatalogIcon::VolumeX))
                    .tooltip(if muted {
                        t!("chat-muted-already")
                    } else {
                        t!("chat-mute-user")
                    })
                    .disabled(muted)
                    .on_click(move |_, _, cx| {
                        let mut rules = state.read(cx).settings.settings.chat.clone();
                        if mute(&mut rules.ignored_users, id.clone(), &name)
                            && let Err(error) = bridge.save_chat_rules(rules)
                        {
                            log::warn!("chat: no se pudo silenciar: {error}");
                        }
                    }),
            )
    }
}

/// Usuario al que pedirle el avatar de `line`, si el evento trae su identificador y es uno válido.
fn avatar_key(line: &ChatLine) -> Option<AvatarKey> {
    AvatarKey::new(line.platform, line.author_id.as_deref()?)
}

/// Formato de GPUI que corresponde al de un avatar.
pub(super) const fn image_format(format: AvatarFormat) -> ImageFormat {
    match format {
        AvatarFormat::Png => ImageFormat::Png,
        AvatarFormat::Jpeg => ImageFormat::Jpeg,
        AvatarFormat::Webp => ImageFormat::Webp,
        AvatarFormat::Gif => ImageFormat::Gif,
    }
}

/// El avatar del autor de `line` con el badge de su plataforma en la esquina inferior derecha.
fn author_avatar(line: &ChatLine, avatars: &AvatarsModel) -> Badge {
    let avatar = Avatar::new()
        .name(SharedString::from(line.author.clone()))
        .size_10();
    let avatar = match avatar_key(line).and_then(|key| avatars.image(&key)) {
        Some(image) => avatar.src(Arc::new(Image::from_bytes(
            image_format(image.format),
            image.bytes.to_vec(),
        ))),
        None => avatar,
    };
    let (_, platform_icon, platform_color) = brand(line.platform);
    Badge::new()
        .icon(
            Icon::default()
                .path(platform_icon)
                .size_2p5()
                .text_color(platform_ink(line.platform)),
        )
        .color(rgb(platform_color))
        .child(avatar)
}

/// Pide al engine las imágenes de los emotes de las últimas `count` filas visibles que aún no se han pedido. El modelo
/// recuerda lo pedido, así que cada emote se pide una sola vez, y si no se puede ni lanzar el hilo del puente el emote
/// queda como fallido y se ve su nombre. Actualizar el modelo aquí no avisa a las vistas: nada que dibujar cambia
/// hasta que llega la imagen.
fn request_images(state: &Entity<UiState>, bridge: &EngineBridge, count: usize, cx: &mut App) {
    let (wanted, avatars): (Vec<EmoteImage>, Vec<AvatarKey>) = {
        let chat = &state.read(cx).chat;
        let len = chat.visible_len();
        let lines: Vec<&ChatLine> = (len.saturating_sub(count)..len)
            .filter_map(|index| chat.visible_at(index))
            .collect();
        (
            lines
                .iter()
                .flat_map(|line| emote_images(line.platform, &line.emotes))
                .collect(),
            lines.iter().filter_map(|line| avatar_key(line)).collect(),
        )
    };
    if wanted.is_empty() && avatars.is_empty() {
        return;
    }
    state.update(cx, |state, _| {
        let to_fetch = state.images.request(wanted);
        if let Err(error) = bridge.fetch_emote_images(to_fetch.clone()) {
            for emote in to_fetch {
                state
                    .images
                    .set(emote, EmoteImageState::Failed(error.to_string()));
            }
        }
        let users = state.avatars.request(avatars);
        if bridge.fetch_avatars(users.clone()).is_err() {
            // Sin hilo para pedirlos se quedan las iniciales; no se insiste en esta sesión.
            for key in users {
                state.avatars.set(key, None);
            }
        }
    });
}

/// Vista de la pantalla de Chat.
pub(crate) struct ChatView {
    state: Entity<UiState>,
    bridge: Rc<EngineBridge>,
    scroller: Entity<MessageScrollerState>,
    /// Lo último que se le dijo al scroller.
    synced: Snapshot,
    /// GIF que el scroller ya midió.
    gifs: u64,
    input: Entity<InputState>,
    panel: Entity<ChatSidePanel>,
    panel_open: bool,
    /// Esta vista vive en la ventana aparte, que no ofrece abrir otra.
    popped: bool,
    _observe: Subscription,
    _enter: Subscription,
}

impl ChatView {
    pub(crate) fn new(
        state: Entity<UiState>,
        bridge: Rc<EngineBridge>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let synced = Self::snapshot(&state, cx);
        request_images(&state, &bridge, synced.len, cx);
        let gifs = state.read(cx).chat.gif_count();
        let scroller = cx.new(|cx| MessageScrollerState::new(synced.len, cx));
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(t!("chat-placeholder")));
        let observe = cx.observe(&state, |this, _, cx| {
            this.sync(cx);
            cx.notify();
        });
        let enter = cx.subscribe_in(&input, window, |this, _, event: &InputEvent, window, cx| {
            if let InputEvent::PressEnter {
                secondary: false, ..
            } = event
            {
                this.send(window, cx);
            }
        });
        let panel = cx.new(|cx| ChatSidePanel::new(state.clone(), bridge.clone(), window, cx));
        Self {
            panel,
            panel_open: true,
            popped: false,
            state,
            bridge,
            scroller,
            synced,
            gifs,
            input,
            _observe: observe,
            _enter: enter,
        }
    }

    fn snapshot(state: &Entity<UiState>, cx: &App) -> Snapshot {
        let chat = &state.read(cx).chat;
        Snapshot {
            filter: chat.filter(),
            len: chat.visible_len(),
            evicted: chat.evicted_visible(),
        }
    }

    /// Pone el número de filas del scroller al día con el modelo.
    fn sync(&mut self, cx: &mut Context<Self>) {
        let now = Self::snapshot(&self.state, cx);
        let plan = plan_sync(self.synced, now);
        self.synced = now;
        let fresh = match plan {
            Plan::Keep => 0,
            Plan::Reset(len) => len,
            Plan::Edit { append, .. } => append,
        };
        request_images(&self.state, &self.bridge, fresh, cx);
        match plan {
            Plan::Keep => {}
            Plan::Reset(len) => self
                .scroller
                .update(cx, |scroller, cx| scroller.reset(len, cx)),
            Plan::Edit { drop_front, append } => self.scroller.update(cx, |scroller, cx| {
                if drop_front > 0 {
                    scroller.splice(0..drop_front, 0, cx);
                }
                if append > 0 {
                    scroller.append(append, cx);
                }
            }),
        }
        // Una fila que recibe su GIF crece: hay que volver a medirla.
        let gifs = self.state.read(cx).chat.gif_count();
        if gifs != self.gifs {
            self.gifs = gifs;
            self.scroller
                .update(cx, |scroller, cx| scroller.remeasure(cx));
        }
    }

    /// Envía lo escrito a las plataformas conectadas del filtro y vacía el campo. Lo que salga mal se avisa con un aviso:
    /// el resultado de cada plataforma llega después al modelo, que deja el suyo.
    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.input.read(cx).value();
        if text.trim().is_empty() {
            return;
        }
        let filter = self.state.read(cx).chat.filter();
        let targets = connected_targets(self.state.read(cx), filter);
        if targets.is_empty() {
            push_toast(&self.state, Toast::ChatNoPlatform, cx);
            return;
        }
        if let Err(error) = self.bridge.send_chat(targets, text.to_string()) {
            let error = error.to_string();
            push_toast(&self.state, Toast::ChatSendFailed { error }, cx);
            return;
        }
        self.input
            .update(cx, |input, cx| input.set_value("", window, cx));
        cx.notify();
    }

    /// Franja de arriba de la lista: a quién se envía y el botón que muestra u oculta el panel
    /// lateral. El contador de mensajes está en la barra de estado.
    fn toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (muted, border) = (theme.muted_foreground, theme.border);
        let target = target_label(self.state.read(cx).chat.filter());
        h_flex()
            .h(px(HEADER_HEIGHT))
            .flex_none()
            .px_3()
            .gap_2()
            .justify_between()
            .border_b_1()
            .border_color(border)
            .child(
                div()
                    .min_w(px(0.0))
                    .truncate()
                    .text_sm()
                    .text_color(muted)
                    .child(SharedString::from(target)),
            )
            .when(!self.popped, |this| {
                this.child(pressable(
                    "press-chat-popout",
                    Button::new("chat-popout")
                        .ghost()
                        .small()
                        .ml_auto()
                        .icon(IconName::ExternalLink)
                        .label(t!("chat-popout"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            popout::open(this.state.clone(), this.bridge.clone(), cx);
                        })),
                ))
            })
            .when(!self.popped, |this| {
                this.child(pressable(
                    "press-chat-panel",
                    Button::new("chat-panel")
                        .ghost()
                        .small()
                        .icon(if self.panel_open {
                            IconName::PanelRightClose
                        } else {
                            IconName::PanelRightOpen
                        })
                        .label(t!("chat-panel-open"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.panel_open = !this.panel_open;
                            // Al cambiar el ancho de la lista cambia el alto de las filas.
                            this.scroller
                                .update(cx, |scroller, cx| scroller.remeasure(cx));
                            cx.notify();
                        })),
                ))
            })
    }

    fn composer(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let border = theme.border;
        let current = self.state.read(cx).chat.filter();
        let state = self.state.clone();
        let can_send = !connected_targets(self.state.read(cx), current).is_empty();
        v_flex()
            .p_3()
            .gap_1()
            .border_t_1()
            .border_color(border)
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(div().flex_1().child(Input::new(&self.input)))
                    .child(pressable(
                        "press-send",
                        DropdownButton::new("send")
                            .button(
                                Button::new("send-now")
                                    .icon(IconName::ArrowRight)
                                    .label(t!("chat-send"))
                                    .disabled(!can_send)
                                    .on_click(
                                        cx.listener(|this, _, window, cx| this.send(window, cx)),
                                    ),
                            )
                            .primary()
                            .menu_accessibility_label(t!("chat-choose-platform"))
                            .dropdown_menu(move |menu, _, _| {
                                send_choices()
                                    .into_iter()
                                    .fold(menu, |menu, (label, filter)| {
                                        let state = state.clone();
                                        menu.item(
                                            PopupMenuItem::new(label)
                                                .checked(current == filter)
                                                .on_click(move |_, _, cx| {
                                                    state.update(cx, |state, cx| {
                                                        state.chat.set_filter(filter);
                                                        cx.notify();
                                                    });
                                                }),
                                        )
                                    })
                            }),
                    )),
            )
    }
}

impl Render for ChatView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.clone();
        let moderation = Moderation {
            state: self.state.clone(),
            bridge: self.bridge.clone(),
        };
        let (border, muted) = (cx.theme().border, cx.theme().muted_foreground);
        let empty = self.state.read(cx).chat.visible_at(0).is_none();
        let popped = self.popped;
        let feed = MessageScroller::new(
            "chat-feed",
            self.scroller.clone(),
            move |index, window, cx| {
                let compact = is_compact(popped, f32::from(window.viewport_size().width));
                let model = state.read(cx);
                match model.chat.visible_at(index) {
                    Some(line) => {
                        let prev = index.checked_sub(1).and_then(|i| model.chat.visible_at(i));
                        let next = model.chat.visible_at(index + 1);
                        let group = GroupPos {
                            continues_prev: prev.is_some_and(|p| same_message_group(p, line)),
                            continues_next: next.is_some_and(|n| same_message_group(line, n)),
                        };
                        chat_row(
                            index,
                            line,
                            RowLayout { group, compact },
                            &model.images,
                            &model.avatars,
                            &moderation,
                            cx,
                        )
                        .into_any_element()
                    }
                    None => div().into_any_element(),
                }
            },
        )
        .with_row_style(StyleRefinement::default().pb_0())
        .with_jump_button_label(t!("chat-jump-to-latest"));
        let chat = v_flex()
            .flex_1()
            .h_full()
            .min_w(px(0.0))
            .child(self.toolbar(cx))
            .child(div().flex_1().min_h(px(0.0)).min_w(px(0.0)).map(|area| {
                if empty {
                    area.flex()
                        .items_center()
                        .justify_center()
                        .overflow_hidden()
                        .px_4()
                        .text_color(muted)
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.0))
                                .text_center()
                                .child(t!("chat-empty")),
                        )
                } else {
                    area.child(feed)
                }
            }))
            .child(self.composer(cx));
        h_flex()
            .size_full()
            .items_stretch()
            .child(chat)
            .when(self.panel_open, |this| {
                this.child(
                    div()
                        .w(px(PANEL_WIDTH))
                        .flex_none()
                        .h_full()
                        .border_l_1()
                        .border_color(border)
                        .child(self.panel.clone()),
                )
            })
    }
}

/// La ventana aparte del chat: la misma conversación y el mismo campo de envío que en la principal.
pub(crate) mod popout {
    use super::*;

    const WIDTH: f32 = 420.0;
    const HEIGHT: f32 = 640.0;
    const MIN_WIDTH: f32 = 280.0;
    const MIN_HEIGHT: f32 = 360.0;

    struct Open(AnyWindowHandle);

    impl Global for Open {}

    struct ChatWindow {
        chat: Entity<ChatView>,
        middle_scroll: Entity<MiddleScroll>,
    }

    impl Render for ChatWindow {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .size_full()
                .bg(cx.theme().background)
                .text_color(cx.theme().foreground)
                .child(self.chat.clone())
                .child(self.middle_scroll.clone())
        }
    }

    /// Abre la ventana o, si ya está abierta, la trae al frente.
    pub(super) fn open(state: Entity<UiState>, bridge: Rc<EngineBridge>, cx: &mut App) {
        if let Some(handle) = cx.try_global::<Open>().map(|open| open.0)
            && handle
                .update(cx, |_, window, _| window.activate_window())
                .is_ok()
        {
            return;
        }
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(WIDTH), px(HEIGHT)),
                cx,
            ))),
            window_min_size: Some(size(px(MIN_WIDTH), px(MIN_HEIGHT))),
            titlebar: Some(TitlebarOptions {
                title: Some(SharedString::from(t!("chat-popout-title"))),
                ..TitlebarOptions::default()
            }),
            ..WindowOptions::default()
        };
        let task = gpui_kit::open_window(options, cx, move |window, cx| {
            let chat = cx.new(|cx| {
                let mut view = ChatView::new(state, bridge, window, cx);
                view.popped = true;
                view.panel_open = false;
                view
            });
            let middle_scroll = cx.new(|_| MiddleScroll::default());
            cx.new(|_| ChatWindow {
                chat,
                middle_scroll,
            })
        });
        cx.spawn(async move |cx| match task.await {
            Ok((handle, _)) => cx.update(|cx| cx.set_global(Open(handle))),
            Err(error) => log::warn!("chat: no se pudo abrir la ventana aparte: {error}"),
        })
        .detach();
    }

    /// Cierra la ventana aparte; al salir, si no, SYON seguiría abierto solo con ella.
    pub(crate) fn close(cx: &mut App) {
        if let Some(handle) = cx.try_global::<Open>().map(|open| open.0) {
            // Si ya estaba cerrada no hay nada que hacer.
            let _ = handle.update(cx, |_, window, _| window.remove_window());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use syon_domain::MessageId;

    #[test]
    fn solo_la_ventana_aparte_estrecha_se_compacta() {
        assert!(is_compact(true, 420.0));
        assert!(!is_compact(true, COMPACT_WIDTH));
        assert!(!is_compact(false, 420.0));
    }

    fn snap(filter: ChatFilter, len: usize, evicted: u64) -> Snapshot {
        Snapshot {
            filter,
            len,
            evicted,
        }
    }

    fn sample_line(platform: Platform, author: &str, unix_ms: i64) -> ChatLine {
        ChatLine {
            platform,
            id: MessageId::new("msg-1"),
            author_id: Some(format!("id-{author}")),
            author: author.to_owned(),
            color: None,
            roles: ChatRoles::default(),
            text: "hola".to_owned(),
            emotes: Vec::new(),
            received_at: syon_domain::Timestamp::from_unix_ms(unix_ms),
            is_self: Some(false),
            deleted: false,
            gif: None,
        }
    }

    #[test]
    fn mensajes_seguidos_del_mismo_autor_y_plataforma_se_agrupan() {
        let first = sample_line(Platform::Twitch, "soyelandro", 1_000);
        let second = sample_line(Platform::Twitch, "soyelandro", 30_000);
        let late = sample_line(Platform::Twitch, "soyelandro", 1_000 + GROUP_WINDOW_MS + 1);
        let other_platform = sample_line(Platform::Kick, "soyelandro", 30_000);
        let other_author = sample_line(Platform::Twitch, "UnAndroFake", 30_000);

        assert!(same_message_group(&first, &second));
        assert!(!same_message_group(&first, &late));
        assert!(!same_message_group(&first, &other_platform));
        assert!(!same_message_group(&first, &other_author));
    }

    #[test]
    fn las_opciones_de_envio_cubren_ambas_y_cada_plataforma() {
        let choices = send_choices();
        assert_eq!(choices[0].1, ChatFilter::All);
        assert_eq!(send_targets(choices[0].1), PLATFORMS.to_vec());
        assert_eq!(send_targets(choices[1].1), vec![Platform::Kick]);
        assert_eq!(send_targets(choices[2].1), vec![Platform::Twitch]);
    }

    #[test]
    fn el_color_del_autor_solo_acepta_rrggbb() {
        assert_eq!(parse_hex_color("#ff8000"), Some(0xff8000));
        assert_eq!(parse_hex_color("#FF8000"), Some(0xff8000));
        for bad in ["ff8000", "#ff80", "#ff80000", "#gg0000", "", "#"] {
            assert_eq!(parse_hex_color(bad), None, "{bad}");
        }
    }

    #[test]
    fn se_envia_a_la_plataforma_del_filtro_o_a_todas() {
        assert_eq!(
            send_targets(ChatFilter::All),
            vec![Platform::Kick, Platform::Twitch]
        );
        assert_eq!(
            send_targets(ChatFilter::Only(Platform::Twitch)),
            vec![Platform::Twitch]
        );
        assert_eq!(
            target_label(ChatFilter::Only(Platform::Kick)),
            "Enviar a: Kick"
        );
    }

    #[test]
    fn los_roles_salen_de_mayor_a_menor_peso() {
        assert!(role_badges(ChatRoles::default()).is_empty());
        let roles = ChatRoles {
            broadcaster: false,
            moderator: true,
            vip: false,
            subscriber: true,
        };
        let labels: Vec<_> = role_badges(roles)
            .into_iter()
            .map(|badge| badge.label)
            .collect();
        assert_eq!(labels, ["Moderador", "Suscriptor"]);
    }

    #[test]
    fn la_hora_sale_como_hh_mm_en_la_zona_dada() {
        assert_eq!(clock(0, &TimeZone::UTC), "00:00");
        // 2023-11-14 22:13:20 UTC.
        assert_eq!(clock(1_700_000_000_000, &TimeZone::UTC), "22:13");
        assert_eq!(clock(i64::MAX, &TimeZone::UTC), "");
    }

    fn emote(id: &str, text: &str, start: usize, end: usize) -> ChatEmote {
        ChatEmote {
            id: id.to_owned(),
            text: text.to_owned(),
            start,
            end,
        }
    }

    #[test]
    fn las_imagenes_a_pedir_son_las_de_los_emotes_validos() {
        let emotes = [
            emote("25", "Kappa", 0, 5),
            emote("../x", "malo", 6, 10),
            emote("37226", "KEKW", 11, 15),
        ];
        let images = emote_images(Platform::Twitch, &emotes);
        let ids: Vec<&str> = images.iter().map(EmoteImage::id).collect();
        assert_eq!(ids, ["25", "37226"]);
        assert!(
            images
                .iter()
                .all(|image| image.platform() == Platform::Twitch)
        );
        assert!(emote_images(Platform::Kick, &[]).is_empty());
    }

    #[test]
    fn un_mensaje_sin_emotes_se_dibuja_de_una_pieza() {
        assert_eq!(body_segments("hola a todos", &[]), None);
        // Un rango roto no cuenta como emote: sigue siendo solo texto.
        assert_eq!(body_segments("hola", &[emote("25", "Kappa", 2, 99)]), None);
    }

    #[test]
    fn un_mensaje_con_emotes_se_parte_en_trozos() {
        let segments =
            body_segments("Kappa hola", &[emote("25", "Kappa", 0, 5)]).expect("lleva un emote");
        assert_eq!(
            segments,
            [
                ChatSegment::Emote {
                    id: "25".to_owned(),
                    name: "Kappa".to_owned()
                },
                ChatSegment::Text(" hola".to_owned())
            ]
        );
    }

    #[test]
    fn sin_cambios_el_scroller_se_queda_como_esta() {
        let before = snap(ChatFilter::All, 10, 0);
        assert_eq!(plan_sync(before, before), Plan::Keep);
    }

    #[test]
    fn los_mensajes_nuevos_se_anaden_por_abajo() {
        let plan = plan_sync(snap(ChatFilter::All, 10, 0), snap(ChatFilter::All, 13, 0));
        assert_eq!(
            plan,
            Plan::Edit {
                drop_front: 0,
                append: 3
            }
        );
    }

    #[test]
    fn en_el_tope_entra_uno_y_sale_otro_por_arriba() {
        let plan = plan_sync(snap(ChatFilter::All, 5, 7), snap(ChatFilter::All, 5, 8));
        assert_eq!(
            plan,
            Plan::Edit {
                drop_front: 1,
                append: 1
            }
        );
    }

    #[test]
    fn cambiar_el_filtro_reinicia_la_lista() {
        let plan = plan_sync(
            snap(ChatFilter::All, 10, 0),
            snap(ChatFilter::Only(Platform::Kick), 4, 0),
        );
        assert_eq!(plan, Plan::Reset(4));
    }

    #[test]
    fn una_cuenta_que_no_cuadra_reinicia_en_vez_de_desalinear_la_lista() {
        // Salen más filas de las que había.
        assert_eq!(
            plan_sync(snap(ChatFilter::All, 2, 0), snap(ChatFilter::All, 5, 9)),
            Plan::Reset(5)
        );
        // Quedan menos filas de las que deberían.
        assert_eq!(
            plan_sync(snap(ChatFilter::All, 10, 0), snap(ChatFilter::All, 8, 0)),
            Plan::Reset(8)
        );
    }
}
