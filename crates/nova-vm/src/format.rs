//! Constantes du fichier et somme de contrôle.

pub const SIGNATURE: [u8; 4] = *b"NVC\x1A";
/// Version écrite par le compilateur. La version 1 reste acceptée.
pub const VERSION: u16 = 2;

pub const HEADER_BYTES: usize = 16;
pub const POSITION_BYTES: usize = 12;
pub const TARGET_BYTES: usize = 6;
pub const CHECKSUM_BYTES: usize = 4;

pub const MAX_CODE_BYTES: usize = 327_680;
pub const MAX_POSITIONS: usize = 43_690;
/// La même borne dans un fichier de version 1.
pub const MAX_POSITIONS_1: usize = 32_768;
pub const MAX_TARGETS: usize = u16::MAX as usize;
/// Au-delà, un fichier est refusé quel que soit son contenu.
pub const MAX_FILE_BYTES: usize = HEADER_BYTES
    + MAX_CODE_BYTES
    + MAX_POSITIONS * POSITION_BYTES
    + MAX_TARGETS * TARGET_BYTES
    + CHECKSUM_BYTES;

pub const MAX_STACK: usize = 256;
pub const MAX_VARIABLES: usize = 1_024;

/// CRC-32, le même que dans PNG et ZIP.
pub const fn checksum(bytes: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    let mut index = 0;
    while index < bytes.len() {
        crc = (crc >> 8) ^ CRC_TABLE[(crc as u8 ^ bytes[index]) as usize];
        index += 1;
    }
    !crc
}

const CRC_TABLE: [u32; 256] = {
    let mut table = [0; 256];
    let mut byte = 0;
    while byte < 256 {
        let mut crc = byte as u32;
        let mut bit = 0;
        while bit < 8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
            bit += 1;
        }
        table[byte] = crc;
        byte += 1;
    }
    table
};

// Valeur de référence du contrat, contrôlée à chaque compilation.
const _: () = assert!(checksum(b"123456789") == 0xCBF4_3926);
