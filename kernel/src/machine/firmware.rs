//! Échanges avec le micrologiciel, de l'entrée dans le noyau jusqu'à l'extinction.
//!
//! Les structures suivent la spécification UEFI. Les parties que le noyau n'utilise
//! pas gardent leur place sous forme d'entiers.

use core::arch::asm;
use core::ffi::c_void;
use core::mem::offset_of;
use core::ptr;
use core::slice;
use core::sync::atomic::{AtomicBool, AtomicPtr, Ordering};

use nova_vm::format::MAX_FILE_BYTES;
use origin_system::MemoryMap;

use super::keyboard::Keyboard;
use super::memory::{self, Memory};
use super::reserved::Reserved;
use super::screen::Screen;
use super::{clock, interrupts, processor};
use crate::{Boot, File as BootFile, ORDER_PATH, program};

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
    timers_drivers_and_handles: [usize; 10],
    locate_protocol: LocateProtocol,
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

/// Carte graphique, déjà réglée par le micrologiciel.
#[repr(C)]
struct Graphics {
    query_set_and_copy: [usize; 3],
    mode: *const GraphicsMode,
}

#[repr(C)]
struct GraphicsMode {
    count_and_current: [u32; 2],
    shape: *const GraphicsShape,
    shape_bytes: usize,
    points: u64,
    points_bytes: usize,
}

