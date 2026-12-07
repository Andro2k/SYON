//! Lectura del script del reproductor de YouTube (diseño 011, D10, y ADR-0037).
//!
//! El reproductor incrustado devuelve direcciones de audio con la firma cifrada (`signatureCipher`)
//! y un parámetro de ralentización `n` que hay que reescribir; las dos transformaciones están en el
//! script del reproductor, que YouTube cambia cada pocas semanas. Este módulo **no ejecuta el
//! script entero**: busca en su texto, por su forma, las dos funciones y lo que cada una necesita,
//! y solo eso se evalúa en el motor de [`crate::js`].
//!
//! Se escribió desde el comportamiento descrito en el diseño 011 y se prueba con scripts
//! sintéticos: **no se ha contrastado con un script real de YouTube** (P66). Lo que no se encuentra
//! no es un fallo del módulo: [`PlayerScript`] anota qué piezas faltan, el cliente lo dice con un
//! error claro y el resultado se recuerda por identificador de reproductor para no insistir hasta
//! que YouTube publique otro.

use crate::js;
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use syon_app::TrackSourceError;

/// Nombre con que el motor llama a la función de la firma.
const SIGNATURE_ENTRY: &str = "syon_signature";
/// Nombre con que el motor llama a la función del parámetro `n`.
const NSIG_ENTRY: &str = "syon_nsig";
/// Valor de prueba con que se comprueba, al leer el script, que la función de `n` funciona.
const NSIG_PROBE: &str = "T2xqrD1l9GaHMjN7";
/// Cuántas veces se busca en el script una definición que la función de `n` necesita y no está.
const MAX_DEPENDENCIES: usize = 12;
/// Cuánto tiempo se fía el cliente del identificador del reproductor que averiguó.
const PLAYER_ID_TTL: Duration = Duration::from_secs(60 * 60);
/// Marca con que las funciones de `n` de YouTube dicen que fallaron en lugar de lanzar un error.
const NSIG_FAILURE_MARK: &str = "enhanced_except";

/// Lo que se pudo leer de un script del reproductor.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct PlayerScript {
    /// `signatureTimestamp`, que YouTube pide en la petición del reproductor para devolver una
    /// firma que este script sepa descifrar.
    signature_timestamp: Option<u64>,
    /// Programa que define [`SIGNATURE_ENTRY`], si se encontró la función de la firma.
    signature: Option<String>,
    /// Programa que define [`NSIG_ENTRY`], si se encontró y funcionó la función de `n`.
    nsig: Option<String>,
}

impl PlayerScript {
    /// Lee el texto de un script. Es síncrono y pesado (analiza megabytes y ejecuta JavaScript
    /// para probar la función de `n`): se llama desde `spawn_blocking`.
    pub(crate) fn parse(source: &str) -> Self {
        Self {
            signature_timestamp: find_signature_timestamp(source),
            signature: find_signature_program(source),
            nsig: find_nsig_program(source),
        }
    }

    pub(crate) fn signature_timestamp(&self) -> Option<u64> {
        self.signature_timestamp
    }

    /// Qué piezas no se encontraron, para el registro.
    pub(crate) fn missing(&self) -> Vec<&'static str> {
        let mut missing = Vec::new();
        if self.signature_timestamp.is_none() {
            missing.push("signatureTimestamp");
        }
        if self.signature.is_none() {
            missing.push("la función de la firma");
        }
        if self.nsig.is_none() {
            missing.push("la función del parámetro n");
        }
        missing
    }

    /// Descifra una firma. Falla si el script no tenía la función o si esta falló.
    pub(crate) async fn decipher(&self, signature: &str) -> Result<String, TrackSourceError> {
        let program = self.signature.clone().ok_or_else(|| {
            TrackSourceError::Unavailable(
                "no se pudo leer la firma del script del reproductor".into(),
            )
        })?;
        let signature = signature.to_owned();
        let out = run(program, SIGNATURE_ENTRY, signature).await?;
        if out.is_empty() {
            return Err(TrackSourceError::Unavailable(
                "la firma descifrada salió vacía".into(),
            ));
        }
        Ok(out)
    }

    /// Reescribe el parámetro `n` de una dirección de audio.
    pub(crate) async fn transform_n(&self, n: &str) -> Result<String, TrackSourceError> {
        let program = self.nsig.clone().ok_or_else(|| {
            TrackSourceError::Unavailable(
                "no se pudo leer el parámetro n del script del reproductor".into(),
            )
        })?;
        let out = run(program, NSIG_ENTRY, n.to_owned()).await?;
        if out.is_empty() || out.contains(NSIG_FAILURE_MARK) {
            return Err(TrackSourceError::Unavailable(
                "el script del reproductor no transformó el parámetro n".into(),
            ));
        }
        Ok(out)
    }
}

