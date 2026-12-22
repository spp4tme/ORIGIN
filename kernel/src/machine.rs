//! Frontière avec le micrologiciel et le matériel. Seul fichier du projet qui a le
//! droit de contenir du code `unsafe`.
//!
//! Les structures suivent la spécification UEFI. Les parties que le noyau n'utilise
//! pas gardent leur place sous forme d'entiers.

#![allow(unsafe_code)]

use core::arch::asm;
use core::cell::UnsafeCell;
use core::ffi::c_void;
use core::fmt;
use core::mem::offset_of;
use core::ptr;
use core::slice;
use core::sync::atomic::{AtomicPtr, Ordering};

use crate::memory::MemoryMap;

type Handle = *mut c_void;
type Status = usize;
const SUCCESS: Status = 0;

const TABLE_HEADER_BYTES: usize = 24;

#[repr(C)]
struct SystemTable {
    header: [u8; TABLE_HEADER_BYTES],
    vendor: *const u16,
    revision: u32,
    consoles: [usize; 6],
    runtime: *mut RuntimeServices,
    boot: *const BootServices,
}

#[repr(C)]
struct BootServices {
    header: [u8; TABLE_HEADER_BYTES],
    priorities_and_pages: [usize; 4],
    get_memory_map: GetMemoryMap,
    pools_events_and_images: [usize; 21],
    exit_boot_services: ExitBootServices,
}

#[repr(C)]
struct RuntimeServices {
    header: [u8; TABLE_HEADER_BYTES],
    clock_and_variables: [usize; 10],
    reset_system: ResetSystem,
}

type GetMemoryMap = unsafe extern "efiapi" fn(
    bytes: *mut usize,
    map: *mut u8,
    key: *mut usize,
    descriptor_bytes: *mut usize,
    version: *mut u32,
) -> Status;
type ExitBootServices = unsafe extern "efiapi" fn(image: Handle, key: usize) -> Status;
type ResetSystem =
    unsafe extern "efiapi" fn(kind: u32, status: Status, bytes: usize, data: *const u8);

const SHUTDOWN: u32 = 2;

// Un champ mal placé appellerait une autre fonction du micrologiciel. Le compilateur
// vérifie donc chaque décalage.
const _: () = {
    assert!(offset_of!(SystemTable, runtime) == 88);
    assert!(offset_of!(SystemTable, boot) == 96);
    assert!(offset_of!(BootServices, get_memory_map) == 0x38);
    assert!(offset_of!(BootServices, exit_boot_services) == 0xE8);
    assert!(offset_of!(RuntimeServices, reset_system) == 0x68);
};

/// Services encore permis après la sortie du micrologiciel. Nul avant `efi_main`.
static RUNTIME: AtomicPtr<RuntimeServices> = AtomicPtr::new(ptr::null_mut());

const MAP_BYTES: usize = 64 * 1024;

#[repr(align(8))]
struct MapBuffer(UnsafeCell<[u8; MAP_BYTES]>);

// SAFETY: un seul processeur exécute le noyau, et seule `leave_firmware`, appelée une
// fois, touche à ce tampon.
unsafe impl Sync for MapBuffer {}

static MAP_BUFFER: MapBuffer = MapBuffer(UnsafeCell::new([0; MAP_BYTES]));

/// Point d'entrée appelé par le micrologiciel.
// SAFETY: aucun autre symbole du programme ne porte ce nom.
#[unsafe(no_mangle)]
extern "efiapi" fn efi_main(image: Handle, system: *const SystemTable) -> ! {
    // SAFETY: le micrologiciel passe une table valide pendant toute cette fonction.
    let (boot, runtime) = unsafe { ((*system).boot, (*system).runtime) };
    RUNTIME.store(runtime, Ordering::Relaxed);
    crate::start(leave_firmware(image, boot))
}

