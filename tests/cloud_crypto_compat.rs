//! A vault written by evnx 0.16.0 still opens.
//!
//! evnx 0.16.0 shipped evnx-crypto 0.2.1 (ed25519-dalek 2, x25519-dalek 2,
//! curve25519-dalek 4). The fixture holds what that version wrote: a password
//! protected private key, a member wrap and a master-key wrap of one vault key,
//! and a vault blob. Every read below goes through the evnx-crypto in
//! Cargo.lock, so a dependency bump that changes a derivation or a wire format
//! fails here instead of locking users out of their vaults.
//!
//! The other direction (what this version writes, 0.16.0 reads) was checked
//! once with both crate versions side by side when moving to evnx-crypto 0.3.
#![cfg(feature = "cloud")]

use std::collections::HashMap;

use evnx_crypto::{
    EncryptedBlob, EncryptedPrivateKey, WrappedVaultKey, b64_decode, b64_encode,
    decrypt_private_key, decrypt_vault, derive_master_key, salt_from_base64, unwrap_vault_key,
    unwrap_vault_key_with_master_key, vault_aad,
};

const PASSWORD: &[u8] = b"correct horse battery staple";
const PLAINTEXT: &[u8] = b"API_KEY=compat-check\n";

fn fixture() -> HashMap<String, String> {
    include_str!("fixtures/evnx-crypto-0.2.1-vault.txt")
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .map(|l| {
            let (k, v) = l.split_once('=').expect("KEY=value");
            (k.to_string(), v.to_string())
        })
        .collect()
}

#[test]
fn a_vault_written_by_evnx_0_16_0_still_opens() {
    let f = fixture();
    let salt = salt_from_base64(&f["SALT"]).unwrap();
    let master = derive_master_key(PASSWORD, &salt).unwrap();

    // The account's private key, as stored on the server.
    let enc = EncryptedPrivateKey::from_base64(&f["ENC_PRIV"]).unwrap();
    let keypair = decrypt_private_key(&enc, &master).expect("old private key decrypts");
    // X25519 and ML-KEM keys are derived from the Ed25519 seed: same seed, same keys.
    assert_eq!(keypair.ed25519_public_base64(), f["ED_PUB"]);
    assert_eq!(keypair.x25519_public_base64(), f["X_PUB"]);
    assert_eq!(keypair.mlkem_public_base64(), f["ML_PUB"]);

    // A member's wrap of the vault key (X25519 + ML-KEM).
    let wrapped = WrappedVaultKey::from_base64(&f["W_EVK"], &f["W_EPH"], &f["W_CT"]).unwrap();
    let vault_key = unwrap_vault_key(&wrapped, &keypair).expect("old member wrap opens");
    assert_eq!(b64_encode(vault_key.expose()), f["VK"]);

    // The owner's master-key wrap of the same vault key.
    let wmk = b64_decode(&f["WMK"], "WMK").unwrap();
    let again = unwrap_vault_key_with_master_key(&wmk, &master).expect("old master-key wrap opens");
    assert_eq!(b64_encode(again.expose()), f["VK"]);

    // The vault contents.
    let nonce: [u8; 12] = b64_decode(&f["NONCE"], "NONCE")
        .unwrap()
        .try_into()
        .unwrap();
    let blob = EncryptedBlob {
        nonce,
        ciphertext: b64_decode(&f["CT"], "CT").unwrap(),
    };
    let plain = decrypt_vault(&blob, &vault_key, &vault_aad("vault-compat", 3)).unwrap();
    assert_eq!(plain, PLAINTEXT);
}
