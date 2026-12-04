//! Preparación del texto antes de sintetizar: cifras en palabras y frases (diseño 012, apartado 5).
//! Todo aquí es puro: no toca el modelo ni el disco.

/// Cifra más alta que se convierte en palabras; una mayor se deja como está.
const MAX_SPELLED: u64 = 999_999_999_999;

const UNITS: [&str; 30] = [
    "cero",
    "uno",
    "dos",
    "tres",
    "cuatro",
    "cinco",
    "seis",
    "siete",
    "ocho",
    "nueve",
    "diez",
    "once",
    "doce",
    "trece",
    "catorce",
    "quince",
    "dieciséis",
    "diecisiete",
    "dieciocho",
    "diecinueve",
    "veinte",
    "veintiuno",
    "veintidós",
    "veintitrés",
    "veinticuatro",
    "veinticinco",
    "veintiséis",
    "veintisiete",
    "veintiocho",
    "veintinueve",
];
const TENS: [&str; 10] = [
    "",
    "",
    "",
    "treinta",
    "cuarenta",
    "cincuenta",
    "sesenta",
    "setenta",
    "ochenta",
    "noventa",
];
const HUNDREDS: [&str; 10] = [
    "",
    "ciento",
    "doscientos",
    "trescientos",
    "cuatrocientos",
    "quinientos",
    "seiscientos",
    "setecientos",
    "ochocientos",
    "novecientos",
];

/// Cómo termina una cifra cuya última palabra es «uno».
#[derive(Clone, Copy, PartialEq, Eq)]
enum One {
    /// «uno», si no la sigue ninguna palabra.
    Plain,
    /// «un», delante de un nombre masculino o de «mil» y «millones».
    Short,
    /// «una», delante de un nombre que acaba en «a».
    Feminine,
}

/// Sustituye por palabras españolas los enteros del texto, con o sin puntos de millar (`1.250` y
/// `1250` pasan a «mil doscientos cincuenta»). Los decimales (`3,5`), los porcentajes (`15%`), las
/// horas (`21:30`), las fechas y lo pegado a letras (`10k`) se dejan al modelo, que los lee bien.
pub(crate) fn spell_integers(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len() + 16);
    let mut i = 0;
    while i < chars.len() {
        if !chars[i].is_ascii_digit() {
            out.push(chars[i]);
            i += 1;
            continue;
        }
        let end = number_end(&chars, i);
        match spelled(&chars, i, end) {
            Some(words) => out.push_str(&words),
            None => out.extend(&chars[i..end]),
        }
        i = end;
    }
    out
}

/// Fin (exclusivo) del número que empieza en `start`: dígitos y grupos `.ddd` de millar. Si la
/// primera tanda tiene más de tres dígitos no admite puntos de millar.
fn number_end(chars: &[char], start: usize) -> usize {
    let mut end = start;
    while end < chars.len() && chars[end].is_ascii_digit() {
        end += 1;
    }
    if end - start > 3 {
        return end;
    }
    while end + 3 < chars.len()
        && chars[end] == '.'
        && chars[end + 1..end + 4].iter().all(char::is_ascii_digit)
        && !chars.get(end + 4).is_some_and(char::is_ascii_digit)
    {
        end += 4;
    }
    end
}

/// Las palabras del número `chars[start..end]`, o `None` si hay que dejarlo como está.
fn spelled(chars: &[char], start: usize, end: usize) -> Option<String> {
    let digits: String = chars[start..end].iter().filter(|c| **c != '.').collect();
    if digits.len() > 1 && digits.starts_with('0') {
        return None;
    }
    let value: u64 = digits.parse().ok().filter(|v| *v <= MAX_SPELLED)?;

    let before = start.checked_sub(1).map(|i| chars[i]);
    let before_before = start.checked_sub(2).map(|i| chars[i]);
    if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
        return None;
    }
    if before.is_some_and(is_glue) && before_before.is_some_and(|c| c.is_ascii_digit()) {
        return None;
    }
    let after = chars.get(end).copied();
    if after.is_some_and(|c| c.is_alphabetic() || matches!(c, '%' | 'º' | 'ª' | '°' | '_')) {
        return None;
    }
    if after.is_some_and(is_glue) && chars.get(end + 1).is_some_and(char::is_ascii_digit) {
        return None;
    }
    Some(words(value, one_form(chars, end)))
}

/// Separadores que, entre dos cifras, forman un decimal, una hora o una fecha.
fn is_glue(c: char) -> bool {
    matches!(c, ',' | '.' | ':' | '/' | '-')
}

/// Qué forma de «uno» pide la palabra que sigue al número, si la hay.
fn one_form(chars: &[char], end: usize) -> One {
    let mut i = end;
    if chars.get(i) == Some(&' ') {
        i += 1;
    }
    let word: String = chars[i.min(chars.len())..]
        .iter()
        .take_while(|c| c.is_alphabetic())
        .collect();
    if word.is_empty() || i == end {
        One::Plain
    } else if word.ends_with('a') || word.ends_with("as") {
        One::Feminine
    } else {
        One::Short
    }
}