/// Demande au micrologiciel de rendre la machine, et garde la carte de la mémoire.
fn leave_firmware(image: Handle, boot: *const BootServices) -> MemoryMap {
    // SAFETY: cette table vient du micrologiciel, encore aux commandes à cet instant.
    let (get_memory_map, exit_boot_services) =
        unsafe { ((*boot).get_memory_map, (*boot).exit_boot_services) };
    let map = MAP_BUFFER.0.get().cast::<u8>();
    // La carte peut changer entre les deux appels. La spécification prévoit alors de
    // recommencer une fois.
    for _ in 0..2 {
        let (mut bytes, mut key, mut descriptor_bytes, mut version) = (MAP_BYTES, 0, 0, 0);
        // SAFETY: le tampon contient `bytes` octets et chaque pointeur désigne une
        // variable vivante.
        let status = unsafe {
            get_memory_map(
                &mut bytes,
                map,
                &mut key,
                &mut descriptor_bytes,
                &mut version,
            )
        };
        assert!(
            status == SUCCESS,
            "carte de la mémoire refusée, code {status:#x}"
        );
        // SAFETY: `image` est l'identifiant reçu par `efi_main`, `key` vient d'être lue.
        if unsafe { exit_boot_services(image, key) } == SUCCESS {
            // SAFETY: le micrologiciel a rempli `bytes` octets du tampon, que plus
            // personne ne modifiera.
            let map = unsafe { slice::from_raw_parts(map, bytes) };
            return MemoryMap::new(map, descriptor_bytes);
        }
    }
    panic!("le micrologiciel refuse de rendre la machine")
}

/// Éteint la machine. Si le micrologiciel ignore la demande, la met en attente.
pub fn shut_down() -> ! {
    let runtime = RUNTIME.load(Ordering::Relaxed);
    if !runtime.is_null() {
        // SAFETY: cette table reste valide après la sortie du micrologiciel, et le noyau
        // n'a pas changé l'organisation de la mémoire.
        unsafe { ((*runtime).reset_system)(SHUTDOWN, SUCCESS, 0, ptr::null()) };
    }
    loop {
        // SAFETY: interruptions coupées, le processeur attend sans rien modifier.
        unsafe { asm!("cli", "hlt", options(nomem, nostack)) };
    }
}

/// Premier port série. QEMU l'enregistre dans la trace lue par le lanceur.
pub struct Serial;

const COM1: u16 = 0x3F8;

/// Registres du port série, à partir de `COM1`.
#[derive(Clone, Copy)]
#[repr(u16)]
enum Register {
    Data = 0,
    Interrupts = 1,
    Queues = 2,
    Line = 3,
    Modem = 4,
    Status = 5,
}

impl Serial {
    /// Règle le port : 115 200 bauds, 8 bits, sans parité, un bit d'arrêt.
    pub fn open() -> Self {
        const DIVISOR_ACCESS: u8 = 0x80;
        const EIGHT_BITS: u8 = 0x03;
        write(Register::Interrupts, 0);
        write(Register::Line, DIVISOR_ACCESS);
        write(Register::Data, 1); // diviseur 1, soit 115 200 bauds
        write(Register::Interrupts, 0); // octet haut du diviseur
        write(Register::Line, EIGHT_BITS);
        write(Register::Queues, 0xC7); // files d'attente actives et vidées
        write(Register::Modem, 0x03); // prêt à émettre
        Serial
    }

    fn send(&mut self, byte: u8) {
        const CAN_SEND: u8 = 0x20;
        // Un port absent répond 0xFF : la boucle se termine donc aussi dans ce cas.
        while read(Register::Status) & CAN_SEND == 0 {}
        write(Register::Data, byte);
    }
}

impl fmt::Write for Serial {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        for byte in text.bytes() {
            if byte == b'\n' {
                self.send(b'\r');
            }
            self.send(byte);
        }
        Ok(())
    }
}

fn write(register: Register, value: u8) {
    let port = COM1 + register as u16;
    // SAFETY: ce port n'atteint que le contrôleur série, jamais la mémoire.
    unsafe {
        asm!("out dx, al", in("dx") port, in("al") value, options(nomem, nostack, preserves_flags))
    };
}

fn read(register: Register) -> u8 {
    let port = COM1 + register as u16;
    let value;
    // SAFETY: ce port n'atteint que le contrôleur série, jamais la mémoire.
    unsafe {
        asm!("in al, dx", in("dx") port, out("al") value, options(nomem, nostack, preserves_flags))
    };
    value
}
