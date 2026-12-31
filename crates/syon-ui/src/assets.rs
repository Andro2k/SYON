//! Origen de recursos de la ventana: los iconos que trae GPUI Kit más los que SYON añade.
//!
//! GPUI Kit incrusta por defecto 101 iconos. Aquí se suman el de mensajes (de su catálogo, por nombre) y los símbolos de
//! Kick y Twitch, que son archivos de `assets/icons/` (ADR-0041) incrustados al compilar, igual que el icono de SYON en SVG.

use gpui_kit::assets::{Assets, icon_assets};
use gpui_kit::{AssetSource, Result, SharedString};
use std::borrow::Cow;
use syon_domain::Platform;

// Mensajes para la barra de estado y los iconos de rol del chat (streamer, moderador, VIP y suscriptor).
// Y los de recompensas (actualizar y el tipo de medio) y el de filtrar columnas en Comandos. Y uno por cada widget del overlay. Y los de los controles de la música.
icon_assets!(
    ExtraIcons,
    [
        MessageSquare,
        Crown,
        Sword,
        Gem,
        Star,
        RefreshCw,
        Image,
        Video,
        Volume2,
        Funnel,
        Megaphone,
        Flame,
        Vote,
        Skull,
        Trophy,
        Pin,
        Users,
        Clock,
        Hourglass,
        Timer,
        Sparkles,
        Play,
        Pause,
        SkipForward,
        VolumeX,
        Webhook,
        FolderPlus,
        GripVertical,
        Activity,
        ChartPie,
        Plug,
        Terminal,
        Search,
        ListMusic,
        TrendingUp,
        ListVideo,
        X,
        Copy,
        ListPlus,
        Trash,
        Download,
        Music,
        SkipBack,
        Shuffle,
        Repeat,
        Repeat1
    ]
);

/// Ruta del icono completo de SYON (el cuadrado oscuro con la marca), el mismo de `syon-1024.png`.
pub(crate) const SYON_ICON: &str = "icons/syon.svg";
/// Ruta de la marca de SYON sola, sin fondo, para pintarla con el color del texto.
pub(crate) const SYON_MARK: &str = "icons/syon-mark.svg";
/// Ruta del símbolo de Kick.
pub(crate) const KICK_ICON: &str = "icons/kick.svg";
/// Ruta del símbolo de Twitch.
pub(crate) const TWITCH_ICON: &str = "icons/twitch.svg";
/// Ruta del símbolo de YouTube (un triángulo de reproducción propio, no su logotipo).
pub(crate) const YOUTUBE_ICON: &str = "icons/youtube.svg";

/// Nombre, icono y color de marca (`0xrrggbb`) de cada plataforma.
pub(crate) const fn brand(platform: Platform) -> (&'static str, &'static str, u32) {
    match platform {
        Platform::Kick => ("Kick", KICK_ICON, 0x0053_fc18),
        Platform::Twitch => ("Twitch", TWITCH_ICON, 0x0091_46ff),
        Platform::YouTube => ("YouTube", YOUTUBE_ICON, 0x00ff_0033),
    }
}

const SYON_SVG: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../assets/icons/syon.svg"
));
const SYON_MARK_SVG: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../assets/icons/syon-mark.svg"
));
const KICK_SVG: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../assets/icons/kick.svg"
));
const TWITCH_SVG: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../assets/icons/twitch.svg"
));
const YOUTUBE_SVG: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../assets/icons/youtube.svg"
));

/// Los recursos de la aplicación: primero los de SYON, después los de GPUI Kit.
pub(crate) struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        match path {
            SYON_ICON => Ok(Some(Cow::Borrowed(SYON_SVG))),
            SYON_MARK => Ok(Some(Cow::Borrowed(SYON_MARK_SVG))),
            KICK_ICON => Ok(Some(Cow::Borrowed(KICK_SVG))),
            TWITCH_ICON => Ok(Some(Cow::Borrowed(TWITCH_SVG))),
            YOUTUBE_ICON => Ok(Some(Cow::Borrowed(YOUTUBE_SVG))),
            _ => match ExtraIcons.load(path)? {
                Some(bytes) => Ok(Some(bytes)),
                None => Assets.load(path),
            },
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut paths = Assets.list(path)?;
        paths.extend(ExtraIcons.list(path)?);
        paths.extend(
            [SYON_ICON, SYON_MARK, KICK_ICON, TWITCH_ICON, YOUTUBE_ICON]
                .into_iter()
                .filter(|icon| icon.starts_with(path))
                .map(SharedString::from),
        );
        paths.sort();
        paths.dedup();
        Ok(paths)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn carga_los_iconos_propios_los_extra_y_los_de_gpui_kit() {
        for path in [
            SYON_ICON,
            SYON_MARK,
            KICK_ICON,
            TWITCH_ICON,
            "icons/message-square.svg",
            "icons/check.svg",
            "icons/list-plus.svg",
            "icons/trash.svg",
            "icons/download.svg",
            "icons/music.svg",
        ] {
            let bytes = AppAssets.load(path).expect("la carga no falla");
            assert!(bytes.is_some_and(|bytes| !bytes.is_empty()), "{path}");
        }
    }

    #[test]
    fn la_lista_incluye_los_iconos_propios_sin_repetir() {
        let list = AppAssets.list("icons/").expect("la lista no falla");
        assert!(list.iter().any(|path| &**path == KICK_ICON));
        assert!(list.iter().any(|path| &**path == TWITCH_ICON));
        let mut sorted = list.clone();
        sorted.dedup();
        assert_eq!(sorted.len(), list.len());
    }
}