/// El número en palabras. `one` solo importa si termina en uno.
fn words(value: u64, one: One) -> String {
    let millions = value / 1_000_000;
    let rest = value % 1_000_000;
    let mut parts: Vec<String> = Vec::new();
    if millions == 1 {
        parts.push("un millón".into());
    } else if millions > 1 {
        parts.push(format!("{} millones", below_million(millions, One::Short)));
    }
    if rest > 0 || millions == 0 {
        parts.push(below_million(rest, one));
    }
    parts.join(" ")
}

/// Un número de 0 a 999 999.
fn below_million(value: u64, one: One) -> String {
    let thousands = value / 1000;
    let rest = value % 1000;
    let mut parts: Vec<String> = Vec::new();
    match thousands {
        0 => {}
        1 => parts.push("mil".into()),
        n => parts.push(format!("{} mil", below_thousand(n, One::Short))),
    }
    if rest > 0 || value == 0 {
        parts.push(below_thousand(rest, one));
    }
    parts.join(" ")
}

/// Un número de 0 a 999.
fn below_thousand(value: u64, one: One) -> String {
    if value == 100 {
        return "cien".into();
    }
    let hundreds = (value / 100) as usize;
    let rest = (value % 100) as usize;
    let mut parts: Vec<String> = Vec::new();
    if hundreds > 0 {
        parts.push(HUNDREDS[hundreds].into());
    }
    if rest > 0 || value == 0 {
        parts.push(below_hundred(rest, one));
    }
    parts.join(" ")
}

/// Un número de 0 a 99.
fn below_hundred(value: usize, one: One) -> String {
    let ends_in_one = value % 10 == 1 && value != 11;
    if value < 30 {
        let word = UNITS[value];
        return if ends_in_one {
            with_one(word, one)
        } else {
            word.into()
        };
    }
    let (tens, unit) = (value / 10, value % 10);
    if unit == 0 {
        TENS[tens].into()
    } else if unit == 1 {
        format!("{} y {}", TENS[tens], with_one("uno", one))
    } else {
        format!("{} y {}", TENS[tens], UNITS[unit])
    }
}

/// Cambia el «uno» final de `word` por la forma que pide `one`.
fn with_one(word: &str, one: One) -> String {
    match one {
        One::Plain => word.into(),
        One::Short => match word.strip_suffix("iuno") {
            Some(stem) => format!("{stem}iún"),
            None => "un".into(),
        },
        One::Feminine => match word.strip_suffix("uno") {
            Some(stem) => format!("{stem}una"),
            None => word.into(),
        },
    }
}

/// Parte el texto en frases por `.`, `!`, `?` y saltos de línea, y los trozos de más de
/// `max_chars` caracteres, por el último espacio o coma que quepa. Cada trozo conserva su
/// puntuación final. No devuelve trozos sin letras ni cifras.
pub(crate) fn split_chunks(text: &str, max_chars: usize) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut sentences: Vec<String> = Vec::new();
    let mut current = String::new();
    for (i, &c) in chars.iter().enumerate() {
        if c == '\n' || c == '\r' {
            flush(&mut sentences, &mut current);
            continue;
        }
        current.push(c);
        let ends = match c {
            '!' | '?' => true,
            // Un punto entre dos cifras es de un decimal, no de una frase.
            '.' => {
                let prev_digit = i > 0 && chars[i - 1].is_ascii_digit();
                let next_digit = chars.get(i + 1).is_some_and(char::is_ascii_digit);
                !(prev_digit && next_digit)
            }
            _ => false,
        };
        // Los signos repetidos («...», «?!») se quedan con su frase.
        let continues = chars
            .get(i + 1)
            .is_some_and(|n| matches!(n, '.' | '!' | '?'));
        if ends && !continues {
            flush(&mut sentences, &mut current);
        }
    }
    flush(&mut sentences, &mut current);
    sentences
        .into_iter()
        .flat_map(|sentence| wrap(&sentence, max_chars))
        .collect()
}

fn flush(sentences: &mut Vec<String>, current: &mut String) {
    let trimmed = current.trim();
    if trimmed.chars().any(char::is_alphanumeric) {
        sentences.push(trimmed.to_owned());
    }
    current.clear();
}

/// Parte una frase en trozos de como mucho `max_chars` caracteres.
fn wrap(sentence: &str, max_chars: usize) -> Vec<String> {
    let max_chars = max_chars.max(1);
    let mut chunks = Vec::new();
    let mut rest: Vec<char> = sentence.chars().collect();
    while rest.len() > max_chars {
        let window = &rest[..max_chars];
        // Corta tras la última coma o antes del último espacio; sin ninguno, corta en seco.
        let cut = window
            .iter()
            .rposition(|c| *c == ',')
            .map(|i| i + 1)
            .or_else(|| window.iter().rposition(|c| c.is_whitespace()))
            .filter(|cut| *cut > 0)
            .unwrap_or(max_chars);
        let head: String = rest[..cut].iter().collect();
        push_chunk(&mut chunks, &head);
        rest.drain(..cut);
        while rest.first().is_some_and(|c| c.is_whitespace()) {
            rest.remove(0);
        }
    }
    let tail: String = rest.iter().collect();
    push_chunk(&mut chunks, &tail);
    chunks
}

