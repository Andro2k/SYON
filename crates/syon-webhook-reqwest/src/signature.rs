//! Firma HMAC-SHA256 de las cargas genéricas.

use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;
use std::fmt::Write;

type HmacSha256 = Hmac<Sha256>;

/// HMAC-SHA256 de `data` con `key`, en hexadecimal minúscula.
pub(crate) fn hmac_sha256_hex(key: &[u8], data: &[u8]) -> String {
    let mut mac =
        HmacSha256::new_from_slice(key).expect("HMAC acepta claves de cualquier longitud");
    mac.update(data);
    let bytes = mac.finalize().into_bytes();
    bytes
        .iter()
        .fold(String::with_capacity(bytes.len() * 2), |mut out, byte| {
            let _ = write!(out, "{byte:02x}");
            out
        })
}

/// Valor de `X-SYON-Signature-256`: HMAC-SHA256 de `"<timestamp>." + cuerpo`, en hexadecimal.
pub(crate) fn sign_payload(secret: &str, timestamp_ms: i64, body: &[u8]) -> String {
    let mut data = format!("{timestamp_ms}.").into_bytes();
    data.extend_from_slice(body);
    hmac_sha256_hex(secret.as_bytes(), &data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coincide_con_el_vector_2_de_la_rfc_4231() {
        assert_eq!(
            hmac_sha256_hex(b"Jefe", b"what do ya want for nothing?"),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
    }

    #[test]
    fn firma_la_marca_de_tiempo_un_punto_y_el_cuerpo() {
        let signed = sign_payload("clave", 1_764_890_000_000, br#"{"a":1}"#);
        assert_eq!(
            signed,
            hmac_sha256_hex(b"clave", b"1764890000000.{\"a\":1}")
        );
        assert_eq!(signed.len(), 64);
        assert!(
            signed
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        );
    }

    #[test]
    fn cambiar_el_cuerpo_la_marca_o_el_secreto_cambia_la_firma() {
        let base = sign_payload("clave", 10, b"cuerpo");
        assert_ne!(base, sign_payload("clave", 10, b"cuerpo2"));
        assert_ne!(base, sign_payload("clave", 11, b"cuerpo"));
        assert_ne!(base, sign_payload("otra", 10, b"cuerpo"));
        assert_eq!(base, sign_payload("clave", 10, b"cuerpo"));
    }
}
