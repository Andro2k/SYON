//! Página que ve el navegador al volver del inicio de sesión. Es la misma para todas las
//! plataformas: solo cambian el icono, el color y los textos.

use syon_domain::Platform;

const TEMPLATE: &str = include_str!("auth_page.html");
const KICK_ICON: &str = r#"<svg width="30" height="30" fill="currentColor" aria-hidden="true" role="img" viewBox="0 0 24 24" xmlns="http://www.w3.org/2000/svg"><path d="M1.333 0h8v5.333H12V2.667h2.667V0h8v8H20v2.667h-2.667v2.666H20V16h2.667v8h-8v-2.667H12v-2.666H9.333V24h-8Z"/></svg>"#;
const TWITCH_ICON: &str = r#"<svg width="30" height="30" fill="currentColor" aria-hidden="true" role="img" viewBox="0 0 24 24" xmlns="http://www.w3.org/2000/svg"><path d="M11.571 4.714h1.715v5.143H11.57zm4.715 0H18v5.143h-1.714zM6 0L1.714 4.286v15.428h5.143V24l4.286-4.286h3.428L22.286 12V0zm14.571 11.143l-3.428 3.428h-3.429l-3 3v-3H6.857V1.714h13.714Z"/></svg>"#;

/// Momento del inicio de sesión que muestra la página.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthPage {
    /// La plataforma concedió la autorización; SYON aún tiene que canjear el código.
    Received,
    /// Se está leyendo el canal desde el navegador.
    SyncingChannel,
    /// La autorización se rechazó o la respuesta no es válida.
    Rejected,
}

/// Compone la página. `script` es HTML propio del adaptador que se añade al final; no debe
/// contener datos de terceros, porque se inserta sin escapar.
pub fn auth_page(platform: Platform, page: AuthPage, script: &str) -> String {
    let (name, color, icon) = match platform {
        Platform::Kick => ("Kick", "#53FC18", KICK_ICON),
        Platform::Twitch => ("Twitch", "#A970FF", TWITCH_ICON),
        // YouTube no inicia sesión (ADR-0060): no llega a usarse.
        Platform::YouTube => ("YouTube", "#FF0033", ""),
    };
    let (title, detail, status, note) = match page {
        AuthPage::Received => (
            "Autorización completada",
            "Ya puedes volver a SYON, que termina de conectar tu cuenta.",
            "Autorizada",
            "Puedes cerrar esta pestaña",
        ),
        AuthPage::SyncingChannel => (
            "Configurando el canal",
            "Espera un momento mientras terminamos.",
            "En proceso",
            "No cierres esta pestaña",
        ),
        AuthPage::Rejected => (
            "No se pudo conectar",
            "Vuelve a SYON e inténtalo de nuevo.",
            "Sin conectar",
            "Puedes cerrar esta pestaña",
        ),
    };
    TEMPLATE
        .replace("{{COLOR}}", color)
        .replace("{{ICON}}", icon)
        .replace("{{PLATFORM}}", name)
        .replace("{{TITLE}}", title)
        .replace("{{DETAIL}}", detail)
        .replace("{{STATUS}}", status)
        .replace("{{NOTE}}", note)
        .replace("{{SCRIPT}}", script)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_quedan_marcadores_sin_sustituir() {
        for platform in [Platform::Kick, Platform::Twitch] {
            for page in [
                AuthPage::Received,
                AuthPage::SyncingChannel,
                AuthPage::Rejected,
            ] {
                assert!(!auth_page(platform, page, "").contains("{{"));
            }
        }
    }

    #[test]
    fn cada_plataforma_muestra_su_nombre() {
        assert!(auth_page(Platform::Kick, AuthPage::Received, "").contains(">Kick</dd>"));
        assert!(auth_page(Platform::Twitch, AuthPage::Received, "").contains(">Twitch</dd>"));
    }
}
