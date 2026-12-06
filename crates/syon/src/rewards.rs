//! `syon rewards list|add|edit|remove` (diseño 008, sección 8): gestiona las asociaciones recompensa → medio
//! mientras no hay interfaz. Habla con el puerto `RewardStore`, así que se prueba sin SQLite ni consola;
//! `commands::rewards` lo conecta con `rewards.sqlite3` y con `stdout` y `stderr`.

use crate::{
    cli::{DurationChange, RewardAdd, RewardEdit, RewardsCommand},
    events::sanitize,
};
use std::{io::Write, path::Path};
use syon_app::{
    MediaKind, PlatformReward, RewardBook, RewardDisplay, RewardKey, RewardMapping, RewardPosition,
    RewardStore,
};
use syon_domain::{Event, EventKind, Platform};
use syon_engine::RewardOutcome;

/// Ejecuta el comando. Devuelve `false` si no pudo hacer lo pedido; el motivo ya salió por `err`.
pub fn execute(
    store: &dyn RewardStore,
    command: RewardsCommand,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> bool {
    match command {
        RewardsCommand::List => list(store, out, err),
        RewardsCommand::Add(add) => add_mapping(store, add, out, err),
        RewardsCommand::Edit(edit) => edit_mapping(store, edit, out, err),
        RewardsCommand::Remove { platform, title } => remove(store, platform, &title, out, err),
        RewardsCommand::Available { .. } => {
            // Consulta a las plataformas y necesita el engine: la resuelve `commands::rewards_available`.
            let _ = writeln!(err, "available se ejecuta con el engine, no con el almacén");
            false
        }
    }
}

/// Línea de consola con lo que hizo SYON con un canje: si la recompensa tenía asociación y adónde llegó.
/// `None` para lo que no es un canje. El título lo escribe quien administra la recompensa en la
/// plataforma, así que se limpia como el resto del texto de los eventos.
pub fn outcome_line(event: &Event, outcome: &RewardOutcome) -> Option<String> {
    let EventKind::RewardRedeemed { title, .. } = &event.kind else {
        return None;
    };
    let title = sanitize(title);
    let platform = platform_name(event.platform);
    Some(match outcome {
        RewardOutcome::Ignored => return None,
        RewardOutcome::BlankTitle => {
            format!("  ↳ canje de {platform} sin título: no se puede asociar")
        }
        RewardOutcome::NoMapping => format!(
            "  ↳ «{title}» no tiene asociación en {platform} (syon rewards add {platform} \"{title}\" <archivo>)"
        ),
        RewardOutcome::MissingFile(path) => format!(
            "  ↳ «{title}» tiene asociación, pero el archivo no existe: {}",
            sanitize(&path.display().to_string())
        ),
        RewardOutcome::Shown => {
            format!("  ↳ «{title}» tiene asociación: alerta enviada al overlay")
        }
        RewardOutcome::OverlayFailed(error) => {
            format!("  ↳ «{title}» tiene asociación, pero el overlay falló: {error}")
        }
    })
}

/// Lista de las recompensas de puntos de una plataforma, numeradas, para `/rewards available` y `syon rewards
/// available`. `mapped` dice, por título, el archivo con el que ya está asociada la recompensa. Los títulos los
/// escribe quien administra el canal, así que se limpian. Con el canal sin recompensas devuelve solo el aviso.
pub(crate) fn available_list(
    platform: Platform,
    rewards: &[PlatformReward],
    mapped: impl Fn(&str) -> Option<String>,
) -> String {
    let label = crate::commands::platform_label(platform);
    if rewards.is_empty() {
        return format!("{label} no tiene recompensas de puntos creadas en el canal.");
    }
    let mut text = format!("Recompensas de {label} ({}):", rewards.len());
    for (index, reward) in rewards.iter().enumerate() {
        let mut line = format!("  #{}  {}", index + 1, sanitize(&reward.title));
        if let Some(cost) = reward.cost {
            line.push_str(&format!(" — {cost} puntos"));
        }
        if !reward.enabled {
            line.push_str(" (desactivada)");
        }
        if let Some(file) = mapped(&reward.title) {
            line.push_str(&format!("  ✓ asociada: {}", sanitize(&file)));
        }
        text.push('\n');
        text.push_str(&line);
    }
    text
}

fn platform_name(platform: Platform) -> &'static str {
    match platform {
        Platform::Kick => "kick",
        Platform::Twitch => "twitch",
    }
}

