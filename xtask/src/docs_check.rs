//! Comprobaciones de la documentación: enlaces relativos, índice de ADR,
//! numeración sin repetir y README de cada crate.

use std::{
    fs,
    path::{Path, PathBuf},
};

/// Devuelve la lista de problemas encontrados; vacía si todo está en orden.
pub fn check(root: &Path) -> Vec<String> {
    let mut problems = Vec::new();
    check_links(root, &mut problems);
    check_adr_index(root, &mut problems);
    check_crate_readmes(root, &mut problems);
    check_numbering(root, &mut problems);
    check_pending_ids(root, &mut problems);
    problems
}

fn check_links(root: &Path, problems: &mut Vec<String>) {
    let mut files = vec![root.join("README.md"), root.join("AGENTS.md")];
    collect_markdown(&root.join("docs"), &mut files);
    for file in files.iter().filter(|f| f.is_file()) {
        let Ok(text) = fs::read_to_string(file) else {
            problems.push(format!("no se pudo leer {}", display(root, file)));
            continue;
        };
        let dir = file.parent().unwrap_or(root);
        for link in extract_links(&text) {
            if !dir.join(&link).exists() {
                problems.push(format!("enlace roto en {}: {link}", display(root, file)));
            }
        }
    }
}

fn check_adr_index(root: &Path, problems: &mut Vec<String>) {
    let dir = root.join("docs/adr");
    let Ok(index) = fs::read_to_string(dir.join("README.md")) else {
        return;
    };
    let Ok(entries) = fs::read_dir(&dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let is_adr = name.ends_with(".md")
            && !name.starts_with("0000-")
            && name
                .as_bytes()
                .get(..4)
                .is_some_and(|prefix| prefix.iter().all(u8::is_ascii_digit));
        if is_adr && !index.contains(&name) {
            problems.push(format!("el ADR {name} no está en docs/adr/README.md"));
        }
    }
}

fn check_crate_readmes(root: &Path, problems: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(root.join("crates")) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() && !path.join("README.md").is_file() {
            problems.push(format!("falta README.md en {}", display(root, &path)));
        }
    }
}

/// Cada número de diseño o ADR es único y cada documento numerado tiene un solo
/// título; el de un walkthrough coincide con el nombre de su archivo.
fn check_numbering(root: &Path, problems: &mut Vec<String>) {
    for dir in ["docs/adr", "docs/designs", "docs/walkthroughs"] {
        let mut files = Vec::new();
        collect_markdown(&root.join(dir), &mut files);
        files.sort();
        let mut numbers: Vec<String> = Vec::new();
        for file in files {
            let Some(stem) = file.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            if stem == "README" {
                continue;
            }
            let number: String = stem.chars().take_while(char::is_ascii_digit).collect();
            if !number.is_empty() {
                if numbers.contains(&number) {
                    problems.push(format!("número {number} repetido en {dir}: {stem}.md"));
                }
                numbers.push(number);
            }
            let Ok(text) = fs::read_to_string(&file) else {
                continue;
            };
            let titles = titles(&text);
            if titles.len() > 1 {
                problems.push(format!(
                    "{} tiene {} títulos: cada archivo es un solo documento",
                    display(root, &file),
                    titles.len()
                ));
            }
            if dir == "docs/walkthroughs"
                && let Some(title) = titles.first()
                && !title
                    .strip_prefix(stem)
                    .is_some_and(|rest| !rest.starts_with(|c: char| c.is_ascii_digit()))
            {
                problems.push(format!(
                    "el título de {} no coincide con su nombre",
                    display(root, &file)
                ));
            }
        }
    }
}

/// Un Id de pendiente (`P#`) aparece en una sola fila entre los abiertos y los hechos.
fn check_pending_ids(root: &Path, problems: &mut Vec<String>) {
    let mut seen: Vec<String> = Vec::new();
    for name in ["docs/estado.md", "docs/pendientes-hechos.md"] {
        let Ok(text) = fs::read_to_string(root.join(name)) else {
            continue;
        };
        for line in text.lines() {
            let Some(id) = line.strip_prefix("| P").and_then(|r| r.split('|').next()) else {
                continue;
            };
            let id = id.trim();
            if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
                continue;
            }
            if seen.iter().any(|s| s == id) {
                problems.push(format!("el pendiente P{id} está repetido (ver {name})"));
            }
            seen.push(id.to_owned());
        }
    }
}

/// Títulos de primer nivel de un Markdown, fuera de los bloques de código.
fn titles(text: &str) -> Vec<&str> {
    let mut in_fence = false;
    let mut found = Vec::new();
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            in_fence = !in_fence;
        } else if !in_fence && let Some(title) = line.strip_prefix("# ") {
            found.push(title.trim());
        }
    }
    found
}

