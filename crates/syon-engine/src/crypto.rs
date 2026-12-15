//! Proveedor criptográfico de `rustls` para todo el proceso.

/// Deja `aws-lc-rs` como proveedor por defecto de `rustls`, una sola vez por proceso.
///
/// En el programa conviven dos: `aws-lc-rs` (las APIs, los WebSockets y las voces del sistema) y `ring` (la
/// librería de voces de Edge). Con los dos activos `rustls` no elige solo y entra en pánico en la primera
/// conexión segura que abra quien no indique el suyo, por ejemplo el WebSocket de Twitch. Instalarlo al
/// arrancar lo evita en todos los conectores, sin depender de cuál se cree antes.
pub(crate) fn install_crypto_provider() {
    // Si ya hay uno instalado (otro conector, o una prueba), vale: se deja ese.
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deja_un_proveedor_por_defecto_aunque_se_llame_dos_veces() {
        install_crypto_provider();
        install_crypto_provider();
        assert!(rustls::crypto::CryptoProvider::get_default().is_some());
    }
}