fn kind_name(kind: MediaKind) -> &'static str {
    match kind {
        MediaKind::Image => "imagen",
        MediaKind::Video => "vídeo",
        MediaKind::Audio => "audio",
    }
}

/// Una línea por asociación, sin caracteres de control: el título y la ruta los escribe cualquiera.
fn describe(mapping: &RewardMapping) -> String {
    let display = mapping.display();
    let position = match display.position {
        RewardPosition::At { x, y } => format!("{x},{y}"),
        RewardPosition::Random => "aleatoria".to_owned(),
    };
    let mut line = format!(
        "{} «{}» → {} {} (volumen {}, escala {}, posición {position}",
        platform_name(mapping.key().platform()),
        mapping.key().title(),
        kind_name(mapping.kind()),
        mapping.media().display(),
        display.volume,
        display.scale,
    );
    if let Some(duration) = display.duration {
        line.push_str(&format!(", duración {} s", duration.as_secs_f32()));
    }
    line.push(')');
    sanitize(&line)
}

fn list(store: &dyn RewardStore, out: &mut dyn Write, err: &mut dyn Write) -> bool {
    let load = match store.load() {
        Ok(load) => load,
        Err(error) => {
            let _ = writeln!(err, "No se pudieron leer las recompensas: {error}");
            return false;
        }
    };
    for warning in &load.warnings {
        let _ = writeln!(
            err,
            "aviso: se descartó una asociación: {}",
            sanitize(warning)
        );
    }
    if load.mappings.is_empty() {
        let _ = writeln!(
            out,
            "No hay asociaciones de recompensas. Añade una con: \
             syon rewards add <kick|twitch> \"<título>\" <archivo>"
        );
        return true;
    }
    for mapping in &load.mappings {
        let missing = if mapping.media().is_file() {
            ""
        } else {
            " — aviso: el archivo no existe"
        };
        let _ = writeln!(out, "{}{missing}", describe(mapping));
    }
    true
}

/// Carga las asociaciones para modificarlas. No devuelve nada, y por tanto no se guarda, si el archivo no
/// se puede leer o si guardar haría perder asociaciones inválidas o repetidas que `load` descartó: guardar
/// reemplaza todo el contenido.
fn load_editable(store: &dyn RewardStore, err: &mut dyn Write) -> Option<RewardBook> {
    let load = match store.load() {
        Ok(load) => load,
        Err(error) => {
            let _ = writeln!(err, "No se pudieron leer las recompensas: {error}");
            return None;
        }
    };
    let mut lost = load.warnings.len();
    for warning in &load.warnings {
        let _ = writeln!(err, "aviso: asociación inválida: {}", sanitize(warning));
    }
    let (book, repeated) = RewardBook::from_mappings(load.mappings);
    lost += repeated.len();
    for key in &repeated {
        let _ = writeln!(
            err,
            "aviso: asociación repetida: {} «{}»",
            platform_name(key.platform()),
            sanitize(key.title())
        );
    }
    if lost > 0 {
        let _ = writeln!(
            err,
            "No se modificó nada: guardar perdería {lost} asociaciones inválidas o repetidas. \
             Corrígelas o bórralas en rewards.sqlite3 y vuelve a intentarlo."
        );
        return None;
    }
    Some(book)
}