/// Ejecuta una función del motor fuera del runtime asíncrono.
async fn run(
    program: String,
    entry: &'static str,
    argument: String,
) -> Result<String, TrackSourceError> {
    tokio::task::spawn_blocking(move || js::call_function(&program, entry, &argument))
        .await
        .map_err(|_| TrackSourceError::Unavailable("el motor de JavaScript se detuvo".into()))?
        .map_err(|message| {
            TrackSourceError::Unavailable(format!("el script del reproductor falló: {message}"))
        })
}

/// Lo que se recuerda del reproductor actual de YouTube, en memoria: su identificador (una hora) y
/// su script ya leído, con lo que falte. Cambiar de identificador suelta el script anterior.
#[derive(Debug, Default)]
pub(crate) struct ScriptStore {
    state: Mutex<StoreState>,
}

#[derive(Debug, Default)]
struct StoreState {
    player_id: Option<(Instant, String)>,
    script: Option<(String, Arc<PlayerScript>)>,
}

impl ScriptStore {
    /// El identificador del reproductor, si se averiguó hace menos de [`PLAYER_ID_TTL`].
    pub(crate) fn fresh_player_id(&self) -> Option<String> {
        let state = self.state.lock().ok()?;
        let (at, id) = state.player_id.as_ref()?;
        (at.elapsed() < PLAYER_ID_TTL).then(|| id.clone())
    }

    pub(crate) fn set_player_id(&self, id: String) {
        if let Ok(mut state) = self.state.lock() {
            state.player_id = Some((Instant::now(), id));
        }
    }

    /// El script ya leído de ese reproductor, si es el que se recuerda.
    pub(crate) fn script_of(&self, player_id: &str) -> Option<Arc<PlayerScript>> {
        let state = self.state.lock().ok()?;
        let (id, script) = state.script.as_ref()?;
        (id == player_id).then(|| Arc::clone(script))
    }

    pub(crate) fn set_script(&self, player_id: String, script: Arc<PlayerScript>) {
        if let Ok(mut state) = self.state.lock() {
            state.script = Some((player_id, script));
        }
    }
}

/// El identificador del reproductor (ocho caracteres hexadecimales) que dice la página
/// `iframe_api`: aparece en la ruta `…/s/player/<id>/…`, con las barras escapadas o sin escapar.
pub(crate) fn player_id_from(page: &str) -> Option<String> {
    for (at, _) in page.match_indices("player") {
        let rest = &page[at + "player".len()..];
        let rest = rest
            .strip_prefix("\\/")
            .or_else(|| rest.strip_prefix('/'))?;
        let id = rest.get(..8)?;
        let after = rest.get(8..)?;
        if id.bytes().all(|b| b.is_ascii_hexdigit())
            && (after.starts_with('/') || after.starts_with("\\/"))
        {
            return Some(id.to_ascii_lowercase());
        }
    }
    None
}

// ---------------------------------------------------------------------------------------------
// Búsqueda en el texto del script
// ---------------------------------------------------------------------------------------------

fn is_ident(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'$'
}

/// `signatureTimestamp` o `sts` seguidos de `:` o `=` y de un número de al menos cuatro cifras.
fn find_signature_timestamp(source: &str) -> Option<u64> {
    for marker in ["signatureTimestamp", "sts"] {
        for (at, _) in source.match_indices(marker) {
            let before_ok = at == 0 || !is_ident(source.as_bytes()[at - 1]);
            if !before_ok {
                continue;
            }
            let rest = source[at + marker.len()..].trim_start_matches([' ', '"']);
            let Some(rest) = rest.strip_prefix([':', '=']) else {
                continue;
            };
            let digits: String = rest
                .trim_start()
                .chars()
                .take_while(char::is_ascii_digit)
                .collect();
            if digits.len() >= 4
                && let Ok(value) = digits.parse()
            {
                return Some(value);
            }
        }
    }
    None
}

