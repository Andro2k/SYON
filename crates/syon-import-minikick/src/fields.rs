//! Lectura tolerante de los campos de un respaldo de MiniKick (ADR-0013): un campo que falta o trae otro tipo no
//! rompe la lectura, solo se trata como ausente. Quien llama decide si la ausencia es un error.

use serde_json::Value;

/// Elementos de un bloque del respaldo: los de una lista o los valores de un objeto. Otro tipo no tiene elementos.
pub(crate) fn items(block: &Value) -> Vec<&Value> {
    match block {
        Value::Array(values) => values.iter().collect(),
        Value::Object(map) => map.values().collect(),
        _ => Vec::new(),
    }
}

/// Texto del campo, recortado; vacío cuenta como ausente. Un número se lee como su texto.
pub(crate) fn text(item: &Value, key: &str) -> Option<String> {
    let text = match item.get(key)? {
        Value::String(text) => text.trim().to_owned(),
        Value::Number(number) => number.to_string(),
        _ => return None,
    };
    (!text.is_empty()).then_some(text)
}

/// Booleano del campo: acepta `true`/`false`, 0/1 y los textos habituales; si falta o no se entiende, `default`.
pub(crate) fn flag(item: &Value, key: &str, default: bool) -> bool {
    match item.get(key) {
        Some(Value::Bool(value)) => *value,
        Some(Value::Number(number)) => number.as_f64().is_some_and(|value| value != 0.0),
        Some(Value::String(text)) => match text.trim().to_lowercase().as_str() {
            "true" | "1" | "yes" | "si" | "sí" => true,
            "false" | "0" | "no" => false,
            _ => default,
        },
        _ => default,
    }
}

/// Número del campo; acepta también un número escrito como texto. Los no finitos cuentan como ausentes.
pub(crate) fn number(item: &Value, key: &str) -> Option<f64> {
    let value = match item.get(key)? {
        Value::Number(number) => number.as_f64()?,
        Value::String(text) => text.trim().parse().ok()?,
        _ => return None,
    };
    value.is_finite().then_some(value)
}

/// Lista de textos del campo: una lista JSON, un texto que contiene una lista JSON (como las guarda SQLite) o un
/// texto separado por comas, punto y coma o saltos de línea. Los elementos vacíos se descartan.
pub(crate) fn string_list(item: &Value, key: &str) -> Vec<String> {
    item.get(key).map(list_of).unwrap_or_default()
}

/// Como [`string_list`], pero un texto suelto no se parte: una expresión regular puede llevar comas. Solo se
/// desenvuelve un texto que sea una lista JSON.
pub(crate) fn raw_list(item: &Value, key: &str) -> Vec<String> {
    match item.get(key) {
        Some(Value::String(text)) => match json_list(text) {
            Some(list) => list,
            None => Some(text.trim().to_owned())
                .filter(|text| !text.is_empty())
                .into_iter()
                .collect(),
        },
        Some(other) => list_of(other),
        None => Vec::new(),
    }
}

fn list_of(value: &Value) -> Vec<String> {
    match value {
        Value::Array(values) => values
            .iter()
            .filter_map(Value::as_str)
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_owned)
            .collect(),
        Value::String(text) => json_list(text).unwrap_or_else(|| {
            text.split([',', ';', '\n'])
                .map(str::trim)
                .filter(|part| !part.is_empty())
                .map(str::to_owned)
                .collect()
        }),
        _ => Vec::new(),
    }
}

fn json_list(text: &str) -> Option<Vec<String>> {
    let text = text.trim();
    if !text.starts_with('[') {
        return None;
    }
    match serde_json::from_str::<Value>(text).ok()? {
        value @ Value::Array(_) => Some(list_of(&value)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn los_bloques_se_leen_como_lista_o_como_objeto() {
        assert_eq!(items(&json!([1, 2])).len(), 2);
        assert_eq!(items(&json!({"a": 1, "b": 2, "c": 3})).len(), 3);
        assert!(items(&json!("texto")).is_empty());
    }

    #[test]
    fn el_texto_se_recorta_y_lo_vacio_no_cuenta() {
        let item = json!({"a": "  hola ", "b": "   ", "c": 7, "d": null});
        assert_eq!(text(&item, "a").as_deref(), Some("hola"));
        assert_eq!(text(&item, "b"), None);
        assert_eq!(text(&item, "c").as_deref(), Some("7"));
        assert_eq!(text(&item, "d"), None);
        assert_eq!(text(&item, "falta"), None);
    }

    #[test]
    fn los_booleanos_aceptan_las_formas_habituales() {
        let item = json!({"a": true, "b": 0, "c": 1, "d": "false", "e": "Sí", "f": "quizá"});
        assert!(flag(&item, "a", false));
        assert!(!flag(&item, "b", true));
        assert!(flag(&item, "c", false));
        assert!(!flag(&item, "d", true));
        assert!(flag(&item, "e", false));
        assert!(flag(&item, "f", true));
        assert!(!flag(&item, "falta", false));
    }

    #[test]
    fn los_numeros_aceptan_texto_y_descartan_lo_no_finito() {
        let item = json!({"a": 2.5, "b": " 40 ", "c": "x", "d": true});
        assert_eq!(number(&item, "a"), Some(2.5));
        assert_eq!(number(&item, "b"), Some(40.0));
        assert_eq!(number(&item, "c"), None);
        assert_eq!(number(&item, "d"), None);
    }

    #[test]
    fn las_listas_vienen_como_lista_json_texto_json_o_texto_separado() {
        let item = json!({
            "a": ["uno", " dos ", ""],
            "b": "[\"tres\", \"cuatro\"]",
            "c": "cinco, seis;siete\nocho",
            "d": 3,
        });
        assert_eq!(string_list(&item, "a"), ["uno", "dos"]);
        assert_eq!(string_list(&item, "b"), ["tres", "cuatro"]);
        assert_eq!(string_list(&item, "c"), ["cinco", "seis", "siete", "ocho"]);
        assert!(string_list(&item, "d").is_empty());
        assert!(string_list(&item, "falta").is_empty());
    }

    #[test]
    fn un_texto_suelto_no_se_parte_si_puede_ser_una_expresion_regular() {
        let item = json!({"a": "hola{1,3}|adios", "b": "[\"x\", \"y\"]", "c": ""});
        assert_eq!(raw_list(&item, "a"), ["hola{1,3}|adios"]);
        assert_eq!(raw_list(&item, "b"), ["x", "y"]);
        assert!(raw_list(&item, "c").is_empty());
    }
}
