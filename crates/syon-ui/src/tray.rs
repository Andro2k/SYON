//! Icono en la bandeja del sistema (los «iconos ocultos» de Windows), con «Abrir» y «Salir» (ADR-0053).
//! Solo existe en Windows: en los demás sistemas no se crea nada.

/// Lo que la persona pidió desde la bandeja.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) enum TrayAction {
    Open,
    Quit,
}

#[cfg(windows)]
pub(crate) use windows_tray::Tray;

#[cfg(windows)]
mod windows_tray {
    use super::TrayAction;
    use tray_icon::{
        Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
        menu::{Menu, MenuEvent, MenuItem},
    };

    /// Recurso del ejecutable que incrusta `syon.rc` (ADR-0038).
    const ICON_RESOURCE: u16 = 1;

    /// El icono desaparece de la bandeja al soltar este valor.
    pub(crate) struct Tray {
        _icon: TrayIcon,
        open: MenuItem,
        quit: MenuItem,
    }

    impl Tray {
        pub(crate) fn new(
            tooltip: &str,
            open_label: &str,
            quit_label: &str,
        ) -> Result<Option<Self>, String> {
            let open = MenuItem::new(open_label, true, None);
            let quit = MenuItem::new(quit_label, true, None);
            let menu = Menu::new();
            menu.append_items(&[&open, &quit])
                .map_err(|error| error.to_string())?;
            let icon =
                Icon::from_resource(ICON_RESOURCE, None).map_err(|error| error.to_string())?;
            let icon = TrayIconBuilder::new()
                .with_icon(icon)
                .with_tooltip(tooltip)
                .with_menu(Box::new(menu))
                .with_menu_on_left_click(false)
                .build()
                .map_err(|error| error.to_string())?;
            Ok(Some(Self {
                _icon: icon,
                open,
                quit,
            }))
        }

        /// La siguiente petición pendiente, sin esperar.
        pub(crate) fn poll(&self) -> Option<TrayAction> {
            while let Ok(event) = MenuEvent::receiver().try_recv() {
                if event.id == *self.open.id() {
                    return Some(TrayAction::Open);
                }
                if event.id == *self.quit.id() {
                    return Some(TrayAction::Quit);
                }
            }
            while let Ok(event) = TrayIconEvent::receiver().try_recv() {
                if let TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } = event
                {
                    return Some(TrayAction::Open);
                }
            }
            None
        }
    }
}

#[cfg(not(windows))]
pub(crate) struct Tray;

#[cfg(not(windows))]
impl Tray {
    pub(crate) fn new(_: &str, _: &str, _: &str) -> Result<Option<Self>, String> {
        Ok(None)
    }

    pub(crate) fn poll(&self) -> Option<TrayAction> {
        None
    }
}