/// La función de la firma: la que hace `a=a.split("")`, aplica operaciones de un objeto auxiliar
/// y termina en `a.join("")`. Devuelve un programa que define [`SIGNATURE_ENTRY`] con el objeto
/// auxiliar incluido.
fn find_signature_program(source: &str) -> Option<String> {
    let bytes = source.as_bytes();
    for (split_at, _) in source.match_indices(".split(\"\")") {
        let arg_start = ident_start(bytes, split_at);
        if arg_start == split_at {
            continue;
        }
        let arg = &source[arg_start..split_at];
        // `function(a){a=a.split("")`, con o sin nombre.
        let head = format!("({arg}){{{arg}=");
        let before = &source[..arg_start];
        let Some(paren_at) = before.len().checked_sub(head.len()) else {
            continue;
        };
        if !before.ends_with(&head) {
            continue;
        }
        if function_keyword_before(&source[..paren_at]).is_none() {
            continue;
        }
        let brace = paren_at + head.find('{')?;
        let end = skip_balanced(bytes, brace)?;
        let body = &source[brace..end];
        if !body.contains(".join(\"\")") {
            continue;
        }
        let after_split = &source[split_at + ".split(\"\")".len()..];
        let helper = after_split
            .strip_prefix(';')
            .map(helper_name)
            .filter(|name| !name.is_empty() && name != arg);
        let mut program = String::new();
        if let Some(helper) = helper {
            program.push_str(&find_object_definition(source, &helper)?);
            program.push('\n');
        }
        program.push_str(&format!("function {SIGNATURE_ENTRY}({arg}){body}\n"));
        return Some(program);
    }
    None
}

/// El nombre antes del primer `.` de una sentencia (`Xy.ab(a,3)` da `Xy`).
fn helper_name(statement: &str) -> String {
    let name: String = statement
        .bytes()
        .take_while(|byte| is_ident(*byte))
        .map(char::from)
        .collect();
    if statement[name.len()..].starts_with('.') {
        name
    } else {
        String::new()
    }
}

/// Dónde empieza la palabra `function` que cierra `head`, con un nombre opcional entre medias.
fn function_keyword_before(head: &str) -> Option<usize> {
    let trimmed = head.trim_end();
    if let Some(start) = trimmed.strip_suffix("function") {
        return Some(start.len());
    }
    let without_name = trimmed.trim_end_matches(|c: char| c.is_ascii() && is_ident(c as u8));
    let without_name = without_name.trim_end();
    without_name.strip_suffix("function").map(str::len)
}

/// Inicio del identificador que termina en `end`.
fn ident_start(bytes: &[u8], end: usize) -> usize {
    let mut start = end;
    while start > 0 && is_ident(bytes[start - 1]) {
        start -= 1;
    }
    start
}

/// `var NAME={…};` con el objeto literal de `NAME`, que es el objeto auxiliar de la firma.
fn find_object_definition(source: &str, name: &str) -> Option<String> {
    let bytes = source.as_bytes();
    for marker in [format!("var {name}={{"), format!("{name}={{")] {
        for (at, _) in source.match_indices(&marker) {
            if at > 0 && marker.as_bytes()[0] != b'v' && is_ident(bytes[at - 1]) {
                continue;
            }
            let brace = at + marker.len() - 1;
            let end = skip_balanced(bytes, brace)?;
            return Some(format!("var {name}={};", &source[brace..end]));
        }
    }
    None
}

/// La función del parámetro `n`: la que el script llama con el valor de `.get("n")`. Devuelve un
/// programa que define [`NSIG_ENTRY`], con las definiciones que le faltaban, y comprobado con un
/// valor de prueba.
fn find_nsig_program(source: &str) -> Option<String> {
    let name = nsig_function_name(source)?;
    let (params, body) = find_function(source, &name)?;
    let mut program = format!(
        "var syon_nsig_impl=function({params}){body};\nfunction {NSIG_ENTRY}(v){{return syon_nsig_impl(v)}}\n"
    );
    for _ in 0..MAX_DEPENDENCIES {
        match js::call_function(&program, NSIG_ENTRY, NSIG_PROBE) {
            Ok(out) if out != NSIG_PROBE && !out.contains(NSIG_FAILURE_MARK) => {
                return Some(program);
            }
            Ok(_) => return None,
            Err(message) => {
                let missing = missing_identifier(&message)?;
                let definition = find_global_definition(source, &missing)?;
                program = format!("{definition}\n{program}");
            }
        }
    }
    None
}

/// El nombre de la función de `n`, leído de la llamada que sigue a `.get("n")`:
/// `b=NOMBRE[0](b)` (con `var NOMBRE=[Funcion]`) o `b=NOMBRE(b)`.
fn nsig_function_name(source: &str) -> Option<String> {
    for (at, _) in source.match_indices(".get(\"n\")") {
        let window_end = (at + 160).min(source.len());
        let window = source.get(at..window_end).unwrap_or_default();
        let Some((name, index)) = call_after_assignment(window) else {
            continue;
        };
        return match index {
            Some(index) => array_element(source, &name, index),
            None => Some(name),
        };
    }
    None
}

