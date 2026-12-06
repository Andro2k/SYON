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
        "[tts]\nenabled = false\n[tts.supertonic]\n",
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

/// `syon webhooks` con una carpeta personal falsa y un servidor local: añade (la dirección entra por
/// la entrada estándar), lista, prueba contra el servidor, desactiva y quita, sobre un `webhooks.toml` real.
#[cfg(unix)]
fn webhooks(home: &std::path::Path, args: &[&str], stdin: &str) -> Output {
    use std::io::Write;
    use std::process::Stdio;
    let mut all = vec!["webhooks"];
    all.extend_from_slice(args);
    let mut child = Command::new(env!("CARGO_BIN_EXE_syon"))
        .args(all)
        .env("HOME", home)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

/// Servidor local que responde 204 y pasa a la prueba la línea inicial y el cuerpo de cada petición.
#[cfg(unix)]
fn webhook_server() -> (std::net::SocketAddr, std::sync::mpsc::Receiver<String>) {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut buffer = Vec::new();
            let mut chunk = [0_u8; 1024];
            while !buffer.windows(4).any(|w| w == b"\r\n\r\n") {
                match stream.read(&mut chunk) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => buffer.extend_from_slice(&chunk[..n]),
                }
            }
            let _ = tx.send(String::from_utf8_lossy(&buffer).into_owned());
            let _ = stream.write_all(
                b"HTTP/1.1 204 No Content\r\ncontent-length: 0\r\nconnection: close\r\n\r\n",
            );
        }
    });
    (addr, rx)
}

#[cfg(unix)]
#[test]
fn webhooks_add_list_test_disable_remove_con_un_archivo_real() {
    let home = std::env::temp_dir().join(format!("syon-bin-webhooks-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    let (addr, requests) = webhook_server();
    let url = format!("http://{addr}/hook/TOKEN-DE-LA-PRUEBA-77");

    // La dirección no es un argumento: entra por la entrada estándar.
    let output = webhooks(
        &home,
        &[
            "add",
            "Casa",
            "--events",
            "reward,chat",
            "--generate-secret",
        ],
        &format!("{url}\n"),
    );
    let (out, err) = (text(&output.stdout), text(&output.stderr));
    assert_eq!(output.status.code(), Some(0), "{err}");
    assert!(
        out.contains("Destino añadido: Casa [generic, activo]"),
        "{out}"
    );
    assert!(out.contains("cópialo ahora): "), "{out}");
    assert!(out.contains("/webhooks reload"), "{out}");
    assert!(out.contains("Aviso: la dirección usa http"), "{out}");
    assert!(!out.contains("TOKEN-DE-LA-PRUEBA-77") && !err.contains("TOKEN-DE-LA-PRUEBA-77"));
    let file = home.join(".SYON/data/webhooks.toml");
    let content = std::fs::read_to_string(&file).unwrap();
    assert!(content.contains("TOKEN-DE-LA-PRUEBA-77"), "{content}");
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&file).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    // La lista no revela la dirección ni el secreto.
    let output = webhooks(&home, &["list"], "");
    let out = text(&output.stdout);
    assert_eq!(output.status.code(), Some(0));
    assert!(
        out.contains("Casa [generic, activo] host 127.0.0.1;"),
        "{out}"
    );
    assert!(out.contains("firma: sí"), "{out}");
    assert!(!out.contains("TOKEN-DE-LA-PRUEBA-77"), "{out}");

    // La prueba llega al servidor local como un evento `test`.
    let output = webhooks(&home, &["test", "casa"], "");
    let (out, err) = (text(&output.stdout), text(&output.stderr));
    assert_eq!(output.status.code(), Some(0), "{err}");
    assert!(
        out.contains("Prueba a «Casa»: el destino respondió 204"),
        "{out}"
    );
    let request = requests
        .recv_timeout(std::time::Duration::from_secs(5))
        .unwrap();
    assert!(
        request.starts_with("POST /hook/TOKEN-DE-LA-PRUEBA-77 "),
        "{request}"
    );
    assert!(
        request
            .to_ascii_lowercase()
            .contains("x-syon-signature-256: "),
        "{request}"
    );

    // Desactivar, y la prueba sigue funcionando; quitar, y ya no existe.
    let output = webhooks(&home, &["disable", "Casa"], "");
    assert!(text(&output.stdout).contains("Destino «Casa» desactivado."));
    assert!(text(&webhooks(&home, &["list"], "").stdout).contains("desactivado"));
    assert_eq!(
        webhooks(&home, &["test", "Casa"], "").status.code(),
        Some(0)
    );
    assert_eq!(
        webhooks(&home, &["remove", "Casa"], "").status.code(),
        Some(0)
    );
    let output = webhooks(&home, &["test", "Casa"], "");
    assert_eq!(output.status.code(), Some(1));
    assert!(text(&output.stderr).contains("No hay ningún destino «Casa»"));
    assert!(text(&webhooks(&home, &["list"], "").stdout).contains("No hay destinos de webhooks"));
    let _ = std::fs::remove_dir_all(&home);
}

#[cfg(unix)]
#[test]
fn webhooks_sin_direccion_o_con_una_invalida_sale_con_1_sin_guardar() {
    let home = std::env::temp_dir().join(format!("syon-bin-webhooks-bad-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    for input in [
        "",
        "ftp://example.com/x\n",
        "https://usuario:clave-secreta@example.com/x\n",
    ] {
        let output = webhooks(&home, &["add", "Casa", "--events", "chat"], input);
        assert_eq!(output.status.code(), Some(1), "{input:?}");
        assert!(!text(&output.stderr).contains("clave-secreta"));
    }
    assert!(!home.join(".SYON/data/webhooks.toml").exists());
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn webhooks_mal_usado_sale_con_2_y_el_uso() {
    for args in [
        &["webhooks"][..],
        &["webhooks", "borrar"],
        &["webhooks", "add", "Casa"],
        &["webhooks", "add", "Casa", "--events", "raid"],
        &[
            "webhooks",
            "add",
            "Casa",
            "--events",
            "chat",
            "https://example.com/x",
        ],
        &["webhooks", "test"],
    ] {
        let output = syon(args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(text(&output.stderr).contains("Uso:"), "{args:?}");
    }
}

#[test]
fn la_ayuda_describe_los_webhooks() {
    let out = text(&syon(&["--help"]).stdout);
    assert!(out.contains("syon webhooks add"), "{out}");
    assert!(
        out.contains("syon webhooks remove|enable|disable|test"),
        "{out}"
    );
}
