use super::*;
use crate::test_support::PLAYER_SCRIPT as SCRIPT;

/// Un script al que le faltan las piezas: no hay nada que leer.
const EMPTY: &str = "var x = 1; function y(){ return 2 }";

#[test]
fn el_signature_timestamp_se_lee_con_dos_puntos_o_con_igual() {
    assert_eq!(find_signature_timestamp(SCRIPT), Some(20123));
    assert_eq!(find_signature_timestamp("a.sts=19999,b"), Some(19999));
    assert_eq!(find_signature_timestamp("lasts:12345"), None);
    assert_eq!(find_signature_timestamp("signatureTimestamp:12"), None);
    assert_eq!(find_signature_timestamp(EMPTY), None);
}

#[test]
fn el_identificador_del_reproductor_sale_de_la_pagina_con_barras_escapadas_o_no() {
    assert_eq!(
        player_id_from(
            r#"var s="https:\/\/www.youtube.com\/s\/player\/ab12cd34\/www-widgetapi.vflset\/x.js""#
        ),
        Some("ab12cd34".into())
    );
    assert_eq!(
        player_id_from("src=/s/player/0A1b2C3d/base.js"),
        Some("0a1b2c3d".into())
    );
    assert_eq!(player_id_from("player/zzzzzzzz/x"), None);
    assert_eq!(player_id_from("player/ab12/x"), None);
    assert_eq!(player_id_from("nada"), None);
}

#[tokio::test]
async fn la_firma_se_descifra_con_la_funcion_y_el_objeto_auxiliar_del_script() {
    let script = PlayerScript::parse(SCRIPT);
    assert_eq!(script.signature_timestamp(), Some(20123));
    // a b c d e f g h -> intercambia 0 y 3 -> invierte -> quita los dos primeros.
    assert_eq!(script.decipher("abcdefgh").await.as_deref(), Ok("feacbd"));
}

#[tokio::test]
async fn el_parametro_n_se_transforma_y_la_tabla_global_que_necesita_se_encuentra() {
    let script = PlayerScript::parse(SCRIPT);
    assert_eq!(script.transform_n("abc").await.as_deref(), Ok("cbabeta"));
    assert!(script.missing().is_empty(), "{:?}", script.missing());
}

#[tokio::test]
async fn un_script_sin_las_piezas_lo_dice_y_no_descifra_nada() {
    let script = PlayerScript::parse(EMPTY);
    assert_eq!(
        script.missing(),
        [
            "signatureTimestamp",
            "la función de la firma",
            "la función del parámetro n"
        ]
    );
    assert!(matches!(
        script.decipher("abc").await,
        Err(TrackSourceError::Unavailable(message)) if message.contains("firma")
    ));
    assert!(matches!(
        script.transform_n("abc").await,
        Err(TrackSourceError::Unavailable(message)) if message.contains("parámetro n")
    ));
}

#[test]
fn la_funcion_de_la_firma_sin_nombre_ni_objeto_auxiliar_tambien_se_lee() {
    let source = r#"var q=function(x){x=x.split("");x.reverse();return x.join("")};"#;
    let program = find_signature_program(source).unwrap();
    assert_eq!(
        js::call_function(&program, SIGNATURE_ENTRY, "abc").as_deref(),
        Ok("cba")
    );
}

#[test]
fn la_funcion_de_la_firma_con_nombre_propio_se_lee() {
    let source = r#"function Named(s){s=s.split("");Hh.rv(s,1);return s.join("")}
var Hh={rv:function(a){a.reverse()}};"#;
    let program = find_signature_program(source).unwrap();
    assert_eq!(
        js::call_function(&program, SIGNATURE_ENTRY, "xyz").as_deref(),
        Ok("zyx")
    );
}

#[test]
fn un_split_que_no_es_una_firma_no_se_confunde_con_ella() {
    // `a.split("")` dentro de otra función, sin `a=` delante ni `join` final.
    let source = r#"function g(a){var b=a.split("");return b.length}"#;
    assert_eq!(find_signature_program(source), None);
}

#[test]
fn una_funcion_de_n_que_falla_con_su_marca_no_se_da_por_buena() {
    let source = r#"
function Nf(a){return "enhanced_except_X-"+a}
var Arr=[Nf];
function load(a,b){b=a.get("n"))&&(b=Arr[0](b),a.set("n",b))}
"#;
    assert_eq!(find_nsig_program(source), None);
}

#[test]
fn una_funcion_de_n_con_una_dependencia_que_no_esta_en_el_script_no_se_da_por_buena() {
    let source = r#"
function Nf(a){return a+Falta}
var Arr=[Nf];
function load(a,b){b=a.get("n"))&&(b=Arr[0](b),a.set("n",b))}
"#;
    assert_eq!(find_nsig_program(source), None);
}

#[test]
fn la_funcion_de_n_llamada_directamente_se_lee() {
    let source = r#"function Zed(a){return a.split("").reverse().join("")+"!"}
function load(a,b){b=a.get("n"))&&(b=Zed(b),a.set("n",b))}"#;
    let program = find_nsig_program(source).unwrap();
    assert_eq!(
        js::call_function(&program, NSIG_ENTRY, "ab").as_deref(),
        Ok("ba!")
    );
}

#[test]
fn el_recorrido_salta_cadenas_comentarios_y_expresiones_regulares() {
    let source = br#"{ "}" ; '{' ; /* } */ ; // }
 /[}]/.test(x); a = b / c; }"#;
    assert_eq!(skip_balanced(source, 0), Some(source.len()));
    assert_eq!(skip_balanced(b"{ sin cierre ", 0), None);
    assert_eq!(skip_balanced(b"{ \"sin cierre }", 0), None);
}

#[test]
fn el_final_de_una_expresion_respeta_los_parentesis_y_los_corchetes() {
    let source = br#"[1,2,"a,b"].concat(f(1,2)),otra"#;
    let end = expression_end(source, 0).unwrap();
    assert_eq!(&source[..end], br#"[1,2,"a,b"].concat(f(1,2))"#);
}

#[test]
fn el_identificador_que_falta_sale_del_mensaje_de_quickjs() {
    assert_eq!(
        missing_identifier("'Tbl' is not defined"),
        Some("Tbl".into())
    );
    assert_eq!(missing_identifier("Tbl is not defined"), Some("Tbl".into()));
    assert_eq!(missing_identifier("otra cosa"), None);
}

#[test]
fn la_memoria_recuerda_el_identificador_y_el_script_de_un_solo_reproductor() {
    let store = ScriptStore::default();
    assert_eq!(store.fresh_player_id(), None);
    store.set_player_id("aaaaaaaa".into());
    assert_eq!(store.fresh_player_id().as_deref(), Some("aaaaaaaa"));
    assert!(store.script_of("aaaaaaaa").is_none());
    store.set_script("aaaaaaaa".into(), Arc::new(PlayerScript::parse(EMPTY)));
    assert!(store.script_of("aaaaaaaa").is_some());
    assert!(store.script_of("bbbbbbbb").is_none());
    store.set_script("bbbbbbbb".into(), Arc::new(PlayerScript::default()));
    assert!(
        store.script_of("aaaaaaaa").is_none(),
        "el script anterior se suelta"
    );
}