#[repr(C)]
struct GraphicsShape {
    version: u32,
    width: u32,
    height: u32,
    format: u32,
    masks: [u32; 4],
    stride: u32,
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
const GRAPHICS: Guid = Guid(
    0x9042_A9DE,
    0x23DC,
    0x4A38,
    [0x96, 0xFB, 0x7A, 0xDE, 0xD0, 0x80, 0x51, 0x6A],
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
type LocateProtocol = unsafe extern "efiapi" fn(
    service: *const Guid,
    registration: *const c_void,
    interface: *mut *mut c_void,
) -> Status;
type ResetSystem =
    unsafe extern "efiapi" fn(kind: u32, status: Status, bytes: usize, data: *const u8);

const READ_ONLY: u64 = 1;

// Un champ mal placé appellerait une autre fonction du micrologiciel. Le compilateur
// vérifie donc chaque décalage.
const _: () = {
    assert!(offset_of!(SystemTable, runtime) == 88);
    assert!(offset_of!(SystemTable, boot) == 96);
    assert!(offset_of!(BootServices, get_memory_map) == 0x38);
    assert!(offset_of!(BootServices, handle_protocol) == 0x98);
    assert!(offset_of!(BootServices, exit_boot_services) == 0xE8);
    assert!(offset_of!(BootServices, locate_protocol) == 0x140);
    assert!(offset_of!(Graphics, mode) == 24);
    assert!(offset_of!(GraphicsMode, points) == 24);
    assert!(offset_of!(GraphicsShape, stride) == 32);
    assert!(offset_of!(RuntimeServices, reset_system) == 0x68);
    assert!(offset_of!(LoadedImage, device) == 24);
    assert!(offset_of!(Volume, open_volume) == 8);
    assert!(offset_of!(File, open) == 8);
    assert!(offset_of!(File, read) == 32);
    assert!(size_of::<Guid>() == 16);
};

/// Services encore permis après la sortie du micrologiciel. Nul avant `efi_main`.
static RUNTIME: AtomicPtr<RuntimeServices> = AtomicPtr::new(ptr::null_mut());

/// Carte de la mémoire, en mots de 8 octets pour respecter l'alignement attendu.
static MAP: Reserved<[u64; 8 * 1024]> = Reserved::new([0; 8 * 1024]);
/// Un octet de plus que la limite : un fichier trop long se voit.
static PROGRAM: Reserved<[u8; MAX_FILE_BYTES + 1]> = Reserved::new([0; MAX_FILE_BYTES + 1]);
/// Bien plus que le plus long des ordres.
static ORDER: Reserved<[u8; 64]> = Reserved::new([0; 64]);

/// Point d'entrée appelé par le micrologiciel.
// SAFETY: aucun autre symbole du programme ne porte ce nom.
#[unsafe(no_mangle)]
extern "efiapi" fn efi_main(image: Handle, system: *const SystemTable) -> ! {
    // SAFETY: le micrologiciel passe une table valide pendant toute cette fonction.
    let (boot, runtime) = unsafe { ((*system).boot, (*system).runtime) };
    RUNTIME.store(runtime, Ordering::Relaxed);
    // Le micrologiciel sait lire le volume. Le noyau en profite avant de l'écarter.
    let order = read_file(image, boot, ORDER_PATH, &ORDER);
    let program = read_file(image, boot, program::PATH, &PROGRAM);
    let screen = find_screen(boot);
    let map = leave_firmware(image, boot);
    processor::install();
    // SAFETY: le micrologiciel vient de donner cette carte et de partir.
    let mut memory = unsafe { Memory::new(map) };
    let stack = memory::protect(&mut memory, map, screen.as_ref().map(Screen::addresses));
    clock::start();
    interrupts::start();
    let boot = Boot {
        memory,
        screen,
        keyboard: Keyboard::start(),
        order,
        program,
    };
    // SAFETY: cette pile vient d'être réservée pour le noyau.
    unsafe { processor::start_on(stack, boot) }
}

/// Lit un fichier du volume de démarrage, au plus autant d'octets que `buffer` en
/// contient. Rien n'est refermé : le micrologiciel va disparaître.
fn read_file<const N: usize>(
    image: Handle,
    boot: *const BootServices,
    path: &str,
    buffer: &'static Reserved<[u8; N]>,
) -> BootFile {
    let mut wide = [0; 64];
    assert!(path.len() < wide.len(), "chemin trop long");
    for (unit, character) in wide.iter_mut().zip(path.encode_utf16()) {
        *unit = character;
    }
    let buffer = buffer.take().expect("chaque fichier est lu une fois");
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

/// Écran que le micrologiciel a réglé. Absent si la machine n'en a pas, ou si ses points
/// ne sont pas de simples mots en mémoire.
fn find_screen(boot: *const BootServices) -> Option<Screen> {
    const RED_FIRST: u32 = 0;
    const BLUE_FIRST: u32 = 1;
    let mut found = ptr::null_mut();
    // SAFETY: le micrologiciel est encore aux commandes. Chaque structure vient de lui,
    // après un code de succès.
    let (mode, shape) = unsafe {
        succeed(((*boot).locate_protocol)(
            &GRAPHICS,
            ptr::null(),
            &mut found,
        ))
        .ok()?;
        let mode = &*(*found.cast::<Graphics>()).mode;
        (mode, &*mode.shape)
    };
    if !matches!(shape.format, RED_FIRST | BLUE_FIRST) {
        return None;
    }
    let sizes = [shape.width, shape.height, shape.stride].map(|size| size as usize);
    // SAFETY: le micrologiciel donne la place de l'écran et cessera d'y écrire en partant.
    unsafe {
        Screen::new(
            mode.points,
            mode.points_bytes,
            sizes.into(),
            shape.format == RED_FIRST,
        )
    }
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
fn leave_firmware(image: Handle, boot: *const BootServices) -> MemoryMap<'static> {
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

/// Façon de quitter le système. Valeurs fixées par la spécification UEFI.
#[derive(Clone, Copy)]
#[repr(u32)]
pub enum Leave {
    Restart = 0,
    PowerOff = 2,
}

/// Éteint ou redémarre la machine. Si le micrologiciel ignore la demande, la met en
/// attente.
pub fn leave(how: Leave) -> ! {
    // Une panne dans le micrologiciel ramènerait ici : la demande n'est faite qu'une fois.
    static ASKED: AtomicBool = AtomicBool::new(false);
    interrupts::stop();
    let runtime = RUNTIME.load(Ordering::Relaxed);
    if !runtime.is_null() && !ASKED.swap(true, Ordering::Relaxed) {
        // SAFETY: cette table reste valide après la sortie du micrologiciel. Les tables de
        // pages du noyau laissent ce service à sa place, avec tous ses droits.
        unsafe { ((*runtime).reset_system)(how as u32, SUCCESS, 0, ptr::null()) };
    }
    loop {
        // SAFETY: interruptions coupées, le processeur attend sans rien modifier.
        unsafe { asm!("hlt", options(nomem, nostack)) };
    }
}
