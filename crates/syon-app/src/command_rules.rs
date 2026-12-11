//! Reglas que debe cumplir un comando de chat. Las usan el lector de `settings.toml`, el engine antes de guardar y la
//! interfaz mientras se edita, para que no diverjan.

use std::collections::HashSet;

/// Espera máxima de un comando, en segundos.
pub const MAX_COMMAND_COOLDOWN_SECONDS: u64 = 3600;

/// Comprueba nombre, alias y respuesta de un comando. `seen` acumula, en minúsculas, los nombres y alias de los
/// comandos ya comprobados para rechazar repetidos. El error explica el problema en español.
pub fn check_command(
    prefix: &str,
    name: &str,
    aliases: &[String],
    response: &str,
    seen: &mut HashSet<String>,
) -> Result<(), String> {
    if name.trim().is_empty() || name.chars().count() > 64 {
        return Err("chat.commands.name: no puede estar vacío ni superar 64 caracteres".into());
    }
    if response.trim().is_empty() || response.chars().count() > 500 {
        return Err(format!(
            "chat.commands.{name}: respuesta vacía o demasiado larga"
        ));
    }
    for candidate in std::iter::once(name).chain(aliases.iter().map(String::as_str)) {
        if candidate.trim().is_empty() || candidate.chars().count() > 64 {
            return Err("chat.commands.aliases: nombre vacío o demasiado largo".into());
        }
        if candidate.chars().any(char::is_whitespace) || candidate.starts_with(prefix) {
            return Err(format!(
                "chat.commands: {candidate:?} no puede tener espacios ni empezar por el prefijo {prefix:?}: nunca se activaría"
            ));
        }
        if !seen.insert(candidate.to_lowercase()) {
            return Err(format!(
                "chat.commands: nombre o alias duplicado: {candidate}"
            ));
        }
    }
    Ok(())
}

/// Aplica [`check_command`] a la lista completa.
pub fn check_commands(prefix: &str, commands: &[crate::ChatCommand]) -> Result<(), String> {
    let mut seen = HashSet::new();
    commands.iter().try_for_each(|command| {
        if command.cooldown_seconds > MAX_COMMAND_COOLDOWN_SECONDS {
            return Err(format!(
                "chat.commands.{}.cooldown_seconds: no puede superar {MAX_COMMAND_COOLDOWN_SECONDS}",
                command.name
            ));
        }
        if command
            .pattern
            .as_ref()
            .is_some_and(|pattern| pattern.trim().is_empty() || pattern.chars().count() > 500)
        {
            return Err(format!(
                "chat.commands.{}.pattern: vacío o demasiado largo",
                command.name
            ));
        }
        check_command(
            prefix,
            &command.name,
            &command.aliases,
            &command.response,
            &mut seen,
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rechaza_nombres_repetidos_sin_distinguir_mayusculas() {
        let mut seen = HashSet::new();
        assert!(check_command("!", "redes", &[], "hola", &mut seen).is_ok());
        assert!(check_command("!", "Redes", &[], "hola", &mut seen).is_err());
    }

    #[test]
    fn rechaza_espacios_prefijo_y_respuesta_vacia() {
        for (name, response) in [("a b", "x"), ("!a", "x"), ("a", " ")] {
            assert!(check_command("!", name, &[], response, &mut HashSet::new()).is_err());
        }
    }
}