fn collect_markdown(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_markdown(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "md") {
            out.push(path);
        }
    }
}

fn display(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .display()
        .to_string()
}

/// Enlaces relativos de un Markdown, sin ancla, ignorando URL, anclas puras y
/// bloques de código.
fn extract_links(text: &str) -> Vec<String> {
    let mut links = Vec::new();
    let mut in_fence = false;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        let cleaned = strip_inline_code(line);
        let mut rest = cleaned.as_str();
        while let Some(start) = rest.find("](") {
            let after = &rest[start + 2..];
            let Some(end) = after.find(')') else { break };
            let target = after[..end].split_whitespace().next().unwrap_or("");
            let path = target.split('#').next().unwrap_or("");
            let is_external = target.contains("://") || target.starts_with("mailto:");
            if !path.is_empty() && !is_external {
                links.push(path.to_owned());
            }
            rest = &after[end..];
        }
    }
    links
}

/// Quita tramos de código en línea (`` `...` `` o `` ``...`` ``) para ignorar enlaces de ejemplo.
fn strip_inline_code(line: &str) -> String {
    let bytes = line.as_bytes();
    let mut out = String::with_capacity(line.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'`' {
            let start = i;
            while i < bytes.len() && bytes[i] == b'`' {
                i += 1;
            }
            let tick_len = i - start;
            if let Some(close_rel) = find_closing_ticks(&bytes[i..], tick_len) {
                i += close_rel + tick_len;
            } else {
                out.push_str(&line[start..i]);
            }
        } else {
            let Some(ch) = line[i..].chars().next() else {
                break;
            };
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

fn find_closing_ticks(bytes: &[u8], tick_len: usize) -> Option<usize> {
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'`' {
            let start = i;
            while i < bytes.len() && bytes[i] == b'`' {
                i += 1;
            }
            if i - start == tick_len {
                return Some(start);
            }
        } else {
            i += 1;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    struct TempDir(PathBuf);

    impl std::ops::Deref for TempDir {
        type Target = Path;

        fn deref(&self) -> &Self::Target {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn temp_root() -> TempDir {
        static N: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "syon_docs_check_{}_{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }

    fn write(root: &Path, rel: &str, text: &str) {
        let path = root.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    #[test]
    fn extrae_solo_enlaces_relativos() {
        let text = "[a](x.md) [b](https://e.com) [c](#ancla) [d](y.md#sec) `[f](w.md)` [`g`](g.md)\n```\n[e](z.md)\n```";
        assert_eq!(extract_links(text), ["x.md", "y.md", "g.md"]);
    }

    #[test]
    fn documentacion_correcta_no_da_problemas() {
        let root = temp_root();
        write(&root, "README.md", "[v](docs/vision.md)");
        write(&root, "docs/vision.md", "texto");
        write(&root, "docs/adr/README.md", "[1](0001-uno.md)");
        write(&root, "docs/adr/0001-uno.md", "adr");
        write(&root, "docs/adr/0000-plantilla.md", "plantilla");
        assert!(check(&root).is_empty());
    }

    #[test]
    fn comprueba_los_enlaces_de_agents_md() {
        let root = temp_root();
        write(&root, "AGENTS.md", "[roto](docs/nada.md)");
        assert_eq!(check(&root).len(), 1);
    }

    #[test]
    fn detecta_enlace_roto_adr_sin_indice_y_crate_sin_readme() {
        let root = temp_root();
        write(&root, "README.md", "[roto](docs/nada.md)");
        write(&root, "docs/adr/README.md", "vacío");
        write(&root, "docs/adr/0002-dos.md", "adr");
        write(&root, "crates/syon-domain/Cargo.toml", "");
        let problems = check(&root);
        assert_eq!(problems.len(), 3, "{problems:?}");
    }

    #[test]
    fn detecta_numeros_titulos_e_ids_repetidos() {
        let root = temp_root();
        write(&root, "docs/designs/025-voz.md", "# Diseño 025: voz");
        write(
            &root,
            "docs/designs/025-widgets.md",
            "# Diseño 025: widgets",
        );
        write(
            &root,
            "docs/walkthroughs/WT-1.0.0_01.md",
            "# WT-1.0.0_01: a\n# WT-1.0.0_01: b",
        );
        write(
            &root,
            "docs/walkthroughs/WT-1.0.0_02.md",
            "# WT-1.0.0_01: copia",
        );
        write(&root, "docs/estado.md", "| P1 | a |\n| P1 | b |");
        let problems = check(&root);
        assert_eq!(problems.len(), 4, "{problems:?}");
    }

    #[test]
    fn un_titulo_dentro_de_un_bloque_de_codigo_no_cuenta() {
        assert_eq!(titles("# uno\n```\n# dos\n```"), ["uno"]);
    }
}