/// En `window`, la primera asignación `x=NOMBRE[N](` o `x=NOMBRE(`.
fn call_after_assignment(window: &str) -> Option<(String, Option<usize>)> {
    let bytes = window.as_bytes();
    for (at, _) in window.match_indices('=') {
        if matches!(bytes.get(at + 1), Some(b'='))
            || (at > 0 && matches!(bytes[at - 1], b'=' | b'!' | b'<' | b'>'))
        {
            continue;
        }
        let rest = &window[at + 1..];
        let name: String = rest
            .bytes()
            .take_while(|b| is_ident(*b))
            .map(char::from)
            .collect();
        if name.is_empty() {
            continue;
        }
        let after = &rest[name.len()..];
        if after.starts_with('(') {
            return Some((name, None));
        }
        if let Some(inner) = after.strip_prefix('[') {
            let digits: String = inner.chars().take_while(char::is_ascii_digit).collect();
            if !digits.is_empty() && inner[digits.len()..].starts_with("](") {
                return Some((name, digits.parse().ok()));
            }
        }
    }
    None
}

/// El elemento `index` de `var NOMBRE=[a,b,c]`.
fn array_element(source: &str, name: &str, index: usize) -> Option<String> {
    let bytes = source.as_bytes();
    for marker in [format!("var {name}=["), format!("{name}=[")] {
        for (at, _) in source.match_indices(&marker) {
            if marker.as_bytes()[0] != b'v' && at > 0 && is_ident(bytes[at - 1]) {
                continue;
            }
            let open = at + marker.len() - 1;
            let end = skip_balanced(bytes, open)?;
            let inside = &source[open + 1..end - 1];
            let element = inside.split(',').nth(index)?.trim();
            if !element.is_empty() && element.bytes().all(is_ident) {
                return Some(element.to_owned());
            }
        }
    }
    None
}

/// Los parámetros y el cuerpo (con llaves) de `NOMBRE=function(…){…}` o `function NOMBRE(…){…}`.
fn find_function(source: &str, name: &str) -> Option<(String, String)> {
    let bytes = source.as_bytes();
    for marker in [format!("{name}=function("), format!("function {name}(")] {
        for (at, _) in source.match_indices(&marker) {
            if at > 0 && (is_ident(bytes[at - 1]) || bytes[at - 1] == b'.') {
                continue;
            }
            let params_start = at + marker.len();
            let params_end = source[params_start..].find(')')? + params_start;
            let params = &source[params_start..params_end];
            let brace = source[params_end..].find('{')? + params_end;
            if !source[params_end + 1..brace].trim().is_empty() {
                continue;
            }
            let end = skip_balanced(bytes, brace)?;
            return Some((params.to_owned(), source[brace..end].to_owned()));
        }
    }
    None
}

/// El identificador que QuickJS dice que no está definido (`'x' is not defined`).
fn missing_identifier(message: &str) -> Option<String> {
    let before = message.split(" is not defined").next()?;
    if before.len() == message.len() {
        return None;
    }
    let name = before.trim().trim_matches('\'').trim_matches('"');
    (!name.is_empty() && name.bytes().all(is_ident)).then(|| name.to_owned())
}

/// La definición global de `name` (`function name(…){…}` o `var name=…;`).
fn find_global_definition(source: &str, name: &str) -> Option<String> {
    let bytes = source.as_bytes();
    let function_marker = format!("function {name}(");
    for (at, _) in source.match_indices(&function_marker) {
        if at > 0 && (is_ident(bytes[at - 1]) || bytes[at - 1] == b'.') {
            continue;
        }
        let brace = source[at..].find('{')? + at;
        let end = skip_balanced(bytes, brace)?;
        return Some(source[at..end].to_owned());
    }
    for marker in [format!("var {name}="), format!("{name}=")] {
        for (at, _) in source.match_indices(&marker) {
            let starts_with_var = marker.starts_with("var ");
            if !starts_with_var && at > 0 && (is_ident(bytes[at - 1]) || bytes[at - 1] == b'.') {
                continue;
            }
            if bytes.get(at + marker.len()) == Some(&b'=') {
                continue;
            }
            let end = expression_end(bytes, at + marker.len())?;
            let value = source[at + marker.len()..end].trim();
            if value.is_empty() {
                continue;
            }
            return Some(format!("var {name}={value};"));
        }
    }
    None
}

// ---------------------------------------------------------------------------------------------
// Un recorrido mínimo de JavaScript: cadenas, comentarios y expresiones regulares
// ---------------------------------------------------------------------------------------------

