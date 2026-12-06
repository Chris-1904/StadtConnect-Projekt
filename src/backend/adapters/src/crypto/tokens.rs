use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use rand_core::{OsRng, RngCore};
use sha2::{Digest, Sha256};
use stadtconnect_core::ports::sessions::{AuthError, SessionTokens};
use zeroize::Zeroizing;

pub struct OpaqueTokens;

impl SessionTokens for OpaqueTokens {
    fn generate(&self) -> Result<(Zeroizing<String>, [u8; 32]), AuthError> {
        let mut bytes = Zeroizing::new([0; 32]);
        OsRng
            .try_fill_bytes(bytes.as_mut())
            .map_err(|_| AuthError::Internal)?;
        Ok((
            Zeroizing::new(URL_SAFE_NO_PAD.encode(bytes.as_slice())),
            Sha256::digest(bytes.as_slice()).into(),
        ))
    }

    fn digest(&self, secret: &str) -> Option<[u8; 32]> {
        if secret.len() != 43 {
            return None;
        }
        let mut bytes = Zeroizing::new([0; 32]);
        let length = URL_SAFE_NO_PAD.decode_slice(secret, bytes.as_mut()).ok()?;
        (length == bytes.len()).then(|| Sha256::digest(bytes.as_slice()).into())
    }
}
