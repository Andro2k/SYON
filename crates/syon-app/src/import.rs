//! Importar la configuración de otra aplicación ([diseño 030](../../../docs/designs/030-importar-configuracion-de-minikick.md)).
//!
//! Aquí solo hay datos y reglas puras: qué trae un respaldo ya interpretado ([`ImportPlan`]) y cómo se fusiona con lo
//! que el usuario ya tiene ([`apply_import`]). Leer el archivo es trabajo del adaptador y guardar el resultado, del
//! engine. La vista previa y la aplicación usan la misma función, así que no pueden contar cosas distintas.

use crate::{
    BuiltinCommand, BuiltinRule, ChatCommand, ChatTimer, MAX_TIMERS, MinimumChatRole, RewardBook,
    RewardMapping, Settings, check_commands, command_names::builtin_name, resolve_command_names,
};

/// Qué se puede importar. Cada categoría tiene su casilla en la vista previa.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ImportCategory {
    /// Asociaciones recompensa → medio.
    Rewards,
    /// Comandos propios del usuario.
    Commands,
    /// Cambios sobre los comandos que trae SYON.
    Builtins,
    /// Mensajes periódicos del chat.
    Timers,
}

impl ImportCategory {
    /// Todas las categorías, en el orden en que se muestran.
    pub const ALL: [Self; 4] = [Self::Rewards, Self::Commands, Self::Builtins, Self::Timers];

    /// Nombre estable, para claves de texto y registros.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Rewards => "rewards",
            Self::Commands => "commands",
            Self::Builtins => "builtins",
            Self::Timers => "timers",
        }
    }
}

/// Por qué un elemento del respaldo no entra en el plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportIssueKind {
    /// SYON no tiene nada equivalente.
    NoEquivalent,
    /// La expresión regular no compila con el motor de SYON (por ejemplo, usa *look-around*).
    InvalidPattern(String),
    /// Los datos no valen; el texto explica qué falla.
    Invalid(String),
    /// Repite la clave de otro elemento del mismo respaldo, que es el que se conserva.
    Repeated,
}

/// Un elemento del respaldo que se dejó fuera del plan, con su motivo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportIssue {
    /// Categoría a la que pertenecía.
    pub category: ImportCategory,
    /// Cómo lo nombra el respaldo (título de la recompensa, comando…).
    pub item: String,
    /// Por qué no entra.
    pub kind: ImportIssueKind,
}

/// Bloques enteros del respaldo que SYON no importa.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeftOutKind {
    /// Ajustes (voz, música, chat del overlay…): cada usuario los configura a su gusto.
    Settings,
    /// Widgets: igual que los ajustes.
    Widgets,
    /// Listas de reproducción: igual que los ajustes.
    Playlists,
    /// Alertas de seguimiento: SYON no lleva overlays de ese tipo.
    Alerts,
    /// Filtros de spam con castigo: SYON no tiene equivalente.
    SpamFilters,
    /// Programación de título y categoría: SYON no tiene equivalente.
    Schedules,
    /// Destinos de webhooks: sus URL van cifradas con la cuenta de Windows que exportó el respaldo.
    Webhooks,
}

/// Cuántos elementos de un bloque se dejaron fuera.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LeftOut {
    /// Qué bloque es.
    pub kind: LeftOutKind,
    /// Cuántos elementos traía.
    pub count: usize,
}

/// Lo que trae un respaldo, ya traducido a los tipos de SYON y validado, sin haber tocado nada del usuario.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ImportPlan {
    /// Versión de la aplicación que hizo el respaldo, si la declara.
    pub source_version: Option<String>,
    /// Asociaciones de recompensas.
    pub rewards: Vec<RewardMapping>,
    /// Comandos propios.
    pub commands: Vec<ChatCommand>,
    /// Reglas de los comandos integrados.
    pub builtins: Vec<(BuiltinCommand, BuiltinRule)>,
    /// Mensajes periódicos.
    pub timers: Vec<ChatTimer>,
    /// Elementos que no entraron, con su motivo.
    pub issues: Vec<ImportIssue>,
    /// Bloques enteros que no se importan.
    pub left_out: Vec<LeftOut>,
    /// Avisos sobre el respaldo en conjunto (versión desconocida, claves ignoradas…).
    pub warnings: Vec<String>,
}

