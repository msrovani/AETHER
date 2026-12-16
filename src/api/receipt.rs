//! Assinatura Ed25519 do recibo v2 (`X2` / `UB-08`).
//!
//! Com a feature `crypto`, a chave PKCS#8 PEM (`AETHER_HITL_SIGNING_KEY`) é
//! carregada in-process e a assinatura é feita sem `spawn` de processo. Sem a
//! feature, [`sign`] devolve `None` e o chamador mantém o caminho externo.
//!
//! `verify` existe para o consumidor (o helper NixOS) conferir com a chave
//! **pública** — o servidor nunca precisa dela.

/// Assina `message` com a chave privada em `key_path` (PEM PKCS#8).
///
/// `None` sem a feature `crypto`, com chave ilegível ou formato inválido.
#[cfg(feature = "crypto")]
pub fn sign(key_path: &str, message: &[u8]) -> Option<String> {
    use ed25519_dalek::pkcs8::DecodePrivateKey;
    use ed25519_dalek::{Signer, SigningKey};

    let pem = std::fs::read_to_string(key_path).ok()?;
    let der = pem_to_der(&pem)?;
    let key = SigningKey::from_pkcs8_der(&der).ok()?;
    let signature = key.sign(message);
    Some(hex(&signature.to_bytes()))
}

/// Extrai o DER de um PEM `PRIVATE KEY`.
#[cfg(feature = "crypto")]
fn pem_to_der(pem: &str) -> Option<Vec<u8>> {
    const BEGIN: &str = "-----BEGIN PRIVATE KEY-----";
    const END: &str = "-----END PRIVATE KEY-----";
    let start = pem.find(BEGIN)? + BEGIN.len();
    let end = pem[start..].find(END)? + start;
    let body: String = pem[start..end]
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    crate::knowledge::sgdb::wire::b64_decode(&body)
}

/// Empacota um DER PKCS#8 como PEM (tooling e gates).
#[cfg(feature = "crypto")]
pub fn der_to_pem(der: &[u8]) -> String {
    let body = crate::knowledge::sgdb::wire::b64_encode(der);
    let mut out = String::from("-----BEGIN PRIVATE KEY-----\n");
    for chunk in body.as_bytes().chunks(64) {
        out.push_str(std::str::from_utf8(chunk).expect("base64 ascii"));
        out.push('\n');
    }
    out.push_str("-----END PRIVATE KEY-----\n");
    out
}

/// Sem a feature `crypto` não há assinatura in-process.
#[cfg(not(feature = "crypto"))]
pub fn sign(_key_path: &str, _message: &[u8]) -> Option<String> {
    None
}

/// Verifica uma assinatura hex com a chave pública de 32 bytes.
///
/// `false` sem a feature `crypto` ou com hex inválido.
#[cfg(feature = "crypto")]
pub fn verify(public_key: &[u8; 32], message: &[u8], signature_hex: &str) -> bool {
    use ed25519_dalek::{Signature, Verifier, VerifyingKey};

    let Ok(key) = VerifyingKey::from_bytes(public_key) else {
        return false;
    };
    let Some(raw) = unhex(signature_hex) else {
        return false;
    };
    let Ok(bytes) = <[u8; 64]>::try_from(raw.as_slice()) else {
        return false;
    };
    key.verify(message, &Signature::from_bytes(&bytes)).is_ok()
}

/// Sem a feature `crypto` não há verificação in-process.
#[cfg(not(feature = "crypto"))]
pub fn verify(_public_key: &[u8; 32], _message: &[u8], _signature_hex: &str) -> bool {
    false
}

#[cfg(feature = "crypto")]
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(feature = "crypto")]
fn unhex(text: &str) -> Option<Vec<u8>> {
    if text.len() % 2 != 0 {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).ok())
        .collect()
}
