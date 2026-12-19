//! Lo que la pantalla de Temporizadores decide sin dibujar nada: partir el texto de los mensajes, leer los números,
//! armar la lista nueva y explicar un error. Es lógica pura, sin GPUI, para poder probarla; las reglas de qué es un
//! temporizador válido están en `syon_app`.

use std::time::Duration;
use syon_app::{ChatTimer, TimerError};

/// Un mensaje por línea; se recortan los espacios y se ignoran las líneas vacías.
pub(crate) fn split_messages(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Un número entero sin signo escrito en un campo; `None` si está vacío o no lo es.
pub(crate) fn parse_number(text: &str) -> Option<u32> {
    text.trim().parse().ok()
}

/// La lista con `timer` en lugar del de la posición `index`, o al final si no hay posición (o ya no existe).
pub(crate) fn replace_or_push(
    mut timers: Vec<ChatTimer>,
    index: Option<usize>,
    timer: ChatTimer,
) -> Vec<ChatTimer> {
    match index.and_then(|index| timers.get_mut(index)) {
        Some(slot) => *slot = timer,
        None => timers.push(timer),
    }
    timers
}

/// Minutos y segundos que faltan, redondeando hacia arriba el segundo suelto para no mostrar «0 s» antes de tiempo.
pub(crate) fn countdown(remaining: Duration) -> (u64, u64) {
    let seconds = remaining.as_secs() + u64::from(remaining.subsec_nanos() > 0);
    (seconds / 60, seconds % 60)
}

/// El motivo de un error de `validate_timers`, con el nombre del temporizador cuando lo hay.
pub(crate) fn describe((name, error): (String, TimerError)) -> String {
    if name.is_empty() {
        error.to_string()
    } else {
        format!("«{}»: {error}", name.trim())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn timer(name: &str) -> ChatTimer {
        ChatTimer::new(name)
    }

    #[test]
    fn parte_los_mensajes_por_linea_sin_vacios_ni_espacios() {
        assert_eq!(
            split_messages("  uno \n\n   \r\ndos\r\n"),
            ["uno".to_owned(), "dos".to_owned()]
        );
        assert!(split_messages(" \n ").is_empty());
    }

    #[test]
    fn lee_solo_enteros_sin_signo() {
        assert_eq!(parse_number(" 15 "), Some(15));
        for text in ["", "abc", "-3", "1.5", "99999999999"] {
            assert_eq!(parse_number(text), None, "{text}");
        }
    }

    #[test]
    fn reemplaza_en_su_posicion_o_agrega_al_final() {
        let list = vec![timer("a"), timer("b")];
        let replaced = replace_or_push(list.clone(), Some(1), timer("nuevo"));
        assert_eq!(names(&replaced), ["a", "nuevo"]);
        let added = replace_or_push(list.clone(), None, timer("c"));
        assert_eq!(names(&added), ["a", "b", "c"]);
        // Si la lista cambió y la posición ya no existe, no se pierde lo escrito.
        let stale = replace_or_push(list, Some(7), timer("c"));
        assert_eq!(names(&stale), ["a", "b", "c"]);
    }

    fn names(list: &[ChatTimer]) -> Vec<&str> {
        list.iter().map(|timer| timer.name.as_str()).collect()
    }

    #[test]
    fn la_cuenta_atras_sube_el_segundo_suelto() {
        assert_eq!(countdown(Duration::from_secs(125)), (2, 5));
        assert_eq!(countdown(Duration::from_millis(59_001)), (1, 0));
        assert_eq!(countdown(Duration::ZERO), (0, 0));
    }

    #[test]
    fn el_error_lleva_el_nombre_si_lo_hay() {
        assert_eq!(
            describe(("redes ".into(), TimerError::NoMessages)),
            "«redes»: necesita al menos un mensaje"
        );
        assert_eq!(
            describe((String::new(), TimerError::TooManyTimers { max: 10 })),
            "admite como máximo 10 temporizadores"
        );
    }
}
