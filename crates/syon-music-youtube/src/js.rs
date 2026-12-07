//! Motor de JavaScript (QuickJS, con `rquickjs`) para las dos transformaciones del script del
//! reproductor de YouTube: la firma y el parámetro de ralentización `n` (diseño 011, D10, y
//! ADR-0037).
//!
//! Es lo único del crate que ejecuta código que viene de la red, así que se acota: un motor nuevo
//! por llamada, sin ninguna función de red, de archivos ni del sistema (QuickJS no trae ninguna
//! si no se le añade), con tope de memoria, de pila y de tiempo. Es síncrono y pesado: quien lo
//! llama desde código asíncrono lo hace con `spawn_blocking`.

use rquickjs::{Context, Ctx, Function, Runtime};
use std::time::{Duration, Instant};

/// Memoria máxima del motor.
const MEMORY_LIMIT: usize = 64 * 1024 * 1024;
/// Pila máxima del motor.
const STACK_LIMIT: usize = 1024 * 1024;
/// Plazo de una llamada: pasado este tiempo el motor se interrumpe.
const TIME_LIMIT: Duration = Duration::from_secs(5);
/// Bytes que se conservan del mensaje de un fallo del motor.
const MAX_MESSAGE_CHARS: usize = 200;

/// Evalúa `program` (que define `function` como función global) y devuelve `function(argument)`.
/// El fallo trae una línea corta, sin el programa ni el argumento, que pueden llevar datos de la
/// pista.
pub(crate) fn call_function(
    program: &str,
    function: &str,
    argument: &str,
) -> Result<String, String> {
    let runtime =
        Runtime::new().map_err(|_| "no se pudo crear el motor de JavaScript".to_owned())?;
    runtime.set_memory_limit(MEMORY_LIMIT);
    runtime.set_max_stack_size(STACK_LIMIT);
    let started = Instant::now();
    runtime.set_interrupt_handler(Some(Box::new(move || started.elapsed() > TIME_LIMIT)));
    let context = Context::full(&runtime)
        .map_err(|_| "no se pudo crear el motor de JavaScript".to_owned())?;
    context.with(|ctx| {
        let outcome = (|| {
            ctx.eval::<(), _>(program)?;
            let target: Function = ctx.globals().get(function)?;
            target.call::<_, String>((argument,))
        })();
        outcome.map_err(|error| describe(&ctx, &error, started.elapsed() > TIME_LIMIT))
    })
}

/// Una línea para el registro: si fue el plazo, lo dice; si fue una excepción de JavaScript,
/// su mensaje (que viene del script, no del espectador); si no, el error del motor.
fn describe(ctx: &Ctx<'_>, error: &rquickjs::Error, timed_out: bool) -> String {
    if timed_out {
        return "el script tardó demasiado".to_owned();
    }
    let text = if matches!(error, rquickjs::Error::Exception) {
        ctx.catch()
            .as_exception()
            .and_then(|exception| exception.message())
            .unwrap_or_else(|| "excepción de JavaScript".to_owned())
    } else {
        error.to_string()
    };
    text.lines()
        .next()
        .unwrap_or_default()
        .chars()
        .take(MAX_MESSAGE_CHARS)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn llama_a_una_funcion_global_con_un_texto_y_devuelve_el_resultado() {
        let out = call_function(
            r#"function f(a){return a.split("").reverse().join("")}"#,
            "f",
            "abc",
        );
        assert_eq!(out.as_deref(), Ok("cba"));
    }

    #[test]
    fn una_funcion_que_no_existe_es_un_error_y_no_un_panico() {
        let out = call_function("var x = 1;", "f", "abc");
        assert!(out.is_err());
    }

    #[test]
    fn una_excepcion_de_javascript_trae_su_mensaje() {
        let out = call_function(r#"function f(a){throw new Error("fallo claro")}"#, "f", "x");
        assert!(
            out.as_ref().is_err_and(|text| text.contains("fallo claro")),
            "{out:?}"
        );
    }

    #[test]
    fn un_programa_que_no_compila_es_un_error() {
        assert!(call_function("function f(a){", "f", "x").is_err());
    }

    #[test]
    fn un_bucle_infinito_se_interrumpe_por_el_plazo() {
        let started = Instant::now();
        let out = call_function("function f(a){while(true){}}", "f", "x");
        assert_eq!(out, Err("el script tardó demasiado".to_owned()));
        assert!(started.elapsed() < TIME_LIMIT + Duration::from_secs(5));
    }

    #[test]
    fn pedir_demasiada_memoria_es_un_error() {
        let out = call_function(r#"function f(a){var s="x";while(true){s=s+s}}"#, "f", "x");
        assert!(out.is_err());
    }

    #[test]
    fn el_motor_no_trae_funciones_de_red_ni_de_archivos() {
        let program = r#"function f(a){
            var names = ["fetch","XMLHttpRequest","require","process","std","os","import","WebSocket","Deno"];
            var found = [];
            for (var i = 0; i < names.length; i++) {
                if (typeof globalThis[names[i]] !== "undefined") found.push(names[i]);
            }
            return found.join(",");
        }"#;
        assert_eq!(call_function(program, "f", "x").as_deref(), Ok(""));
    }

    #[test]
    fn cada_llamada_usa_un_motor_nuevo_sin_estado_compartido() {
        let program = "var n = 0; function f(a){ n = n + 1; return String(n) }";
        assert_eq!(call_function(program, "f", "x").as_deref(), Ok("1"));
        assert_eq!(call_function(program, "f", "x").as_deref(), Ok("1"));
    }
}