fn push_chunk(chunks: &mut Vec<String>, chunk: &str) {
    let chunk = chunk.trim();
    if chunk.chars().any(char::is_alphanumeric) {
        chunks.push(chunk.to_owned());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enteros_con_y_sin_puntos_de_millar_pasan_a_palabras() {
        for (input, expected) in [
            ("1.250", "mil doscientos cincuenta"),
            ("1250", "mil doscientos cincuenta"),
            ("12.500", "doce mil quinientos"),
            ("2.000", "dos mil"),
            ("0", "cero"),
            ("7", "siete"),
            ("15", "quince"),
            ("21", "veintiuno"),
            ("30", "treinta"),
            ("31", "treinta y uno"),
            ("100", "cien"),
            ("101", "ciento uno"),
            ("999", "novecientos noventa y nueve"),
            ("1000", "mil"),
            ("2024", "dos mil veinticuatro"),
            ("21000", "veintiún mil"),
            ("31.001", "treinta y un mil uno"),
            ("100.000", "cien mil"),
            ("1.000.000", "un millón"),
            ("2.500.000", "dos millones quinientos mil"),
            ("21.000.000", "veintiún millones"),
            ("1.000.000.000", "mil millones"),
        ] {
            assert_eq!(spell_integers(input), expected, "{input}");
        }
    }

    #[test]
    fn decimales_porcentajes_horas_y_fechas_se_dejan_al_modelo() {
        for input in [
            "3,5",
            "3.5",
            "15%",
            "21:30",
            "12/05/2024",
            "2024-05-01",
            "1.250,5",
            "10k",
            "A4",
            "3D",
            "1º",
            "007",
            "1.25",
            "1000000000000",
        ] {
            assert_eq!(spell_integers(input), input, "{input}");
        }
    }

    #[test]
    fn convierte_cada_cifra_dentro_de_una_frase() {
        assert_eq!(
            spell_integers("Tengo 1250 subs y el 15% de 3,5 horas a las 21:30."),
            "Tengo mil doscientos cincuenta subs y el 15% de 3,5 horas a las 21:30."
        );
        assert_eq!(spell_integers("gané 50€"), "gané cincuenta€");
        assert_eq!(spell_integers("(12)"), "(doce)");
    }

    #[test]
    fn el_uno_toma_la_forma_que_pide_la_palabra_siguiente() {
        assert_eq!(spell_integers("1 euro"), "un euro");
        assert_eq!(spell_integers("1 hora"), "una hora");
        assert_eq!(spell_integers("21 horas"), "veintiuna horas");
        assert_eq!(spell_integers("tengo 1."), "tengo uno.");
        assert_eq!(spell_integers("es el 1"), "es el uno");
        assert_eq!(spell_integers("11 euros"), "once euros");
    }

    #[test]
    fn el_texto_sin_cifras_no_cambia() {
        let text = "Hola, ¿qué tal? ¡Muy bien! ñandú café";
        assert_eq!(spell_integers(text), text);
        assert_eq!(spell_integers(""), "");
    }

    #[test]
    fn divide_por_puntuacion_y_saltos_de_linea() {
        assert_eq!(
            split_chunks("Hola. ¿Qué tal? ¡Bien!\nAdiós", 100),
            ["Hola.", "¿Qué tal?", "¡Bien!", "Adiós"]
        );
    }

    #[test]
    fn un_punto_entre_cifras_no_divide_y_los_signos_repetidos_se_quedan_juntos() {
        assert_eq!(
            split_chunks("Mide 3.5 metros... ¿en serio?!", 100),
            ["Mide 3.5 metros...", "¿en serio?!"]
        );
    }

    #[test]
    fn descarta_los_trozos_sin_letras_ni_cifras() {
        assert!(split_chunks("...", 100).is_empty());
        assert!(split_chunks("  \n ?! \n", 100).is_empty());
        assert!(split_chunks("", 100).is_empty());
    }

    #[test]
    fn parte_los_trozos_largos_por_coma_o_espacio() {
        assert_eq!(
            split_chunks("uno dos tres, cuatro cinco seis siete", 20),
            ["uno dos tres,", "cuatro cinco seis", "siete"]
        );
        for chunk in split_chunks(&"palabra ".repeat(50), 30) {
            assert!(chunk.chars().count() <= 30, "{chunk}");
        }
    }

    #[test]
    fn corta_en_seco_sin_espacios_y_respeta_los_caracteres_multibyte() {
        let chunks = split_chunks(&"ñ".repeat(25), 10);
        assert_eq!(chunks.len(), 3);
        assert!(chunks.iter().all(|c| c.chars().count() <= 10));
        assert_eq!(chunks.concat(), "ñ".repeat(25));
    }
}