impl ImportPlan {
    /// Cuántos elementos tiene la categoría.
    #[must_use]
    pub fn count(&self, category: ImportCategory) -> usize {
        match category {
            ImportCategory::Rewards => self.rewards.len(),
            ImportCategory::Commands => self.commands.len(),
            ImportCategory::Builtins => self.builtins.len(),
            ImportCategory::Timers => self.timers.len(),
        }
    }

    /// Recompensas cuyo archivo no existe en este equipo. Se importan igual (diseño 030, D4), pero no suenan hasta
    /// corregir la ruta.
    #[must_use]
    pub fn missing_media(&self) -> Vec<&RewardMapping> {
        self.rewards
            .iter()
            .filter(|mapping| !mapping.media().is_file())
            .collect()
    }
}

/// Qué categorías importar y cómo tratar los conflictos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImportOptions {
    /// Importar las recompensas.
    pub rewards: bool,
    /// Importar los comandos propios.
    pub commands: bool,
    /// Importar las reglas de los comandos integrados.
    pub builtins: bool,
    /// Importar los temporizadores.
    pub timers: bool,
    /// Sustituir lo que ya existe con la misma clave; sin esto se omite (diseño 030, D2).
    pub replace: bool,
}

impl Default for ImportOptions {
    fn default() -> Self {
        Self {
            rewards: true,
            commands: true,
            builtins: true,
            timers: true,
            replace: false,
        }
    }
}

impl ImportOptions {
    /// Si la categoría está marcada.
    #[must_use]
    pub fn includes(&self, category: ImportCategory) -> bool {
        match category {
            ImportCategory::Rewards => self.rewards,
            ImportCategory::Commands => self.commands,
            ImportCategory::Builtins => self.builtins,
            ImportCategory::Timers => self.timers,
        }
    }
}

/// Cuántos elementos de una categoría se añadieron, sustituyeron u omitieron.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tally {
    /// Elementos nuevos.
    pub added: usize,
    /// Elementos que sustituyeron a otro con la misma clave.
    pub replaced: usize,
    /// Elementos que no se tocaron: la clave ya existía o el resultado no valía.
    pub skipped: usize,
}

impl Tally {
    /// Si la categoría cambió algo.
    #[must_use]
    pub fn changed(&self) -> bool {
        self.added + self.replaced > 0
    }
}

/// Resultado de [`apply_import`]: lo contado por categoría y los avisos que no impidieron importar.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImportOutcome {
    /// Recompensas.
    pub rewards: Tally,
    /// Comandos propios.
    pub commands: Tally,
    /// Comandos integrados.
    pub builtins: Tally,
    /// Temporizadores.
    pub timers: Tally,
    /// Avisos: nombres que hubo que cambiar, comandos que no valían…
    pub notes: Vec<String>,
}

impl ImportOutcome {
    /// Si hay que guardar los ajustes (`settings.toml`).
    #[must_use]
    pub fn changes_settings(&self) -> bool {
        self.commands.changed() || self.builtins.changed() || self.timers.changed()
    }

    /// Si hay que guardar las recompensas.
    #[must_use]
    pub fn changes_rewards(&self) -> bool {
        self.rewards.changed()
    }
}

/// Los roles que alcanzan `minimum`, que es como SYON guarda el permiso de un comando. Es la misma traducción que
/// usa la pantalla de Comandos para mostrar el permiso de fábrica. `Everyone` es la lista vacía.
#[must_use]
pub fn roles_from_minimum(minimum: MinimumChatRole) -> Vec<MinimumChatRole> {
    use MinimumChatRole::{Broadcaster, Everyone, Moderator, Subscriber, Vip};
    match minimum {
        Everyone => Vec::new(),
        Subscriber => vec![Subscriber, Vip, Moderator],
        Vip => vec![Vip, Moderator],
        Moderator => vec![Moderator],
        Broadcaster => vec![Broadcaster],
    }
}