/// Lo que se saltó con [`skip_literal`].
struct Skipped {
    /// Dónde sigue el código.
    next: usize,
    /// Verdadero si era un valor (cadena o expresión regular) y falso si era un comentario, que no
    /// cuenta como «lo último escrito» para decidir si una `/` abre una expresión regular.
    is_value: bool,
}

/// Si en `at` empieza una cadena, un comentario o una expresión regular, la salta y devuelve dónde
/// sigue el código. `Ok(None)` si ahí no empieza nada de eso y `Err` si no termina.
fn skip_literal(bytes: &[u8], at: usize, previous: u8) -> Result<Option<Skipped>, ()> {
    let value = |next| {
        Ok(Some(Skipped {
            next,
            is_value: true,
        }))
    };
    let comment = |next| {
        Ok(Some(Skipped {
            next,
            is_value: false,
        }))
    };
    match bytes[at] {
        quote @ (b'"' | b'\'' | b'`') => {
            let mut index = at + 1;
            while index < bytes.len() {
                match bytes[index] {
                    b'\\' => index += 2,
                    byte if byte == quote => return value(index + 1),
                    _ => index += 1,
                }
            }
            Err(())
        }
        b'/' => match bytes.get(at + 1) {
            Some(b'/') => comment(
                bytes[at..]
                    .iter()
                    .position(|byte| *byte == b'\n')
                    .map_or(bytes.len(), |offset| at + offset),
            ),
            Some(b'*') => match bytes[at + 2..].windows(2).position(|pair| pair == b"*/") {
                Some(offset) => comment(at + 2 + offset + 2),
                None => Err(()),
            },
            _ if regex_can_start_after(previous) => {
                let mut index = at + 1;
                let mut in_class = false;
                while index < bytes.len() {
                    match bytes[index] {
                        b'\\' => index += 2,
                        b'[' => {
                            in_class = true;
                            index += 1;
                        }
                        b']' => {
                            in_class = false;
                            index += 1;
                        }
                        b'/' if !in_class => {
                            index += 1;
                            while bytes
                                .get(index)
                                .is_some_and(|byte| byte.is_ascii_alphabetic())
                            {
                                index += 1;
                            }
                            return value(index);
                        }
                        b'\n' => return Err(()),
                        _ => index += 1,
                    }
                }
                Err(())
            }
            _ => Ok(None),
        },
        _ => Ok(None),
    }
}

/// Después de estos caracteres, una `/` abre una expresión regular y no es una división.
fn regex_can_start_after(previous: u8) -> bool {
    matches!(
        previous,
        b'(' | b','
            | b'='
            | b':'
            | b'['
            | b'!'
            | b'&'
            | b'|'
            | b'?'
            | b'{'
            | b'}'
            | b';'
            | b'+'
            | b'-'
            | b'*'
            | b'%'
            | b'<'
            | b'>'
            | b'~'
            | b'^'
    )
}

/// Dado el índice de un `{`, `[` o `(`, el índice siguiente a su cierre, sin contar lo que haya
/// dentro de cadenas, comentarios o expresiones regulares. Las plantillas con `${}` anidadas no
/// se entienden: no aparecen en el código que se busca.
fn skip_balanced(bytes: &[u8], open_at: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut index = open_at;
    let mut previous = b'{';
    while index < bytes.len() {
        if let Some(skipped) = skip_literal(bytes, index, previous).ok()? {
            if skipped.is_value {
                previous = b'"';
            }
            index = skipped.next;
            continue;
        }
        let byte = bytes[index];
        match byte {
            b'{' | b'[' | b'(' => depth += 1,
            b'}' | b']' | b')' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(index + 1);
                }
            }
            _ => {}
        }
        if !byte.is_ascii_whitespace() {
            previous = byte;
        }
        index += 1;
    }
    None
}

/// Dónde termina la expresión que empieza en `start`: en el primer `;`, `,` o cierre sin abrir.
fn expression_end(bytes: &[u8], start: usize) -> Option<usize> {
    let mut index = start;
    let mut previous = b'=';
    while index < bytes.len() {
        if let Some(skipped) = skip_literal(bytes, index, previous).ok()? {
            if skipped.is_value {
                previous = b'"';
            }
            index = skipped.next;
            continue;
        }
        let byte = bytes[index];
        match byte {
            b';' | b',' | b'}' | b')' | b']' => return Some(index),
            b'{' | b'[' | b'(' => {
                index = skip_balanced(bytes, index)?;
                previous = b')';
                continue;
            }
            _ => {}
        }
        if !byte.is_ascii_whitespace() {
            previous = byte;
        }
        index += 1;
    }
    Some(index)
}

#[cfg(test)]
mod tests;
