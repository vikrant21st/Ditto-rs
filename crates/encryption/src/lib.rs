use aes::cipher::{BlockDecrypt, BlockEncrypt, KeyInit};
use aes::{Aes256, Block};
use sha2::{Digest, Sha256};
use std::fmt;

pub const LEGACY_HEADER_SIZE: usize = 140;
pub const LEGACY_DEFAULT_KEY_ENC_ROUNDS: u32 = 100_000;
pub const MAX_SUPPORTED_KEY_ENC_ROUNDS: u32 = 1_000_000;

const SIGNATURE_1: u32 = 0x139C_5AFE;
const SIGNATURE_2: u32 = 0xBF35_62DA;
const AES_BLOCK_SIZE: usize = 16;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LegacyHeader {
    pub header_hash: [u8; 32],
    pub signature_1: u32,
    pub signature_2: u32,
    pub master_seed: [u8; 16],
    pub encryption_iv: [u8; 16],
    pub contents_hash: [u8; 32],
    pub master_seed_2: [u8; 32],
    pub key_enc_rounds: u32,
}

impl LegacyHeader {
    fn serialize(&self) -> [u8; LEGACY_HEADER_SIZE] {
        let mut bytes = [0; LEGACY_HEADER_SIZE];
        bytes[..32].copy_from_slice(&self.header_hash);
        bytes[32..36].copy_from_slice(&self.signature_1.to_le_bytes());
        bytes[36..40].copy_from_slice(&self.signature_2.to_le_bytes());
        bytes[40..56].copy_from_slice(&self.master_seed);
        bytes[56..72].copy_from_slice(&self.encryption_iv);
        bytes[72..104].copy_from_slice(&self.contents_hash);
        bytes[104..136].copy_from_slice(&self.master_seed_2);
        bytes[136..140].copy_from_slice(&self.key_enc_rounds.to_le_bytes());
        bytes
    }

