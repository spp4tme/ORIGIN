//! Constantes du fichier et somme de contrôle.

pub const SIGNATURE: [u8; 4] = *b"NVC\x1A";
/// Version la plus récente. Les précédentes restent acceptées.
pub const VERSION: u16 = 5;

pub const HEADER_BYTES: usize = 16;
pub const POSITION_BYTES: usize = 12;
pub const TARGET_BYTES: usize = 6;
/// Nombre d'entrées de chacune des tables qui suivent.
pub const COUNT_BYTES: usize = 2;
pub const FUNCTION_BYTES: usize = 12;
/// Entrée d'un texte, sans ses octets, puis entrée d'un tableau.
pub const TEXT_BYTES: usize = 4;
pub const ARRAY_BYTES: usize = 2;
/// Fichier du source où une fonction est écrite.
pub const ORIGIN_BYTES: usize = 2;
pub const CHECKSUM_BYTES: usize = 4;

pub const MAX_CODE_BYTES: usize = 330_752;
/// La même borne avant la version 4.
pub const MAX_CODE_BYTES_3: usize = 327_680;
pub const MAX_POSITIONS: usize = 43_690;
/// La même borne dans un fichier de version 1.
pub const MAX_POSITIONS_1: usize = 32_768;
pub const MAX_TARGETS: usize = u16::MAX as usize;
pub const MAX_FUNCTIONS: usize = 2_978;
pub const MAX_TEXTS: usize = 16_384;
/// Octets de tous les textes, puis d'un seul.
pub const MAX_TEXTS_BYTES: usize = u16::MAX as usize;
pub const MAX_TEXT_BYTES: usize = 256;
pub const MAX_ARRAYS: usize = 16_384;
/// Au-delà, un fichier est refusé quel que soit son contenu.
pub const MAX_FILE_BYTES: usize = HEADER_BYTES
    + MAX_CODE_BYTES
    + MAX_POSITIONS * POSITION_BYTES
    + MAX_TARGETS * TARGET_BYTES
    + 4 * COUNT_BYTES
    + MAX_FUNCTIONS * FUNCTION_BYTES
    + MAX_TEXTS * TEXT_BYTES
    + MAX_TEXTS_BYTES
    + MAX_ARRAYS * ARRAY_BYTES
    + MAX_FUNCTIONS * ORIGIN_BYTES
    + CHECKSUM_BYTES;

pub const MAX_STACK: usize = 256;
/// Places de la mémoire, partagées entre les variables et les cases des tableaux.
pub const MAX_VARIABLES: usize = 1_024;
/// Fonctions en cours à la fois.
pub const MAX_CALLS: usize = 64;

/// Nombre de 2 octets placé en `at`. L'appelant a déjà contrôlé la taille.
pub(crate) fn read_u16(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([bytes[at], bytes[at + 1]])
}

/// De même, sur 4 octets.
pub(crate) fn read_u32(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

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
