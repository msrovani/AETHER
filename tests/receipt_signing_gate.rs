//! Gate do X2: assinatura Ed25519 in-process do recibo v2.
//!
//! Só roda com `--features "api crypto"`. Prova o round-trip assinar/verificar
//! e que mensagem adulterada não verifica.

#![cfg(all(feature = "api", feature = "crypto"))]

use aether_engine::api::receipt::{der_to_pem, sign, verify};
use ed25519_dalek::pkcs8::EncodePrivateKey;
use ed25519_dalek::SigningKey;

#[test]
fn assina_e_verifica_in_process() {
    let key = SigningKey::from_bytes(&[7u8; 32]);
    let der = key.to_pkcs8_der().expect("der pkcs8");
    let pem = der_to_pem(der.as_bytes());
    let path = std::env::temp_dir().join(format!("aether_x2_key_{}.pem", std::process::id()));
    std::fs::write(&path, pem).expect("chave");
    let message = b"aether.receipt/2|42|Normal|abc|none|Act|true|120|1|2";
    let signature = sign(path.to_str().expect("utf8"), message).expect("assinatura");
    let public = key.verifying_key().to_bytes();
    assert!(verify(&public, message, &signature), "assinatura valida");
    assert!(!verify(&public, b"outra mensagem", &signature), "adulterada");
    assert!(sign(path.to_str().expect("utf8"), message).is_some());
    let _ = std::fs::remove_file(&path);
}
