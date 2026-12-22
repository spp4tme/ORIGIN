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
use core::sync::atomic::{AtomicBool, AtomicPtr, Ordering};

use nova_vm::format::MAX_FILE_BYTES;

use crate::memory::MemoryMap;
use crate::program;

type Handle = *mut c_void;
type Status = usize;
const SUCCESS: Status = 0;
const NOT_FOUND: Status = 0x8000_0000_0000_000E;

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
    pools_and_events: [usize; 11],
    handle_protocol: HandleProtocol,
    searches_and_images: [usize; 9],
    exit_boot_services: ExitBootServices,
}

#[repr(C)]
struct RuntimeServices {
    header: [u8; TABLE_HEADER_BYTES],
    clock_and_variables: [usize; 10],
    reset_system: ResetSystem,
}

/// Renseignements sur le noyau lui-même, chargé comme une application.
#[repr(C)]
struct LoadedImage {
    revision: u32,
    parent: Handle,
    system: *const SystemTable,
    device: Handle,
}

/// Volume que le micrologiciel sait lire.
#[repr(C)]
struct Volume {
    revision: u64,
    open_volume: OpenVolume,
}

#[repr(C)]
struct File {
    revision: u64,
    open: OpenFile,
    close_and_delete: [usize; 2],
    read: ReadFile,
}

/// Identifiant d'une famille de services, tel qu'il est rangé en mémoire.
#[repr(C)]
struct Guid(u32, u16, u16, [u8; 8]);

const LOADED_IMAGE: Guid = Guid(
    0x5B1B_31A1,
    0x9562,
    0x11D2,
    [0x8E, 0x3F, 0x00, 0xA0, 0xC9, 0x69, 0x72, 0x3B],
);
const VOLUME: Guid = Guid(
    0x964E_5B22,
    0x6459,
    0x11D2,
    [0x8E, 0x39, 0x00, 0xA0, 0xC9, 0x69, 0x72, 0x3B],
);

type HandleProtocol = unsafe extern "efiapi" fn(
    handle: Handle,
    service: *const Guid,
    interface: *mut *mut c_void,
) -> Status;
type OpenVolume = unsafe extern "efiapi" fn(volume: *mut Volume, root: *mut *mut File) -> Status;
type OpenFile = unsafe extern "efiapi" fn(
    folder: *mut File,
    file: *mut *mut File,
    path: *const u16,
    mode: u64,
    attributes: u64,
) -> Status;
type ReadFile =
    unsafe extern "efiapi" fn(file: *mut File, bytes: *mut usize, buffer: *mut u8) -> Status;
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
const READ_ONLY: u64 = 1;

// Un champ mal placé appellerait une autre fonction du micrologiciel. Le compilateur
// vérifie donc chaque décalage.
const _: () = {
    assert!(offset_of!(SystemTable, runtime) == 88);
    assert!(offset_of!(SystemTable, boot) == 96);
    assert!(offset_of!(BootServices, get_memory_map) == 0x38);
    assert!(offset_of!(BootServices, handle_protocol) == 0x98);
    assert!(offset_of!(BootServices, exit_boot_services) == 0xE8);
    assert!(offset_of!(RuntimeServices, reset_system) == 0x68);
    assert!(offset_of!(LoadedImage, device) == 24);
    assert!(offset_of!(Volume, open_volume) == 8);
    assert!(offset_of!(File, open) == 8);
    assert!(offset_of!(File, read) == 32);
    assert!(size_of::<Guid>() == 16);
};

/// Services encore permis après la sortie du micrologiciel. Nul avant `efi_main`.
static RUNTIME: AtomicPtr<RuntimeServices> = AtomicPtr::new(ptr::null_mut());

/// Mémoire réservée dans l'image du noyau, prêtée une seule fois. Elle évite de placer
/// de gros tableaux sur la pile.
pub struct Reserved<T> {
    lent: AtomicBool,
    value: UnsafeCell<T>,
}

// SAFETY: `take` ne donne qu'un seul accès à la valeur pendant toute la vie du noyau.
unsafe impl<T: Send> Sync for Reserved<T> {}

impl<T> Reserved<T> {
    pub const fn new(value: T) -> Self {
        Reserved {
            lent: AtomicBool::new(false),
            value: UnsafeCell::new(value),
        }
    }