    fn parse(bytes: &[u8]) -> Result<Self, EncryptionError> {
        if bytes.len() < LEGACY_HEADER_SIZE {
            return Err(EncryptionError::MalformedHeader);
        }
        let mut header_hash = [0; 32];
        header_hash.copy_from_slice(&bytes[..32]);
        let mut master_seed = [0; 16];
        master_seed.copy_from_slice(&bytes[40..56]);
        let mut encryption_iv = [0; 16];
        encryption_iv.copy_from_slice(&bytes[56..72]);
        let mut contents_hash = [0; 32];
        contents_hash.copy_from_slice(&bytes[72..104]);
        let mut master_seed_2 = [0; 32];
        master_seed_2.copy_from_slice(&bytes[104..136]);

        Ok(Self {
            header_hash,
            signature_1: u32::from_le_bytes(bytes[32..36].try_into().unwrap()),
            signature_2: u32::from_le_bytes(bytes[36..40].try_into().unwrap()),
            master_seed,
            encryption_iv,
            contents_hash,
            master_seed_2,
            key_enc_rounds: u32::from_le_bytes(bytes[136..140].try_into().unwrap()),
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum EncryptionError {
    EmptyPassword,
    EmptyPlaintext,
    MalformedHeader,
    InvalidHeaderHash,
    InvalidSignature,
    UnsupportedKeyEncRounds(u32),
    InvalidCiphertextLength,
    IntegrityCheckFailed,
    RandomSource(String),
}

impl fmt::Display for EncryptionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyPassword => write!(f, "password must not be empty"),
            Self::EmptyPlaintext => write!(f, "plaintext must not be empty"),
            Self::MalformedHeader => write!(f, "encrypted data has a truncated header"),
            Self::InvalidHeaderHash => write!(f, "encrypted data header hash does not match"),
            Self::InvalidSignature => write!(f, "encrypted data has an unknown signature"),
            Self::UnsupportedKeyEncRounds(rounds) => {
                write!(
                    f,
                    "encrypted data requests unsupported key rounds: {rounds}"
                )
            }
            Self::InvalidCiphertextLength => {
                write!(f, "encrypted data has an invalid ciphertext length")
            }
            Self::IntegrityCheckFailed => {
                write!(f, "password is incorrect or encrypted content is corrupted")
            }
            Self::RandomSource(message) => {
                write!(f, "operating-system random source failed: {message}")
            }
        }
    }
}

impl std::error::Error for EncryptionError {}

pub fn encrypt_legacy(plaintext: &[u8], password: &[u8]) -> Result<Vec<u8>, EncryptionError> {
    if plaintext.is_empty() {
        return Err(EncryptionError::EmptyPlaintext);
    }
    if password.is_empty() {
        return Err(EncryptionError::EmptyPassword);
    }

    let mut master_seed = [0; 16];
    let mut encryption_iv = [0; 16];
    let mut master_seed_2 = [0; 32];
    getrandom::getrandom(&mut master_seed).map_err(random_error)?;
    getrandom::getrandom(&mut encryption_iv).map_err(random_error)?;
    getrandom::getrandom(&mut master_seed_2).map_err(random_error)?;

    encrypt_with_material(
        plaintext,
        password,
        LEGACY_DEFAULT_KEY_ENC_ROUNDS,
        master_seed,
        encryption_iv,
        master_seed_2,
    )
}

pub fn decrypt_legacy(encrypted: &[u8], password: &[u8]) -> Result<Vec<u8>, EncryptionError> {
    if password.is_empty() {
        return Err(EncryptionError::EmptyPassword);
    }
    let header = LegacyHeader::parse(encrypted)?;
    let header_bytes = &encrypted[..LEGACY_HEADER_SIZE];
    if sha256(&header_bytes[32..]) != header.header_hash {
        return Err(EncryptionError::InvalidHeaderHash);
    }
    if header.signature_1 != SIGNATURE_1 || header.signature_2 != SIGNATURE_2 {
        return Err(EncryptionError::InvalidSignature);
    }
    if header.key_enc_rounds > MAX_SUPPORTED_KEY_ENC_ROUNDS {
        return Err(EncryptionError::UnsupportedKeyEncRounds(
            header.key_enc_rounds,
        ));
    }

    let ciphertext = &encrypted[LEGACY_HEADER_SIZE..];
    if ciphertext.is_empty() || !ciphertext.len().is_multiple_of(AES_BLOCK_SIZE) {
        return Err(EncryptionError::InvalidCiphertextLength);
    }
    let key = derive_final_key(password, &header);
    let plaintext = cbc_decrypt(&key, &header.encryption_iv, ciphertext)?;
    if sha256(&plaintext) != header.contents_hash {
        return Err(EncryptionError::IntegrityCheckFailed);
    }
    Ok(plaintext)
}

fn encrypt_with_material(
    plaintext: &[u8],
    password: &[u8],
    key_enc_rounds: u32,
    master_seed: [u8; 16],
    encryption_iv: [u8; 16],
    master_seed_2: [u8; 32],
) -> Result<Vec<u8>, EncryptionError> {
    let mut header = LegacyHeader {
        header_hash: [0; 32],
        signature_1: SIGNATURE_1,
        signature_2: SIGNATURE_2,
        master_seed,
        encryption_iv,
        contents_hash: sha256(plaintext),
        master_seed_2,
        key_enc_rounds,
    };
    let serialized = header.serialize();
    header.header_hash = sha256(&serialized[32..]);
    let key = derive_final_key(password, &header);
    let ciphertext = cbc_encrypt(&key, &header.encryption_iv, plaintext);

    let mut output = Vec::with_capacity(LEGACY_HEADER_SIZE + ciphertext.len());
    output.extend_from_slice(&header.serialize());
    output.extend_from_slice(&ciphertext);
    Ok(output)
}

fn derive_final_key(password: &[u8], header: &LegacyHeader) -> [u8; 32] {
    let master_key = sha256(password);
    let mut transformed =
        transform_master_key(master_key, &header.master_seed_2, header.key_enc_rounds);
    transformed = sha256(&transformed);
    let mut final_key_input = [0; 48];
    final_key_input[..16].copy_from_slice(&header.master_seed);
    final_key_input[16..].copy_from_slice(&transformed);
    sha256(&final_key_input)
}

fn transform_master_key(mut master_key: [u8; 32], seed: &[u8; 32], rounds: u32) -> [u8; 32] {
    let cipher = Aes256::new_from_slice(seed).expect("AES-256 key has a fixed valid length");
    for _ in 0..rounds {
        for chunk in master_key.as_chunks_mut::<AES_BLOCK_SIZE>().0 {
            let mut block = Block::clone_from_slice(chunk);
            cipher.encrypt_block(&mut block);
            chunk.copy_from_slice(&block);
        }
    }
    master_key
}

fn cbc_encrypt(key: &[u8; 32], iv: &[u8; 16], plaintext: &[u8]) -> Vec<u8> {
    let cipher = Aes256::new_from_slice(key).expect("AES-256 key has a fixed valid length");
    let padding = AES_BLOCK_SIZE - (plaintext.len() % AES_BLOCK_SIZE);
    let mut padded = plaintext.to_vec();
    padded.extend(std::iter::repeat_n(padding as u8, padding));
    let mut previous = *iv;
    for chunk in padded.as_chunks_mut::<AES_BLOCK_SIZE>().0 {
        for (byte, previous_byte) in chunk.iter_mut().zip(previous) {
            *byte ^= previous_byte;
        }
        let mut block = Block::clone_from_slice(chunk);
        cipher.encrypt_block(&mut block);
        chunk.copy_from_slice(&block);
        previous.copy_from_slice(chunk);
    }
    padded
}

fn cbc_decrypt(
    key: &[u8; 32],
    iv: &[u8; 16],
    ciphertext: &[u8],
) -> Result<Vec<u8>, EncryptionError> {
    if ciphertext.is_empty() || !ciphertext.len().is_multiple_of(AES_BLOCK_SIZE) {
        return Err(EncryptionError::InvalidCiphertextLength);
    }
    let cipher = Aes256::new_from_slice(key).expect("AES-256 key has a fixed valid length");
    let mut plaintext = Vec::with_capacity(ciphertext.len());
    let mut previous = *iv;
    for chunk in ciphertext.as_chunks::<AES_BLOCK_SIZE>().0 {
        let mut block = Block::clone_from_slice(chunk);
        cipher.decrypt_block(&mut block);
        for (byte, previous_byte) in block.iter_mut().zip(previous) {
            *byte ^= previous_byte;
        }
        plaintext.extend_from_slice(&block);
        previous.copy_from_slice(chunk);
    }

    let padding = usize::from(
        *plaintext
            .last()
            .ok_or(EncryptionError::IntegrityCheckFailed)?,
    );
    let mut padding_difference = 0u8;
    for offset in 0..AES_BLOCK_SIZE {
        if offset < padding {
            padding_difference |= plaintext[plaintext.len() - 1 - offset] ^ padding as u8;
        }
    }
    if padding == 0 || padding > AES_BLOCK_SIZE || padding_difference != 0 {
        return Err(EncryptionError::IntegrityCheckFailed);
    }
    plaintext.truncate(plaintext.len() - padding);
    Ok(plaintext)
}

fn sha256(input: &[u8]) -> [u8; 32] {
    Sha256::digest(input).into()
}

fn random_error(error: getrandom::Error) -> EncryptionError {
    EncryptionError::RandomSource(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::{
        decrypt_legacy, encrypt_legacy, encrypt_with_material, EncryptionError, LegacyHeader,
        LEGACY_DEFAULT_KEY_ENC_ROUNDS, LEGACY_HEADER_SIZE, MAX_SUPPORTED_KEY_ENC_ROUNDS,
    };

    fn deterministic_blob(rounds: u32, plaintext: &[u8], password: &[u8]) -> Vec<u8> {
        encrypt_with_material(
            plaintext, password, rounds, [0x11; 16], [0x22; 16], [0x33; 32],
        )
        .unwrap()
    }

    fn decode_hex(hex: &str) -> Vec<u8> {
        hex.as_bytes()
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| {
                let digit = |byte: u8| match byte {
                    b'0'..=b'9' => byte - b'0',
                    b'a'..=b'f' => byte - b'a' + 10,
                    _ => panic!("invalid lowercase hexadecimal fixture"),
                };
                (digit(pair[0]) << 4) | digit(pair[1])
            })
            .collect()
    }

    #[test]
    fn legacy_header_serialization_is_exactly_140_bytes() {
        let encrypted = deterministic_blob(1, b"fixture", b"secret");
        assert_eq!(
            &encrypted[32..40],
            &[0xFE, 0x5A, 0x9C, 0x13, 0xDA, 0x62, 0x35, 0xBF]
        );
        assert_eq!(LegacyHeader::parse(&encrypted).unwrap().key_enc_rounds, 1);
        assert_eq!(LEGACY_HEADER_SIZE, 140);
    }

    #[test]
    fn openssl_legacy_fixture_round_trips_byte_for_byte() {
        let fixture = decode_hex(concat!(
            "c8bb200607ea706d584834578461b5980d8a4ee823a83095d6b3225c90d5d179",
            "fe5a9c13da6235bf111111111111111111111111111111112222222222222222",
            "2222222222222222cb6299c02d74eae6eab621fd6ae59623b38909fd841cc5a",
            "19cc2a25ceb60a1e73333333333333333333333333333333333333333333333",
            "33333333333333333301000000aa9b90e40041cbc2934301b56caae3ba"
        ));
        assert_eq!(
            decrypt_legacy(&fixture, b"fixture-pass").unwrap(),
            b"legacy fixture"
        );
        assert_eq!(
            encrypt_with_material(
                b"legacy fixture",
                b"fixture-pass",
                1,
                [0x11; 16],
                [0x22; 16],
                [0x33; 32],
            )
            .unwrap(),
            fixture
        );
    }

    #[test]
    fn legacy_payload_round_trips_binary_and_text_data() {
        for plaintext in [b"encrypted data".as_slice(), b"\0\0\0\0binary\0"] {
            let encrypted = deterministic_blob(3, plaintext, b"password");
            assert_eq!(decrypt_legacy(&encrypted, b"password").unwrap(), plaintext);
        }
    }

    #[test]
    fn wrong_password_and_modified_ciphertext_are_rejected() {
        let encrypted = deterministic_blob(2, b"integrity", b"correct");
        assert_eq!(
            decrypt_legacy(&encrypted, b"wrong"),
            Err(EncryptionError::IntegrityCheckFailed)
        );

        let mut changed = encrypted;
        *changed.last_mut().unwrap() ^= 1;
        assert!(decrypt_legacy(&changed, b"correct").is_err());
    }

    #[test]
    fn malformed_input_and_excessive_round_counts_fail_before_decrypting() {
        assert_eq!(
            decrypt_legacy(&[0; 8], b"password"),
            Err(EncryptionError::MalformedHeader)
        );
        assert_eq!(
            encrypt_legacy(b"data", b""),
            Err(EncryptionError::EmptyPassword)
        );
        assert_eq!(
            encrypt_legacy(b"", b"password"),
            Err(EncryptionError::EmptyPlaintext)
        );

        let mut encrypted = deterministic_blob(1, b"data", b"password");
        encrypted[136..140].copy_from_slice(&(MAX_SUPPORTED_KEY_ENC_ROUNDS + 1).to_le_bytes());
        let mut header = LegacyHeader::parse(&encrypted).unwrap();
        header.header_hash = super::sha256(&encrypted[32..LEGACY_HEADER_SIZE]);
        encrypted[..32].copy_from_slice(&header.header_hash);
        assert_eq!(
            decrypt_legacy(&encrypted, b"password"),
            Err(EncryptionError::UnsupportedKeyEncRounds(
                MAX_SUPPORTED_KEY_ENC_ROUNDS + 1
            ))
        );
    }

    #[test]
    fn fresh_encryption_uses_legacy_default_round_count() {
        let encrypted = encrypt_legacy(b"data", b"password").unwrap();
        let header = LegacyHeader::parse(&encrypted).unwrap();
        assert_eq!(header.key_enc_rounds, LEGACY_DEFAULT_KEY_ENC_ROUNDS);
        assert_eq!(decrypt_legacy(&encrypted, b"password").unwrap(), b"data");
    }
}