/// Fusiona el plan con lo que ya hay en `settings` y `book`, y dice qué hizo. Con `replace` desactivado, lo que ya
/// existe no se toca. No guarda nada: quien llama guarda lo que [`ImportOutcome::changes_settings`] y
/// [`ImportOutcome::changes_rewards`] indiquen. Para una vista previa se llama sobre copias.
pub fn apply_import(
    plan: &ImportPlan,
    options: ImportOptions,
    settings: &mut Settings,
    book: &mut RewardBook,
) -> ImportOutcome {
    let mut outcome = ImportOutcome::default();
    if options.rewards {
        outcome.rewards = merge_rewards(&plan.rewards, options.replace, book);
    }
    if options.commands {
        outcome.commands = merge_commands(
            &plan.commands,
            options.replace,
            settings,
            &mut outcome.notes,
        );
    }
    if options.builtins {
        outcome.builtins = merge_builtins(&plan.builtins, options.replace, settings);
    }
    if options.timers {
        outcome.timers = merge_timers(&plan.timers, options.replace, settings, &mut outcome.notes);
    }
    if outcome.changes_settings() {
        // Un nombre o alias importado puede chocar con un comando integrado: los integrados conservan el suyo.
        outcome.notes.extend(resolve_command_names(settings));
    }
    outcome
}

/// Lo mismo que [`apply_import`] sobre copias: cuenta lo que pasaría sin cambiar nada.
#[must_use]
pub fn preview_import(
    plan: &ImportPlan,
    options: ImportOptions,
    settings: &Settings,
    book: &RewardBook,
) -> ImportOutcome {
    apply_import(plan, options, &mut settings.clone(), &mut book.clone())
}

fn merge_rewards(plan: &[RewardMapping], replace: bool, book: &mut RewardBook) -> Tally {
    let mut tally = Tally::default();
    for mapping in plan {
        match (book.find(mapping.key()).is_some(), replace) {
            (true, false) => tally.skipped += 1,
            (true, true) => {
                book.upsert(mapping.clone());
                tally.replaced += 1;
            }
            (false, _) => {
                book.upsert(mapping.clone());
                tally.added += 1;
            }
        }
    }
    tally
}

fn merge_commands(
    plan: &[ChatCommand],
    replace: bool,
    settings: &mut Settings,
    notes: &mut Vec<String>,
) -> Tally {
    let mut tally = Tally::default();
    for command in plan {
        let clashing: Vec<usize> = settings
            .chat
            .commands
            .iter()
            .enumerate()
            .filter(|(_, existing)| shares_name(existing, command))
            .map(|(index, _)| index)
            .collect();
        if !clashing.is_empty() && !replace {
            tally.skipped += 1;
            continue;
        }
        let before = settings.chat.commands.clone();
        for index in clashing.iter().rev() {
            settings.chat.commands.remove(*index);
        }
        settings.chat.commands.push(command.clone());
        if let Err(reason) = check_commands(&settings.chat.prefix, &settings.chat.commands) {
            settings.chat.commands = before;
            tally.skipped += 1;
            notes.push(format!("comando «{}» omitido: {reason}", command.name));
            continue;
        }
        if clashing.is_empty() {
            tally.added += 1;
        } else {
            tally.replaced += 1;
        }
    }
    tally
}

fn merge_builtins(
    plan: &[(BuiltinCommand, BuiltinRule)],
    replace: bool,
    settings: &mut Settings,
) -> Tally {
    let mut tally = Tally::default();
    for (command, rule) in plan {
        let exists = settings.chat.builtins.contains_key(command);
        if exists && !replace {
            tally.skipped += 1;
            continue;
        }
        let mut rule = rule.clone();
        // El nombre propio del comando no es un alias: el respaldo lo trae como `trigger` y aquí sobra.
        if let Some(own) = builtin_name(settings, *command) {
            rule.aliases
                .retain(|alias| !alias.eq_ignore_ascii_case(&own));
        }
        settings.chat.builtins.insert(*command, rule);
        if exists {
            tally.replaced += 1;
        } else {
            tally.added += 1;
        }
    }
    tally
}

fn merge_timers(
    plan: &[ChatTimer],
    replace: bool,
    settings: &mut Settings,
    notes: &mut Vec<String>,
) -> Tally {
    let mut tally = Tally::default();
    let same =
        |a: &ChatTimer, b: &ChatTimer| a.name.trim().to_lowercase() == b.name.trim().to_lowercase();
    for timer in plan {
        let existing = settings
            .chat
            .timers
            .iter()
            .position(|other| same(other, timer));
        match (existing, replace) {
            (Some(_), false) => tally.skipped += 1,
            (Some(index), true) => {
                settings.chat.timers[index] = timer.clone();
                tally.replaced += 1;
            }
            (None, _) if settings.chat.timers.len() >= MAX_TIMERS => {
                tally.skipped += 1;
                notes.push(format!(
                    "temporizador «{}» omitido: SYON admite {MAX_TIMERS} como máximo",
                    timer.name
                ));
            }
            (None, _) => {
                settings.chat.timers.push(timer.clone());
                tally.added += 1;
            }
        }
    }
    tally
}

