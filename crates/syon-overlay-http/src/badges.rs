//! Insignias de rol y marcas de plataforma que usa el overlay de chat (`assets/badges`).

/// Tipo de contenido y bytes de la insignia `file`.
pub(crate) fn lookup(file: &str) -> Option<(&'static str, &'static [u8])> {
    Some(match file {
        "twitch_mod.png" => (
            "image/png",
            include_bytes!("../../../assets/badges/twitch_mod.png"),
        ),
        "twitch_vip.png" => (
            "image/png",
            include_bytes!("../../../assets/badges/twitch_vip.png"),
        ),
        "twitch_icon.png" => (
            "image/png",
            include_bytes!("../../../assets/badges/twitch_icon.png"),
        ),
        "kick_mod.svg" => (
            "image/svg+xml",
            include_bytes!("../../../assets/badges/kick_mod.svg"),
        ),
        "kick_vip.svg" => (
            "image/svg+xml",
            include_bytes!("../../../assets/badges/kick_vip.svg"),
        ),
        "kick_icon.png" => (
            "image/png",
            include_bytes!("../../../assets/badges/kick_icon.png"),
        ),
        "youtube_owner.svg" => (
            "image/svg+xml",
            include_bytes!("../../../assets/badges/youtube_owner.svg"),
        ),
        "youtube_mod.svg" => (
            "image/svg+xml",
            include_bytes!("../../../assets/badges/youtube_mod.svg"),
        ),
        "youtube_member.svg" => (
            "image/svg+xml",
            include_bytes!("../../../assets/badges/youtube_member.svg"),
        ),
        "youtube_icon.svg" => (
            "image/svg+xml",
            include_bytes!("../../../assets/badges/youtube_icon.svg"),
        ),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::lookup;

    #[test]
    fn todas_las_insignias_que_pide_el_chat_existen() {
        let chat = include_str!("pages/chat.js");
        let asked: Vec<&str> = chat
            .split('\'')
            .filter(|part| part.ends_with(".png") || part.ends_with(".svg"))
            .collect();
        assert!(!asked.is_empty());
        for file in asked {
            assert!(lookup(file).is_some(), "falta {file}");
        }
    }
}
