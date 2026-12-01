//! El binario compilado: versión, ayuda, uso incorrecto y arranque sin plataformas activadas.

use std::process::{Command, Output};

fn syon(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_syon"))
        .args(args)
        .output()
        .expect("no se pudo ejecutar syon")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn la_version_sale_por_stdout_con_codigo_0() {
    let output = syon(&["--version"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout).trim(),
        format!("syon {}", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn la_ayuda_describe_los_comandos() {
    let output = syon(&["--help"]);
    assert_eq!(output.status.code(), Some(0));
    let out = text(&output.stdout);
    assert!(out.contains("syon login"), "{out}");
    assert!(out.contains("syon tts"), "{out}");
    assert!(out.contains("syon rewards add"), "{out}");
}

#[cfg(unix)]
#[test]
fn tts_sin_executable_sale_con_1() {
    let root = std::env::temp_dir().join(format!("syon-bin-tts-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join(".SYON/config")).unwrap();
    std::fs::write(
        root.join(".SYON/config/settings.toml"),
        "[tts]\nenabled = false\n[tts.kokoro]\nexecutable = \"/definitely/missing/sherpa-onnx-offline-tts\"\n",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_syon"))
        .args(["tts", "hola", "mundo"])
        .env("HOME", &root)
        .output()
        .unwrap();
    let err = text(&output.stderr);
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(output.status.code(), Some(1), "{err}");
    assert!(err.contains("No se pudo reproducir la frase"), "{err}");
}

#[test]
fn un_argumento_desconocido_sale_con_2_y_el_uso_por_stderr() {
    let output = syon(&["volar"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(text(&output.stdout).is_empty());
    assert!(text(&output.stderr).contains("Uso:"));
}

#[test]
fn login_sin_plataforma_sale_con_2() {
    assert_eq!(syon(&["login"]).status.code(), Some(2));
}

/// Sin credenciales en el entorno ni incrustadas, `login` lo dice y nombra las variables, no su
/// valor. Sale antes de arrancar el engine, así que no toca ninguna carpeta del sistema.
#[test]
fn login_sin_credenciales_nombra_las_variables_y_sale_con_1() {
    let output = Command::new(env!("CARGO_BIN_EXE_syon"))
        .args(["login", "kick"])
        .env_remove("SYON_KICK_CLIENT_ID")
        .env_remove("SYON_KICK_CLIENT_SECRET")
        .output()
        .unwrap();
    // Si esta compilación incrusta credenciales, el caso no aplica.
    if option_env!("SYON_KICK_CLIENT_ID").is_some() {
        return;
    }
    assert_eq!(output.status.code(), Some(1));
    let err = text(&output.stderr);
    assert!(err.contains("SYON_KICK_CLIENT_ID"), "{err}");
    assert!(err.contains("SYON_KICK_CLIENT_SECRET"), "{err}");
}

/// Con carpetas vacías no hay plataformas activadas: dice qué archivo editar y sale con 1. Solo
/// en Unix, donde `HOME` redirige la carpeta personal y con ella `~/.SYON` (ADR-0020).
#[cfg(unix)]
#[test]
fn run_sin_plataformas_activadas_dice_que_archivo_editar_y_sale_con_1() {
    let root = std::env::temp_dir().join(format!("syon-bin-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let output = Command::new(env!("CARGO_BIN_EXE_syon"))
        .arg("run")
        .env("HOME", &root)
        .output()
        .unwrap();
    let err = text(&output.stderr);
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(output.status.code(), Some(1), "{err}");
    assert!(err.contains("settings.toml"), "{err}");
    assert!(err.contains(root.to_str().unwrap()), "{err}");
}

/// Twitch activado y sin credenciales de la aplicación: no arranca, nombra las variables (no sus
/// valores) y, al no haber nada en marcha, sale con 1. Solo en Unix, donde `HOME` redirige `~/.SYON`.
#[cfg(unix)]
#[test]
fn run_con_twitch_sin_credenciales_nombra_las_variables_y_sale_con_1() {
    // Si esta compilación incrusta credenciales de Twitch, el caso no aplica.
    if option_env!("SYON_TWITCH_CLIENT_ID").is_some() {
        return;
    }
    let root = std::env::temp_dir().join(format!("syon-bin-twitch-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join(".SYON/config")).unwrap();
    std::fs::write(
        root.join(".SYON/config/settings.toml"),
        "[twitch]\nenabled = true\n",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_syon"))
        .arg("run")
        .env("HOME", &root)
        .env_remove("SYON_TWITCH_CLIENT_ID")
        .env_remove("SYON_TWITCH_CLIENT_SECRET")
        .output()
        .unwrap();
    let err = text(&output.stderr);
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(output.status.code(), Some(1), "{err}");
    assert!(err.contains("SYON_TWITCH_CLIENT_ID"), "{err}");
    assert!(err.contains("SYON_TWITCH_CLIENT_SECRET"), "{err}");
}

/// `syon rewards` con una carpeta personal falsa: añade, lista y quita contra un `rewards.sqlite3` real.
#[cfg(unix)]
fn rewards(home: &std::path::Path, args: &[&str]) -> Output {
    let mut all = vec!["rewards"];
    all.extend_from_slice(args);
    Command::new(env!("CARGO_BIN_EXE_syon"))
        .args(all)
        .env("HOME", home)
        .output()
        .unwrap()
}

#[cfg(unix)]
#[test]
fn rewards_add_list_remove_con_un_archivo_sqlite_real() {
    let home = std::env::temp_dir().join(format!("syon-bin-rewards-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    let media = home.join("baile.mp4");
    std::fs::write(&media, b"x").unwrap();
    let media_text = media.to_str().unwrap();

    // Sin archivo: lista vacía y no se crea nada.
    let output = rewards(&home, &["list"]);
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    assert!(text(&output.stdout).contains("No hay asociaciones"));
    assert!(!home.join(".SYON/data/rewards.sqlite3").exists());

    let output = rewards(
        &home,
        &[
            "add", "kick", "Baile", media_text, "--volume", "0.5", "--random",
        ],
    );
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    assert!(home.join(".SYON/data/rewards.sqlite3").is_file());

    let output = rewards(&home, &["list"]);
    let out = text(&output.stdout);
    assert_eq!(output.status.code(), Some(0));
    assert!(out.contains("kick «Baile» → vídeo"), "{out}");
    assert!(
        out.contains("volumen 0.5") && out.contains("posición aleatoria"),
        "{out}"
    );

    let output = rewards(&home, &["remove", "kick", "baile"]);
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    let output = rewards(&home, &["remove", "kick", "baile"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(text(&output.stderr).contains("No hay ninguna asociación"));
    assert!(text(&rewards(&home, &["list"]).stdout).contains("No hay asociaciones"));
    let _ = std::fs::remove_dir_all(&home);
}

#[cfg(unix)]
#[test]
fn rewards_con_el_archivo_ilegible_sale_con_1_y_no_lo_toca() {
    let home = std::env::temp_dir().join(format!("syon-bin-rewards-bad-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let data = home.join(".SYON/data");
    std::fs::create_dir_all(&data).unwrap();
    let content = b"no es SQLite, es texto que no se debe perder".to_vec();
    std::fs::write(data.join("rewards.sqlite3"), &content).unwrap();
    for args in [
        &["list"][..],
        &["add", "kick", "A", "/tmp/a.png"],
        &["remove", "kick", "A"],
    ] {
        let output = rewards(&home, args);
        assert_eq!(output.status.code(), Some(1), "{args:?}");
        assert!(text(&output.stderr).contains("No se pudieron leer las recompensas"));
    }
    assert_eq!(
        std::fs::read(data.join("rewards.sqlite3")).unwrap(),
        content
    );
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn rewards_mal_usado_sale_con_2_y_el_uso() {
    for args in [
        &["rewards"][..],
        &["rewards", "add", "kick"],
        &["rewards", "borrar"],
    ] {
        let output = syon(args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(text(&output.stderr).contains("Uso:"));
    }
}