/// Si dos comandos comparten algún nombre o alias, sin distinguir mayúsculas.
fn shares_name(a: &ChatCommand, b: &ChatCommand) -> bool {
    let names = |command: &ChatCommand| -> Vec<String> {
        std::iter::once(&command.name)
            .chain(&command.aliases)
            .map(|name| name.to_lowercase())
            .collect()
    };
    let theirs = names(b);
    names(a).iter().any(|name| theirs.contains(name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{RewardDisplay, RewardKey};
    use std::path::PathBuf;
    use syon_domain::Platform;

    fn reward(platform: Platform, title: &str, media: &str) -> RewardMapping {
        RewardMapping::new(
            RewardKey::new(platform, title).unwrap(),
            PathBuf::from(media),
            RewardDisplay::default(),
        )
        .unwrap()
    }

    fn command(name: &str, aliases: &[&str]) -> ChatCommand {
        ChatCommand {
            name: name.into(),
            aliases: aliases.iter().map(|alias| (*alias).to_owned()).collect(),
            response: "hola".into(),
            enabled: true,
            platforms: Vec::new(),
            allowed_roles: Vec::new(),
            pattern: None,
            cooldown_seconds: 0,
        }
    }

    fn rule(enabled: bool) -> BuiltinRule {
        BuiltinRule {
            enabled,
            aliases: Vec::new(),
            allowed_roles: Vec::new(),
            platforms: Vec::new(),
            cooldown_seconds: 3,
        }
    }

    #[test]
    fn el_permiso_minimo_se_traduce_a_la_lista_de_roles() {
        use MinimumChatRole::{Broadcaster, Everyone, Moderator, Subscriber, Vip};
        assert!(roles_from_minimum(Everyone).is_empty());
        assert_eq!(roles_from_minimum(Subscriber), [Subscriber, Vip, Moderator]);
        assert_eq!(roles_from_minimum(Vip), [Vip, Moderator]);
        assert_eq!(roles_from_minimum(Moderator), [Moderator]);
        assert_eq!(roles_from_minimum(Broadcaster), [Broadcaster]);
    }

    #[test]
    fn las_recompensas_nuevas_se_anaden_y_las_existentes_se_omiten() {
        let (mut book, _) =
            RewardBook::from_mappings(vec![reward(Platform::Kick, "Hidratarse", "a.png")]);
        let plan = ImportPlan {
            rewards: vec![
                reward(Platform::Kick, "hidratarse", "b.png"),
                reward(Platform::Twitch, "Hidratarse", "b.png"),
            ],
            ..ImportPlan::default()
        };

        let outcome = apply_import(
            &plan,
            ImportOptions::default(),
            &mut Settings::default(),
            &mut book,
        );

        assert_eq!(
            outcome.rewards,
            Tally {
                added: 1,
                replaced: 0,
                skipped: 1
            }
        );
        assert_eq!(book.len(), 2);
        let kept = book
            .find(&RewardKey::new(Platform::Kick, "Hidratarse").unwrap())
            .unwrap();
        assert_eq!(kept.media(), PathBuf::from("a.png"));
    }

    #[test]
    fn reemplazar_sustituye_lo_que_ya_existe() {
        let (mut book, _) =
            RewardBook::from_mappings(vec![reward(Platform::Kick, "Hidratarse", "a.png")]);
        let plan = ImportPlan {
            rewards: vec![reward(Platform::Kick, "Hidratarse", "b.png")],
            ..ImportPlan::default()
        };
        let options = ImportOptions {
            replace: true,
            ..ImportOptions::default()
        };

        let outcome = apply_import(&plan, options, &mut Settings::default(), &mut book);

        assert_eq!(
            outcome.rewards,
            Tally {
                added: 0,
                replaced: 1,
                skipped: 0
            }
        );
        assert_eq!(book.mappings()[0].media(), PathBuf::from("b.png"));
    }

    #[test]
    fn un_comando_que_repite_nombre_o_alias_se_omite() {
        let mut settings = Settings::default();
        settings.chat.commands.push(command("redes", &["social"]));
        let plan = ImportPlan {
            commands: vec![
                command("Redes", &[]),
                command("discord", &["SOCIAL"]),
                command("reglas", &[]),
            ],
            ..ImportPlan::default()
        };

        let outcome = apply_import(
            &plan,
            ImportOptions::default(),
            &mut settings,
            &mut RewardBook::default(),
        );

        assert_eq!(
            outcome.commands,
            Tally {
                added: 1,
                replaced: 0,
                skipped: 2
            }
        );
        let names: Vec<_> = settings
            .chat
            .commands
            .iter()
            .map(|c| c.name.as_str())
            .collect();
        assert_eq!(names, ["redes", "reglas"]);
    }

    #[test]
    fn reemplazar_quita_todos_los_comandos_que_chocan() {
        let mut settings = Settings::default();
        settings.chat.commands.push(command("redes", &[]));
        settings.chat.commands.push(command("social", &[]));
        let plan = ImportPlan {
            commands: vec![command("redes", &["social"])],
            ..ImportPlan::default()
        };
        let options = ImportOptions {
            replace: true,
            ..ImportOptions::default()
        };

        let outcome = apply_import(&plan, options, &mut settings, &mut RewardBook::default());

        assert_eq!(
            outcome.commands,
            Tally {
                added: 0,
                replaced: 1,
                skipped: 0
            }
        );
        assert_eq!(settings.chat.commands.len(), 1);
        assert_eq!(settings.chat.commands[0].aliases, ["social"]);
    }

    #[test]
    fn un_comando_que_no_pasa_las_reglas_se_omite_y_se_avisa() {
        let mut settings = Settings::default();
        let plan = ImportPlan {
            commands: vec![command("a b", &[]), command("ok", &[])],
            ..ImportPlan::default()
        };

        let outcome = apply_import(
            &plan,
            ImportOptions::default(),
            &mut settings,
            &mut RewardBook::default(),
        );

        assert_eq!(
            outcome.commands,
            Tally {
                added: 1,
                replaced: 0,
                skipped: 1
            }
        );
        assert_eq!(settings.chat.commands.len(), 1);
        assert!(outcome.notes.iter().any(|note| note.contains("a b")));
    }

    #[test]
    fn los_comandos_integrados_conservan_su_nombre_frente_a_un_comando_importado() {
        let mut settings = Settings::default();
        let plan = ImportPlan {
            commands: vec![command("skip", &[])],
            ..ImportPlan::default()
        };

        let outcome = apply_import(
            &plan,
            ImportOptions::default(),
            &mut settings,
            &mut RewardBook::default(),
        );

        assert_eq!(outcome.commands.added, 1);
        assert_eq!(settings.chat.commands[0].name, "skip_2");
        assert!(!outcome.notes.is_empty());
    }

    #[test]
    fn una_regla_integrada_ya_cambiada_se_omite_salvo_que_se_reemplace() {
        let mut settings = Settings::default();
        settings
            .chat
            .builtins
            .insert(BuiltinCommand::Skip, rule(false));
        let plan = ImportPlan {
            builtins: vec![
                (BuiltinCommand::Skip, rule(true)),
                (BuiltinCommand::Song, rule(true)),
            ],
            ..ImportPlan::default()
        };

        let outcome = apply_import(
            &plan,
            ImportOptions::default(),
            &mut settings,
            &mut RewardBook::default(),
        );
        assert_eq!(
            outcome.builtins,
            Tally {
                added: 1,
                replaced: 0,
                skipped: 1
            }
        );
        assert!(!settings.chat.builtins[&BuiltinCommand::Skip].enabled);

        let options = ImportOptions {
            replace: true,
            ..ImportOptions::default()
        };
        let outcome = apply_import(&plan, options, &mut settings, &mut RewardBook::default());
        assert_eq!(
            outcome.builtins,
            Tally {
                added: 0,
                replaced: 2,
                skipped: 0
            }
        );
        assert!(settings.chat.builtins[&BuiltinCommand::Skip].enabled);
    }

    #[test]
    fn el_alias_igual_al_nombre_propio_de_un_integrado_se_quita() {
        let mut settings = Settings::default();
        let mut with_names = rule(true);
        with_names.aliases = vec!["SR".into(), "pedir".into()];
        let plan = ImportPlan {
            builtins: vec![(BuiltinCommand::Request, with_names)],
            ..ImportPlan::default()
        };

        apply_import(
            &plan,
            ImportOptions::default(),
            &mut settings,
            &mut RewardBook::default(),
        );

        assert_eq!(
            settings.chat.builtins[&BuiltinCommand::Request].aliases,
            ["pedir"]
        );
    }

    #[test]
    fn un_temporizador_con_el_mismo_nombre_se_omite_salvo_que_se_reemplace() {
        let mut settings = Settings::default();
        settings.chat.timers.push(ChatTimer::new("Redes"));
        let mut changed = ChatTimer::new("redes");
        changed.interval_minutes = 30;
        let plan = ImportPlan {
            timers: vec![changed, ChatTimer::new("Agua")],
            ..ImportPlan::default()
        };

        let outcome = apply_import(
            &plan,
            ImportOptions::default(),
            &mut settings,
            &mut RewardBook::default(),
        );
        assert_eq!(
            outcome.timers,
            Tally {
                added: 1,
                replaced: 0,
                skipped: 1
            }
        );
        assert_eq!(settings.chat.timers[0].interval_minutes, 15);
        assert!(outcome.changes_settings());

        let options = ImportOptions {
            replace: true,
            ..ImportOptions::default()
        };
        let outcome = apply_import(&plan, options, &mut settings, &mut RewardBook::default());
        assert_eq!(
            outcome.timers,
            Tally {
                added: 0,
                replaced: 2,
                skipped: 0
            }
        );
        assert_eq!(settings.chat.timers[0].interval_minutes, 30);
    }

    #[test]
    fn no_se_pasa_del_maximo_de_temporizadores() {
        let mut settings = Settings::default();
        let timers: Vec<_> = (0..MAX_TIMERS + 2)
            .map(|n| ChatTimer::new(format!("t{n}")))
            .collect();
        let plan = ImportPlan {
            timers,
            ..ImportPlan::default()
        };

        let outcome = apply_import(
            &plan,
            ImportOptions::default(),
            &mut settings,
            &mut RewardBook::default(),
        );

        assert_eq!(
            outcome.timers,
            Tally {
                added: MAX_TIMERS,
                replaced: 0,
                skipped: 2
            }
        );
        assert_eq!(settings.chat.timers.len(), MAX_TIMERS);
        assert_eq!(outcome.notes.len(), 2);
    }

    #[test]
    fn una_categoria_sin_marcar_no_se_toca() {
        let mut settings = Settings::default();
        let plan = ImportPlan {
            commands: vec![command("redes", &[])],
            builtins: vec![(BuiltinCommand::Skip, rule(true))],
            timers: vec![ChatTimer::new("Agua")],
            ..ImportPlan::default()
        };
        let options = ImportOptions {
            commands: false,
            builtins: false,
            timers: false,
            ..ImportOptions::default()
        };

        let outcome = apply_import(&plan, options, &mut settings, &mut RewardBook::default());

        assert_eq!(outcome, ImportOutcome::default());
        assert!(settings.chat.commands.is_empty() && settings.chat.builtins.is_empty());
        assert!(settings.chat.timers.is_empty());
    }

    #[test]
    fn la_vista_previa_cuenta_lo_mismo_que_la_aplicacion_y_no_cambia_nada() {
        let settings = Settings::default();
        let book = RewardBook::default();
        let plan = ImportPlan {
            rewards: vec![reward(Platform::Kick, "Hidratarse", "a.png")],
            commands: vec![command("redes", &[])],
            ..ImportPlan::default()
        };

        let preview = preview_import(&plan, ImportOptions::default(), &settings, &book);

        assert_eq!(preview.rewards.added, 1);
        assert_eq!(preview.commands.added, 1);
        assert!(settings.chat.commands.is_empty());
        assert_eq!(book.len(), 0);
        let applied = apply_import(
            &plan,
            ImportOptions::default(),
            &mut settings.clone(),
            &mut book.clone(),
        );
        assert_eq!(preview, applied);
    }
}