fn add_mapping(
    store: &dyn RewardStore,
    add: RewardAdd,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> bool {
    let key = match RewardKey::new(add.platform, &add.title) {
        Ok(key) => key,
        Err(error) => {
            let _ = writeln!(
                err,
                "No se pudo crear la asociación: {}",
                sanitize(&error.to_string())
            );
            return false;
        }
    };
    // Una ruta relativa dependería de la carpeta desde la que se lance `syon run`.
    let media = match std::path::absolute(&add.media) {
        Ok(media) => media,
        Err(error) => {
            let _ = writeln!(err, "No se pudo resolver la ruta del archivo: {error}");
            return false;
        }
    };
    let mut display = RewardDisplay::default();
    if let Some(volume) = add.volume {
        display.volume = volume;
    }
    if let Some(scale) = add.scale {
        display.scale = scale;
    }
    if let Some(position) = add.position {
        display.position = position;
    }
    display.duration = add.duration;
    let mapping = match RewardMapping::new(key, media, display) {
        Ok(mapping) => mapping,
        Err(error) => {
            let _ = writeln!(
                err,
                "No se pudo crear la asociación: {}",
                sanitize(&error.to_string())
            );
            return false;
        }
    };
    let Some(mut book) = load_editable(store, err) else {
        return false;
    };
    if !Path::new(mapping.media()).is_file() {
        let _ = writeln!(
            err,
            "aviso: el archivo no existe ahora mismo; el canje no mostrará nada hasta que exista"
        );
    }
    let line = describe(&mapping);
    let replaced = book.upsert(mapping);
    if let Err(error) = store.save(book.mappings()) {
        let _ = writeln!(err, "No se pudieron guardar las recompensas: {error}");
        return false;
    }
    let verb = if replaced { "actualizada" } else { "añadida" };
    let _ = writeln!(out, "Asociación {verb}: {line}");
    let _ = writeln!(out, "`syon run` aplica los cambios al arrancar.");
    true
}

/// Cambia solo lo indicado de una asociación que ya existe y deja el resto como estaba. A diferencia de
/// `add`, que sustituye la asociación entera con los valores por defecto de lo que no se indica.
fn edit_mapping(
    store: &dyn RewardStore,
    edit: RewardEdit,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> bool {
    let fail = |err: &mut dyn Write, message: String| {
        let _ = writeln!(
            err,
            "No se pudo editar la asociación: {}",
            sanitize(&message)
        );
        false
    };
    let key = match RewardKey::new(edit.platform, &edit.title) {
        Ok(key) => key,
        Err(error) => return fail(err, error.to_string()),
    };
    // Sin `--rename` la asociación conserva su título tal como se guardó, aunque se la nombre con otras
    // mayúsculas.
    let renamed = match &edit.rename {
        Some(title) => match RewardKey::new(edit.platform, title) {
            Ok(new_key) => Some(new_key),
            Err(error) => return fail(err, error.to_string()),
        },
        None => None,
    };
    let Some(mut book) = load_editable(store, err) else {
        return false;
    };
    let Some(current) = book.find(&key).cloned() else {
        let _ = writeln!(
            err,
            "No hay ninguna asociación para {} «{}»: créala con `rewards add`.",
            platform_name(edit.platform),
            sanitize(key.title())
        );
        return false;
    };
    let before = describe(&current);
    let new_key = renamed.unwrap_or_else(|| current.key().clone());

    let media = match &edit.media {
        Some(media) => match std::path::absolute(media) {
            Ok(media) => media,
            Err(error) => {
                let _ = writeln!(err, "No se pudo resolver la ruta del archivo: {error}");
                return false;
            }
        },
        None => current.media().to_path_buf(),
    };
    let mut display = current.display();
    if let Some(volume) = edit.volume {
        display.volume = volume;
    }
    if let Some(scale) = edit.scale {
        display.scale = scale;
    }
    if let Some(position) = edit.position {
        display.position = position;
    }
    match edit.duration {
        DurationChange::Keep => {}
        DurationChange::Set(duration) => display.duration = Some(duration),
        DurationChange::Clear => display.duration = None,
    }
    // La duración solo vale para imágenes: si el medio nuevo no lo es, se quita en lugar de fallar, y se avisa.
    if edit.media.is_some()
        && edit.duration == DurationChange::Keep
        && display.duration.is_some()
        && MediaKind::from_path(&media) != Some(MediaKind::Image)
    {
        display.duration = None;
        let _ = writeln!(
            out,
            "Se quitó la duración: solo vale para imágenes y el medio nuevo no lo es."
        );
    }
    let mapping = match RewardMapping::new(new_key, media, display) {
        Ok(mapping) => mapping,
        Err(error) => return fail(err, error.to_string()),
    };
    if edit.media.is_some() && !mapping.media().is_file() {
        let _ = writeln!(
            err,
            "aviso: el archivo no existe ahora mismo; el canje no mostrará nada hasta que exista"
        );
    }
    let after = describe(&mapping);
    if let Err(error) = book.replace(&key, mapping) {
        return fail(err, error.to_string());
    }
    if let Err(error) = store.save(book.mappings()) {
        let _ = writeln!(err, "No se pudieron guardar las recompensas: {error}");
        return false;
    }
    let _ = writeln!(out, "Asociación actualizada:");
    let _ = writeln!(out, "  antes:   {before}");
    let _ = writeln!(out, "  ahora:   {after}");
    let _ = writeln!(out, "`syon run` aplica los cambios al arrancar.");
    true
}

fn remove(
    store: &dyn RewardStore,
    platform: Platform,
    title: &str,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> bool {
    let key = match RewardKey::new(platform, title) {
        Ok(key) => key,
        Err(error) => {
            let _ = writeln!(
                err,
                "No se pudo quitar la asociación: {}",
                sanitize(&error.to_string())
            );
            return false;
        }
    };
    let Some(mut book) = load_editable(store, err) else {
        return false;
    };
    let Some(existing) = book.find(&key).map(describe) else {
        let _ = writeln!(
            err,
            "No hay ninguna asociación para {} «{}».",
            platform_name(platform),
            sanitize(key.title())
        );
        return false;
    };
    book.remove(&key);
    if let Err(error) = store.save(book.mappings()) {
        let _ = writeln!(err, "No se pudieron guardar las recompensas: {error}");
        return false;
    }
    let _ = writeln!(out, "Asociación quitada: {existing}");
    let _ = writeln!(out, "`syon run` aplica los cambios al arrancar.");
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        path::PathBuf,
        sync::{
            Mutex,
            atomic::{AtomicUsize, Ordering},
        },
    };
    use syon_app::{RewardStoreError, RewardsLoad};

    /// Almacén en memoria que cuenta las escrituras.
    #[derive(Default)]
    struct MemoryStore {
        mappings: Mutex<Vec<RewardMapping>>,
        warnings: Vec<String>,
        unreadable: bool,
        saves: AtomicUsize,
    }

    impl RewardStore for MemoryStore {
        fn load(&self) -> Result<RewardsLoad, RewardStoreError> {
            if self.unreadable {
                return Err(RewardStoreError::Invalid {
                    path: PathBuf::from("/datos/rewards.sqlite3"),
                    detail: "ilegible".to_owned(),
                });
            }
            Ok(RewardsLoad {
                mappings: self.mappings.lock().unwrap().clone(),
                warnings: self.warnings.clone(),
            })
        }

        fn save(&self, mappings: &[RewardMapping]) -> Result<(), RewardStoreError> {
            self.saves.fetch_add(1, Ordering::SeqCst);
            *self.mappings.lock().unwrap() = mappings.to_vec();
            Ok(())
        }
    }

    fn run(store: &MemoryStore, command: RewardsCommand) -> (bool, String, String) {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let ok = execute(store, command, &mut out, &mut err);
        (
            ok,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    fn add(platform: Platform, title: &str, media: &Path) -> RewardsCommand {
        RewardsCommand::Add(RewardAdd {
            platform,
            title: title.to_owned(),
            media: media.to_path_buf(),
            volume: None,
            scale: None,
            position: None,
            duration: None,
        })
    }

    fn media_file(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("syon-bin-rewards-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join(name);
        fs::write(&file, b"x").unwrap();
        file
    }

    #[test]
    fn list_sin_asociaciones_dice_como_anadir() {
        let (ok, out, err) = run(&MemoryStore::default(), RewardsCommand::List);
        assert!(ok && err.is_empty(), "{err}");
        assert!(
            out.contains("No hay asociaciones") && out.contains("syon rewards add"),
            "{out}"
        );
    }

    #[test]
    fn add_y_list_muestran_la_asociacion_con_sus_valores() {
        let store = MemoryStore::default();
        let file = media_file("baile.mp4");
        let command = RewardsCommand::Add(RewardAdd {
            platform: Platform::Twitch,
            title: "  Baile  ".to_owned(),
            media: file.clone(),
            volume: Some(0.5),
            scale: Some(2.0),
            position: Some(RewardPosition::At { x: 10, y: -5 }),
            duration: None,
        });
        let (ok, out, err) = run(&store, command);
        assert!(ok && err.is_empty(), "{err}");
        assert!(out.contains("añadida") && out.contains("syon run"), "{out}");
        let (ok, out, err) = run(&store, RewardsCommand::List);
        assert!(ok && err.is_empty(), "{err}");
        let expected = format!(
            "twitch «Baile» → vídeo {} (volumen 0.5, escala 2, posición 10,-5)\n",
            file.display()
        );
        assert_eq!(out, expected);
    }

    #[test]
    fn add_de_la_misma_recompensa_actualiza_y_no_duplica() {
        let store = MemoryStore::default();
        let (one, two) = (media_file("uno.png"), media_file("dos.png"));
        assert!(run(&store, add(Platform::Kick, "Premio", &one)).0);
        let (ok, out, _) = run(&store, add(Platform::Kick, "  premio ", &two));
        assert!(ok && out.contains("actualizada"), "{out}");
        let mappings = store.mappings.lock().unwrap();
        assert_eq!(mappings.len(), 1);
        assert_eq!(mappings[0].media(), two);
        drop(mappings);
        // En otra plataforma es otra recompensa.
        assert!(run(&store, add(Platform::Twitch, "Premio", &one)).0);
        assert_eq!(store.mappings.lock().unwrap().len(), 2);
    }

    #[test]
    fn add_resuelve_una_ruta_relativa_a_absoluta() {
        let store = MemoryStore::default();
        let (ok, _, err) = run(
            &store,
            add(Platform::Kick, "Rel", Path::new("rel/premio.png")),
        );
        assert!(ok, "{err}");
        assert!(store.mappings.lock().unwrap()[0].media().is_absolute());
    }

    #[test]
    fn add_con_un_archivo_que_no_existe_avisa_pero_lo_guarda_y_list_lo_marca() {
        let store = MemoryStore::default();
        let missing = std::env::temp_dir().join("syon-bin-no-existe-jamas.png");
        let (ok, _, err) = run(&store, add(Platform::Kick, "Falta", &missing));
        assert!(ok && err.contains("el archivo no existe"), "{err}");
        let (_, out, _) = run(&store, RewardsCommand::List);
        assert!(out.contains("aviso: el archivo no existe"), "{out}");
    }

    #[test]
    fn add_con_datos_invalidos_no_guarda_nada() {
        let store = MemoryStore::default();
        let file = media_file("valido.png");
        let bad_volume = RewardsCommand::Add(RewardAdd {
            platform: Platform::Kick,
            title: "A".to_owned(),
            media: file.clone(),
            volume: Some(2.0),
            scale: None,
            position: None,
            duration: None,
        });
        for command in [
            bad_volume,
            add(Platform::Kick, "   ", &file),
            add(Platform::Kick, "B", Path::new("/m/virus.exe")),
        ] {
            let (ok, out, err) = run(&store, command);
            assert!(
                !ok && out.is_empty() && err.contains("No se pudo crear"),
                "{err}"
            );
        }
        assert_eq!(store.saves.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn remove_quita_la_asociacion_y_dice_cual() {
        let store = MemoryStore::default();
        let file = media_file("quitar.png");
        run(&store, add(Platform::Kick, "Quitar", &file));
        run(&store, add(Platform::Kick, "Dejar", &file));
        let command = RewardsCommand::Remove {
            platform: Platform::Kick,
            title: " QUITAR ".to_owned(),
        };
        let (ok, out, err) = run(&store, command);
        assert!(ok && err.is_empty(), "{err}");
        assert!(
            out.contains("Asociación quitada") && out.contains("«Quitar»"),
            "{out}"
        );
        let mappings = store.mappings.lock().unwrap();
        assert_eq!(mappings.len(), 1);
        assert_eq!(mappings[0].key().title(), "Dejar");
    }

    #[test]
    fn remove_de_una_inexistente_falla_y_no_escribe() {
        let store = MemoryStore::default();
        let command = RewardsCommand::Remove {
            platform: Platform::Twitch,
            title: "Nada".to_owned(),
        };
        let (ok, _, err) = run(&store, command);
        assert!(
            !ok && err.contains("No hay ninguna asociación para twitch «Nada»"),
            "{err}"
        );
        assert_eq!(store.saves.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn modificar_con_asociaciones_invalidas_en_el_archivo_no_guarda_para_no_perderlas() {
        let file = media_file("inv.png");
        let store = MemoryStore {
            warnings: vec!["recompensa 3: la plataforma es desconocida".to_owned()],
            ..MemoryStore::default()
        };
        let (ok, out, err) = run(&store, add(Platform::Kick, "Nueva", &file));
        assert!(!ok && out.is_empty(), "{out}");
        assert!(
            err.contains("recompensa 3") && err.contains("No se modificó nada"),
            "{err}"
        );
        let remove = RewardsCommand::Remove {
            platform: Platform::Kick,
            title: "Nueva".to_owned(),
        };
        assert!(!run(&store, remove).0);
        assert_eq!(store.saves.load(Ordering::SeqCst), 0);
        // Listar sí se puede: enseña el aviso.
        let (ok, _, err) = run(&store, RewardsCommand::List);
        assert!(ok && err.contains("recompensa 3"), "{err}");
    }

    #[test]
    fn modificar_con_claves_repetidas_en_el_archivo_no_guarda() {
        let file = media_file("rep.png");
        let key = RewardKey::new(Platform::Kick, "Igual").unwrap();
        let mapping = RewardMapping::new(key, file.clone(), RewardDisplay::default()).unwrap();
        let store = MemoryStore {
            mappings: Mutex::new(vec![mapping.clone(), mapping]),
            ..MemoryStore::default()
        };
        let (ok, _, err) = run(&store, add(Platform::Kick, "Otra", &file));
        assert!(!ok && err.contains("asociación repetida"), "{err}");
        assert_eq!(store.saves.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn un_archivo_ilegible_falla_en_los_tres_comandos_sin_escribir() {
        let store = MemoryStore {
            unreadable: true,
            ..MemoryStore::default()
        };
        let file = media_file("ilegible.png");
        let remove = RewardsCommand::Remove {
            platform: Platform::Kick,
            title: "X".to_owned(),
        };
        for command in [
            RewardsCommand::List,
            add(Platform::Kick, "X", &file),
            remove,
        ] {
            let (ok, out, err) = run(&store, command);
            assert!(!ok && out.is_empty(), "{out}");
            assert!(err.contains("No se pudieron leer las recompensas"), "{err}");
        }
        assert_eq!(store.saves.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn lo_que_escribe_la_persona_no_saca_caracteres_de_control_a_la_consola() {
        let store = MemoryStore {
            warnings: vec!["recompensa 1: \u{1b}[31mmal".to_owned()],
            ..MemoryStore::default()
        };
        let file = media_file("ctrl.png");
        let key = RewardKey::new(Platform::Kick, "\u{1b}[31mRojo\u{202e}").unwrap();
        let mapping = RewardMapping::new(key, file, RewardDisplay::default()).unwrap();
        store.mappings.lock().unwrap().push(mapping);
        let (_, out, err) = run(&store, RewardsCommand::List);
        for text in [&out, &err] {
            assert!(
                text.chars().all(|c| !c.is_control() || c == '\n') && !text.contains('\u{202e}'),
                "{text:?}"
            );
        }
    }

    fn canje(platform: Platform, title: &str) -> Event {
        Event {
            platform,
            received_at: syon_domain::Timestamp::from_unix_ms(1),
            kind: EventKind::RewardRedeemed {
                user: syon_domain::User::new("persona"),
                title: title.to_owned(),
                input: Some("texto de un tercero".to_owned()),
            },
        }
    }

    #[test]
    fn la_linea_del_canje_dice_si_tenia_asociacion() {
        let event = canje(Platform::Twitch, "Baile");
        let sin = outcome_line(&event, &RewardOutcome::NoMapping).unwrap();
        assert!(sin.contains("no tiene asociación") && sin.contains("syon rewards add twitch"));
        let con = outcome_line(&event, &RewardOutcome::Shown).unwrap();
        assert!(
            con.contains("tiene asociación") && !con.contains("no tiene"),
            "{con}"
        );
        let falta = outcome_line(&event, &RewardOutcome::MissingFile("/a/b.mp4".into())).unwrap();
        assert!(falta.contains("/a/b.mp4"), "{falta}");
        assert!(!con.contains("tercero") && !con.contains("persona"));
    }

    #[test]
    fn lo_que_no_es_un_canje_no_imprime_nada_y_el_titulo_sale_limpio() {
        let chat = Event {
            platform: Platform::Kick,
            received_at: syon_domain::Timestamp::from_unix_ms(1),
            kind: EventKind::StreamEnded,
        };
        assert_eq!(outcome_line(&chat, &RewardOutcome::Ignored), None);
        assert_eq!(outcome_line(&chat, &RewardOutcome::NoMapping), None);
        let event = canje(Platform::Kick, "\u{1b}[31mRojo\u{202e}");
        let line = outcome_line(&event, &RewardOutcome::NoMapping).unwrap();
        assert!(
            line.chars().all(|c| !c.is_control()) && !line.contains('\u{202e}'),
            "{line:?}"
        );
    }

    fn edit_cmd(platform: Platform, title: &str) -> RewardEdit {
        RewardEdit {
            platform,
            title: title.to_owned(),
            rename: None,
            media: None,
            volume: None,
            scale: None,
            position: None,
            duration: DurationChange::Keep,
        }
    }

    /// Un almacén con una asociación completa para probar las ediciones.
    fn store_with_baile() -> (MemoryStore, PathBuf) {
        let file = media_file("edit-baile.png");
        let key = RewardKey::new(Platform::Kick, "Baile").unwrap();
        let display = RewardDisplay {
            volume: 0.3,
            scale: 1.5,
            position: RewardPosition::At { x: 40, y: 50 },
            duration: Some(std::time::Duration::from_secs(8)),
        };
        let mapping = RewardMapping::new(key, file.clone(), display).unwrap();
        let store = MemoryStore {
            mappings: Mutex::new(vec![mapping]),
            ..MemoryStore::default()
        };
        (store, file)
    }

    fn saved(store: &MemoryStore) -> Vec<RewardMapping> {
        store.mappings.lock().unwrap().clone()
    }

    #[test]
    fn edit_cambia_solo_lo_indicado_y_deja_el_resto() {
        let (store, file) = store_with_baile();
        let mut edit = edit_cmd(Platform::Kick, "baile");
        edit.volume = Some(0.9);
        let (ok, out, err) = run(&store, RewardsCommand::Edit(edit));
        assert!(ok && err.is_empty(), "{err}");
        assert!(
            out.contains("actualizada") && out.contains("antes:") && out.contains("ahora:"),
            "{out}"
        );
        assert!(out.contains("syon run"), "{out}");

        let [mapping] = saved(&store).try_into().unwrap();
        let display = mapping.display();
        assert_eq!(display.volume, 0.9);
        assert_eq!(display.scale, 1.5, "la escala no se tocó");
        assert_eq!(display.position, RewardPosition::At { x: 40, y: 50 });
        assert_eq!(display.duration, Some(std::time::Duration::from_secs(8)));
        assert_eq!(mapping.media(), file, "el archivo no se tocó");
        assert_eq!(mapping.key().title(), "Baile", "el título tal como estaba");
        assert_eq!(store.saves.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn edit_cambia_el_archivo_la_posicion_y_la_duracion() {
        let (store, _) = store_with_baile();
        let other = media_file("edit-otro.png");
        let mut edit = edit_cmd(Platform::Kick, "Baile");
        edit.media = Some(other.clone());
        edit.position = Some(RewardPosition::Random);
        edit.scale = Some(0.5);
        edit.duration = DurationChange::Set(std::time::Duration::from_millis(2500));
        let (ok, _, err) = run(&store, RewardsCommand::Edit(edit));
        assert!(ok && err.is_empty(), "{err}");
        let [mapping] = saved(&store).try_into().unwrap();
        assert_eq!(mapping.media(), other);
        assert_eq!(mapping.display().position, RewardPosition::Random);
        assert_eq!(mapping.display().scale, 0.5);
        assert_eq!(
            mapping.display().duration,
            Some(std::time::Duration::from_millis(2500))
        );

        let mut clear = edit_cmd(Platform::Kick, "Baile");
        clear.duration = DurationChange::Clear;
        let (ok, _, err) = run(&store, RewardsCommand::Edit(clear));
        assert!(ok && err.is_empty(), "{err}");
        assert_eq!(saved(&store)[0].display().duration, None);
    }

    #[test]
    fn edit_resuelve_una_ruta_relativa_a_absoluta() {
        let (store, _) = store_with_baile();
        let mut edit = edit_cmd(Platform::Kick, "Baile");
        edit.media = Some(PathBuf::from("relativo/otro.png"));
        let (ok, _, _) = run(&store, RewardsCommand::Edit(edit));
        assert!(ok);
        assert!(saved(&store)[0].media().is_absolute());
    }

    #[test]
    fn edit_con_un_medio_que_no_es_imagen_quita_la_duracion_y_lo_dice() {
        let (store, _) = store_with_baile();
        let video = media_file("edit-clip.mp4");
        let mut edit = edit_cmd(Platform::Kick, "Baile");
        edit.media = Some(video.clone());
        let (ok, out, err) = run(&store, RewardsCommand::Edit(edit));
        assert!(ok && err.is_empty(), "{err}");
        assert!(out.contains("Se quitó la duración"), "{out}");
        let [mapping] = saved(&store).try_into().unwrap();
        assert_eq!(mapping.kind(), MediaKind::Video);
        assert_eq!(mapping.display().duration, None);

        // Pedir una duración explícita para un vídeo sí es un error y no cambia nada.
        let before = saved(&store);
        let mut bad = edit_cmd(Platform::Kick, "Baile");
        bad.duration = DurationChange::Set(std::time::Duration::from_secs(3));
        let (ok, _, err) = run(&store, RewardsCommand::Edit(bad));
        assert!(
            !ok && err.contains("solo se puede indicar para una imagen"),
            "{err}"
        );
        assert_eq!(saved(&store), before);
    }

    #[test]
    fn edit_puede_cambiar_el_titulo_conservando_el_sitio() {
        let (store, file) = store_with_baile();
        let other_key = RewardKey::new(Platform::Kick, "Otra").unwrap();
        let other = RewardMapping::new(other_key, file, RewardDisplay::default()).unwrap();
        store.mappings.lock().unwrap().push(other);
        let mut edit = edit_cmd(Platform::Kick, "Baile");
        edit.rename = Some("  Baile épico  ".to_owned());
        let (ok, out, err) = run(&store, RewardsCommand::Edit(edit));
        assert!(ok && err.is_empty(), "{err}");
        assert!(out.contains("Baile épico"), "{out}");
        let titles: Vec<String> = saved(&store)
            .iter()
            .map(|m| m.key().title().to_owned())
            .collect();
        assert_eq!(titles, ["Baile épico", "Otra"]);

        // Un título que ya es de otra asociación de esa plataforma no se admite.
        let before = saved(&store);
        let mut taken = edit_cmd(Platform::Kick, "Baile épico");
        taken.rename = Some("otra".to_owned());
        let (ok, _, err) = run(&store, RewardsCommand::Edit(taken));
        assert!(!ok && err.contains("ya hay otra asociación"), "{err}");
        assert_eq!(saved(&store), before);
    }

    #[test]
    fn edit_de_una_inexistente_o_con_datos_invalidos_falla_sin_escribir() {
        let (store, _) = store_with_baile();
        let writes = store.saves.load(Ordering::SeqCst);
        let mut missing = edit_cmd(Platform::Twitch, "Baile");
        missing.volume = Some(0.5);
        let (ok, _, err) = run(&store, RewardsCommand::Edit(missing));
        assert!(!ok && err.contains("No hay ninguna asociación"), "{err}");

        let mut bad_volume = edit_cmd(Platform::Kick, "Baile");
        bad_volume.volume = Some(3.0);
        let (ok, _, err) = run(&store, RewardsCommand::Edit(bad_volume));
        assert!(!ok && err.contains("volumen"), "{err}");

        let mut bad_media = edit_cmd(Platform::Kick, "Baile");
        bad_media.media = Some(PathBuf::from("/m/virus.exe"));
        let (ok, _, err) = run(&store, RewardsCommand::Edit(bad_media));
        assert!(!ok && err.contains("no es una imagen"), "{err}");

        let mut blank = edit_cmd(Platform::Kick, "Baile");
        blank.rename = Some("   ".to_owned());
        let (ok, _, err) = run(&store, RewardsCommand::Edit(blank));
        assert!(!ok && err.contains("vacío"), "{err}");
        assert_eq!(store.saves.load(Ordering::SeqCst), writes);
    }

    #[test]
    fn edit_con_el_archivo_ilegible_o_asociaciones_invalidas_no_guarda() {
        let unreadable = MemoryStore {
            unreadable: true,
            ..MemoryStore::default()
        };
        let mut edit = edit_cmd(Platform::Kick, "Baile");
        edit.volume = Some(0.5);
        let (ok, _, err) = run(&unreadable, RewardsCommand::Edit(edit.clone()));
        assert!(!ok && err.contains("No se pudieron leer"), "{err}");
        assert_eq!(unreadable.saves.load(Ordering::SeqCst), 0);

        let (mut store, _) = store_with_baile();
        store.warnings = vec!["recompensa 2: rota".to_owned()];
        let (ok, _, err) = run(&store, RewardsCommand::Edit(edit));
        assert!(!ok && err.contains("No se modificó nada"), "{err}");
        assert_eq!(store.saves.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn add_con_duracion_la_guarda_y_la_lista() {
        let store = MemoryStore::default();
        let file = media_file("dur.png");
        let command = RewardsCommand::Add(RewardAdd {
            platform: Platform::Kick,
            title: "Foto".to_owned(),
            media: file,
            volume: None,
            scale: None,
            position: None,
            duration: Some(std::time::Duration::from_secs(4)),
        });
        let (ok, out, err) = run(&store, command);
        assert!(ok && err.is_empty(), "{err}");
        assert!(out.contains("duración 4 s"), "{out}");
    }
}
