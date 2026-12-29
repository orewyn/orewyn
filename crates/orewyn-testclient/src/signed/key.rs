//! The keys of signed chat: the one of the services, and those of players.

use aws_lc_rs::encoding::{AsDer as _, Pkcs8V1Der, PublicKeyX509Der};
use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::rsa::{KeyPair, KeySize};
use aws_lc_rs::signature::{KeyPair as _, RSA_PKCS1_SHA256};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use num_bigint::BigUint;
use sha1::{Digest as _, Sha1};

use crate::net::auth::chat::Signature;
use crate::protocol::Uuid;
use crate::tools::testclient::error::{ClientError, unexpected};

/// The `DigestInfo` of SHA-1 in a PKCS#1 v1.5 signature.
const SHA1_INFO: [u8; 15] = [
    0x30, 0x21, 0x30, 0x09, 0x06, 0x05, 0x2b, 0x0e, 0x03, 0x02, 0x1a, 0x05, 0x00, 0x04, 0x14,
];

fn generate() -> Result<(KeyPair, Vec<u8>), ClientError> {
    let pair = KeyPair::generate(KeySize::Rsa2048).map_err(unexpected)?;
    let der: PublicKeyX509Der<'_> = pair.public_key().as_der().map_err(unexpected)?;
    let der = der.as_ref().to_vec();
    Ok((pair, der))
}

/// The key that the stub services sign with. The libraries sign no SHA-1, so
/// the signature is computed here; the key is made for one test.
pub(crate) struct ServiceKey {
    modulus: BigUint,
    exponent: BigUint,
    public: Vec<u8>,
}

impl ServiceKey {
    pub(crate) fn generate() -> Result<Self, ClientError> {
        let (pair, public) = generate()?;
        let pkcs8: Pkcs8V1Der<'_> = pair.as_der().map_err(unexpected)?;
        let (modulus, exponent) =
            private_parts(pkcs8.as_ref()).ok_or_else(|| unexpected("bad RSA key"))?;
        Ok(Self {
            modulus,
            exponent,
            public,
        })
    }

    /// The answer of the public keys endpoint.
    pub(crate) fn public_keys(&self) -> String {
        let key = STANDARD.encode(&self.public);
        serde_json::json!({ "playerCertificateKeys": [{ "publicKey": key }] }).to_string()
    }

    /// `SHA1withRSA` over `message`.
    fn sign(&self, message: &[u8]) -> Vec<u8> {
        let size = self.modulus.to_bytes_be().len();
        let digest = Sha1::digest(message);
        let padding = size.saturating_sub(3 + SHA1_INFO.len() + digest.len());
        let mut block = vec![0, 1];
        block.extend(std::iter::repeat_n(0xff, padding));
        block.push(0);
        block.extend_from_slice(&SHA1_INFO);
        block.extend_from_slice(&digest);
        let number = BigUint::from_bytes_be(&block).modpow(&self.exponent, &self.modulus);
        let bytes = number.to_bytes_be();
        let mut signature = vec![0; size.saturating_sub(bytes.len())];
        signature.extend(bytes);
        signature
    }
}

/// The next DER value: its content. The tag is not checked.
fn der<'a>(input: &mut &'a [u8]) -> Option<&'a [u8]> {
    let (&[_, first], mut rest) = input.split_first_chunk::<2>()?;
    let mut length = usize::from(first);
    if first & 0x80 != 0 {
        let (bytes, after) = rest.split_at_checked(usize::from(first & 0x7f))?;
        length = bytes.iter().fold(0, |n, &b| n << 8 | usize::from(b));
        rest = after;
    }
    let (content, after) = rest.split_at_checked(length)?;
    *input = after;
    Some(content)
}

/// The modulus and private exponent of an RSA key in PKCS#8.
fn private_parts(mut pkcs8: &[u8]) -> Option<(BigUint, BigUint)> {
    let mut info = der(&mut pkcs8)?;
    let (_version, _algorithm) = (der(&mut info)?, der(&mut info)?);
    let mut wrapped = der(&mut info)?;
    let mut key = der(&mut wrapped)?;
    let _version = der(&mut key)?;
    let modulus = BigUint::from_bytes_be(der(&mut key)?);
    let _public = der(&mut key)?;
    Some((modulus, BigUint::from_bytes_be(der(&mut key)?)))
}

/// The chat key pair of a player, with the signature of the services over it,
/// which [`crate::tools::testclient::StubSessionService::player_key`] gives.
pub struct PlayerKey {
    pair: KeyPair,
    /// When the key stops being valid, in milliseconds since 1970.
    pub(crate) expires_at: i64,
    pub(crate) public: Vec<u8>,
    pub(crate) signature: Vec<u8>,
}

impl PlayerKey {
    pub(crate) fn signed_by(
        services: &ServiceKey,
        player: Uuid,
        expires_at: i64,
    ) -> Result<Self, ClientError> {
        let (pair, public) = generate()?;
        let expiry = expires_at.to_be_bytes();
        let signed = [player.as_bytes().as_slice(), &expiry, &public].concat();
        Ok(Self {
            signature: services.sign(&signed),
            pair,
            expires_at,
            public,
        })
    }

    /// `SHA256withRSA` over `message`, as the client signs chat.
    pub(crate) fn sign(&self, message: &[u8]) -> Result<Signature, ClientError> {
        let mut signature = [0; 256];
        self.pair
            .sign(
                &RSA_PKCS1_SHA256,
                &SystemRandom::new(),
                message,
                &mut signature,
            )
            .map_err(unexpected)?;
        Ok(signature)
    }
}
