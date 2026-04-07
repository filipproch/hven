use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::{
    Key, XChaCha20Poly1305, XNonce,
    aead::{Aead, KeyInit},
};
use rand::{RngCore, rngs::OsRng};
use zeroize::Zeroizing;

use crate::errors::CliError;

const MAGIC: &[u8; 4] = b"HVEN";
const FORMAT_VERSION: u8 = 1;
const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 24;
const KEY_LEN: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KdfParams {
    pub memory_cost_kib: u32,
    pub iterations: u32,
    pub parallelism: u32,
}

impl Default for KdfParams {
    fn default() -> Self {
        Self {
            memory_cost_kib: 65_536,
            iterations: 3,
            parallelism: 1,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncryptedBlob {
    pub version: u8,
    pub kdf: KdfParams,
    pub salt: [u8; SALT_LEN],
    pub nonce: [u8; NONCE_LEN],
    pub ciphertext: Vec<u8>,
}

pub fn encrypt(plaintext: &[u8], password: &str) -> Result<Vec<u8>, CliError> {
    let kdf = KdfParams::default();
    let mut salt = [0_u8; SALT_LEN];
    let mut nonce = [0_u8; NONCE_LEN];
    OsRng.fill_bytes(&mut salt);
    OsRng.fill_bytes(&mut nonce);

    let key = derive_key(password, &salt, kdf)?;
    let cipher = XChaCha20Poly1305::new(Key::from_slice(key.as_ref()));
    let ciphertext = cipher
        .encrypt(XNonce::from_slice(&nonce), plaintext)
        .map_err(|_| CliError::InvalidPasswordOrCorruptedStore)?;

    let blob = EncryptedBlob {
        version: FORMAT_VERSION,
        kdf,
        salt,
        nonce,
        ciphertext,
    };

    Ok(blob.encode())
}

pub fn decrypt(ciphertext: &[u8], password: &str) -> Result<Vec<u8>, CliError> {
    let blob = EncryptedBlob::decode(ciphertext)?;

    if blob.version != FORMAT_VERSION {
        return Err(CliError::UnsupportedStoreVersion {
            expected: FORMAT_VERSION,
            found: blob.version,
        });
    }

    let key = derive_key(password, &blob.salt, blob.kdf)?;
    let cipher = XChaCha20Poly1305::new(Key::from_slice(key.as_ref()));

    cipher
        .decrypt(XNonce::from_slice(&blob.nonce), blob.ciphertext.as_ref())
        .map_err(|_| CliError::InvalidPasswordOrCorruptedStore)
}

fn derive_key(
    password: &str,
    salt: &[u8; SALT_LEN],
    params: KdfParams,
) -> Result<Zeroizing<[u8; KEY_LEN]>, CliError> {
    let argon_params = Params::new(
        params.memory_cost_kib,
        params.iterations,
        params.parallelism,
        Some(KEY_LEN),
    )
    .map_err(|_| CliError::InvalidStoreFormat("invalid Argon2 parameters"))?;

    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, argon_params);
    let mut key = Zeroizing::new([0_u8; KEY_LEN]);

    argon2
        .hash_password_into(password.as_bytes(), salt, key.as_mut())
        .map_err(|_| CliError::InvalidStoreFormat("failed to derive encryption key"))?;

    Ok(key)
}

impl EncryptedBlob {
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(57 + self.ciphertext.len());
        out.extend_from_slice(MAGIC);
        out.push(self.version);
        out.extend_from_slice(&self.kdf.memory_cost_kib.to_le_bytes());
        out.extend_from_slice(&self.kdf.iterations.to_le_bytes());
        out.extend_from_slice(&self.kdf.parallelism.to_le_bytes());
        out.extend_from_slice(&self.salt);
        out.extend_from_slice(&self.nonce);
        out.extend_from_slice(&(self.ciphertext.len() as u32).to_le_bytes());
        out.extend_from_slice(&self.ciphertext);
        out
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, CliError> {
        const HEADER_LEN: usize = 4 + 1 + 4 + 4 + 4 + SALT_LEN + NONCE_LEN + 4;
        if bytes.len() < HEADER_LEN {
            return Err(CliError::InvalidStoreFormat("file too short"));
        }

        if &bytes[..4] != MAGIC {
            return Err(CliError::InvalidStoreFormat("bad magic header"));
        }

        let version = bytes[4];
        let memory_cost_kib =
            u32::from_le_bytes(bytes[5..9].try_into().expect("fixed slice length"));
        let iterations = u32::from_le_bytes(bytes[9..13].try_into().expect("fixed slice length"));
        let parallelism = u32::from_le_bytes(bytes[13..17].try_into().expect("fixed slice length"));

        let mut salt = [0_u8; SALT_LEN];
        salt.copy_from_slice(&bytes[17..33]);

        let mut nonce = [0_u8; NONCE_LEN];
        nonce.copy_from_slice(&bytes[33..57]);

        let ciphertext_len =
            u32::from_le_bytes(bytes[57..61].try_into().expect("fixed slice length")) as usize;
        if bytes.len() != HEADER_LEN + ciphertext_len {
            return Err(CliError::InvalidStoreFormat("ciphertext length mismatch"));
        }

        Ok(Self {
            version,
            kdf: KdfParams {
                memory_cost_kib,
                iterations,
                parallelism,
            },
            salt,
            nonce,
            ciphertext: bytes[61..].to_vec(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{EncryptedBlob, FORMAT_VERSION, MAGIC, decrypt, encrypt};

    #[test]
    fn encrypts_and_decrypts_roundtrip() {
        let plaintext = br#"{"version":1}"#;

        let encrypted = encrypt(plaintext, "correct horse battery staple").unwrap();
        let decrypted = decrypt(&encrypted, "correct horse battery staple").unwrap();

        assert_eq!(decrypted, plaintext);
    }

    #[test]
    fn wrong_password_fails_cleanly() {
        let encrypted = encrypt(br#"{"version":1}"#, "hunter2").unwrap();
        let error = decrypt(&encrypted, "not-the-password").unwrap_err();

        assert_eq!(error.to_string(), "invalid password or corrupted store");
    }

    #[test]
    fn encoded_blob_has_expected_header() {
        let encrypted = encrypt(br#"{}"#, "pw").unwrap();
        let blob = EncryptedBlob::decode(&encrypted).unwrap();

        assert_eq!(&encrypted[..4], MAGIC);
        assert_eq!(blob.version, FORMAT_VERSION);
    }
}