    /// Rend l'unique accès, puis `None` à chaque nouvel appel.
    #[expect(clippy::mut_from_ref, reason = "le drapeau garantit un prêt unique")]
    pub fn take(&'static self) -> Option<&'static mut T> {
        if self.lent.swap(true, Ordering::AcqRel) {
            return None;
        }
        // SAFETY: le drapeau vient de passer à vrai, aucun autre appel n'arrivera ici.
        Some(unsafe { &mut *self.value.get() })
    }
}

/// Carte de la mémoire, en mots de 8 octets pour respecter l'alignement attendu.
static MAP: Reserved<[u64; 8 * 1024]> = Reserved::new([0; 8 * 1024]);
/// Un octet de plus que la limite : un fichier trop long se voit.
static PROGRAM: Reserved<[u8; MAX_FILE_BYTES + 1]> = Reserved::new([0; MAX_FILE_BYTES + 1]);

/// Point d'entrée appelé par le micrologiciel.
// SAFETY: aucun autre symbole du programme ne porte ce nom.
#[unsafe(no_mangle)]
extern "efiapi" fn efi_main(image: Handle, system: *const SystemTable) -> ! {
    // SAFETY: le micrologiciel passe une table valide pendant toute cette fonction.
    let (boot, runtime) = unsafe { ((*system).boot, (*system).runtime) };
    RUNTIME.store(runtime, Ordering::Relaxed);
    // Le micrologiciel sait lire le volume. Le noyau en profite avant de l'écarter.
    let program = read_file(image, boot, program::PATH);
    crate::start(leave_firmware(image, boot), program)
}

/// Lit un fichier du volume de démarrage. Rend `None` s'il n'existe pas, ou le code
/// d'erreur du micrologiciel. Rien n'est refermé : le micrologiciel va disparaître.
fn read_file(
    image: Handle,
    boot: *const BootServices,
    path: &str,
) -> Result<Option<&'static [u8]>, Status> {
    let mut wide = [0; 64];
    assert!(path.len() < wide.len(), "chemin trop long");
    for (unit, character) in wide.iter_mut().zip(path.encode_utf16()) {
        *unit = character;
    }
    let buffer = PROGRAM.take().expect("un seul fichier par démarrage");
    let mut bytes = buffer.len();
    // SAFETY: le micrologiciel est encore aux commandes. Chaque structure vient de lui,
    // après un code de succès. `wide` finit par un zéro et `bytes` borne l'écriture dans
    // `buffer`.
    unsafe {
        let own_image: *mut LoadedImage = interface(boot, image, &LOADED_IMAGE)?.cast();
        let volume: *mut Volume = interface(boot, (*own_image).device, &VOLUME)?.cast();
        let mut root = ptr::null_mut();
        succeed(((*volume).open_volume)(volume, &mut root))?;
        let mut file = ptr::null_mut();
        match ((*root).open)(root, &mut file, wide.as_ptr(), READ_ONLY, 0) {
            NOT_FOUND => return Ok(None),
            status => succeed(status)?,
        }
        succeed(((*file).read)(file, &mut bytes, buffer.as_mut_ptr()))?;
    }
    Ok(Some(&buffer[..bytes]))
}

/// Demande au micrologiciel les services `service` d'un de ses objets.
///
/// # Safety
///
/// `boot` doit être la table du micrologiciel, encore aux commandes.
unsafe fn interface(
    boot: *const BootServices,
    handle: Handle,
    service: &Guid,
) -> Result<*mut c_void, Status> {
    let mut found = ptr::null_mut();
    // SAFETY: garanti par l'appelant. `found` est une variable vivante.
    succeed(unsafe { ((*boot).handle_protocol)(handle, service, &mut found) })?;
    Ok(found)
}

fn succeed(status: Status) -> Result<(), Status> {
    if status == SUCCESS {
        Ok(())
    } else {
        Err(status)
    }
}

/// Demande au micrologiciel de rendre la machine, et garde la carte de la mémoire.
fn leave_firmware(image: Handle, boot: *const BootServices) -> MemoryMap {
    // SAFETY: cette table vient du micrologiciel, encore aux commandes à cet instant.
    let (get_memory_map, exit_boot_services) =
        unsafe { ((*boot).get_memory_map, (*boot).exit_boot_services) };
    let map = MAP.take().expect("une seule sortie du micrologiciel");
    let (map, map_bytes) = (map.as_mut_ptr().cast::<u8>(), size_of_val(map));
    // La carte peut changer entre les deux appels. La spécification prévoit alors de
    // recommencer une fois.
    for _ in 0..2 {
        let (mut bytes, mut key, mut descriptor_bytes, mut version) = (map_bytes, 0, 0, 0);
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
