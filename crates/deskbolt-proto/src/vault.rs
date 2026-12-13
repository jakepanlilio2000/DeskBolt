use ring::aead::{Aad, CHACHA20_POLY1305, LessSafeKey, NONCE_LEN, Nonce, UnboundKey};

use crate::auth::{derive_auth_key, random_bytes, ARGON2_M_KIB, ARGON2_P_COST, ARGON2_T_COST, SALT_LEN};
use crate::ProtoError;

const VERSION: u8 = 1;

pub struct VaultKey(LessSafeKey);

impl VaultKey {
    pub fn from_key(key: &[u8; 32]) -> Self {
        Self(LessSafeKey::new(UnboundKey::new(&CHACHA20_POLY1305, key).expect("fixed key length")))
    }

    pub fn derive(password: &[u8], salt: &[u8; SALT_LEN]) -> Result<Self, ProtoError> {
        if password.is_empty() {
            return Err(ProtoError::Auth("A vault password is required.".into()));
        }
        derive_auth_key(password, salt, ARGON2_M_KIB, ARGON2_T_COST, ARGON2_P_COST)
            .map(|key| Self::from_key(&key))
    }

    pub fn seal(&self, context: &[u8], data: &[u8]) -> Result<Vec<u8>, ProtoError> {
        let nonce = random_bytes::<NONCE_LEN>()?;
        let mut sealed = Vec::with_capacity(1 + NONCE_LEN + data.len() + CHACHA20_POLY1305.tag_len());
        sealed.push(VERSION);
        sealed.extend_from_slice(&nonce);
        let mut data = data.to_vec();
        self.0.seal_in_place_append_tag(Nonce::assume_unique_for_key(nonce), Aad::from(context), &mut data)
            .map_err(|_| ProtoError::Auth("Could not encrypt vault data.".into()))?;
        sealed.extend_from_slice(&data);
        Ok(sealed)
    }

    pub fn open(&self, context: &[u8], data: &[u8]) -> Result<Vec<u8>, ProtoError> {
        let invalid = || ProtoError::Auth("The vault password or encrypted data is invalid.".into());
        if data.first() != Some(&VERSION) {
            return Err(invalid());
        }
        let nonce = Nonce::try_assume_unique_for_key(data.get(1..1 + NONCE_LEN).ok_or_else(invalid)?)
            .map_err(|_| invalid())?;
        let mut data = data[1 + NONCE_LEN..].to_vec();
        let plaintext = self.0.open_in_place(nonce, Aad::from(context), &mut data)
            .map_err(|_| invalid())?;
        let length = plaintext.len();
        data.truncate(length);
        Ok(data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chacha_vault_round_trip_rejects_changed_ciphertext_and_context() {
        let key = VaultKey::from_key(&[7; 32]);
        let mut blob = key.seal(b"address-book/password", b"local secret").unwrap();
        assert_eq!(key.open(b"address-book/password", &blob).unwrap(), b"local secret");
        assert_ne!(blob, key.seal(b"address-book/password", b"local secret").unwrap());
        assert!(key.open(b"address-book/ssh", &blob).is_err());
        assert!(VaultKey::from_key(&[8; 32]).open(b"address-book/password", &blob).is_err());
        *blob.last_mut().unwrap() ^= 1;
        assert!(key.open(b"address-book/password", &blob).is_err());
        assert!(key.open(b"address-book/password", &blob[..4]).is_err());
    }
}
