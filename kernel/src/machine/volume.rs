//! Fichiers du volume de démarrage. Seul le micrologiciel sait les lire : le noyau prend
//! tout ce qu'il lui faut avant de l'écarter.

use core::mem::offset_of;
use core::{ptr, slice};

use nova_vm::format::MAX_FILE_BYTES;
use origin_system::Library;

use super::firmware::{
    BootServices, Guid, Handle, NOT_FOUND, Status, allocate, interface, succeed,
};
use super::reserved::Reserved;
use crate::{File as BootFile, Programs};

/// Renseignements sur le noyau lui-même, chargé comme une application.
#[repr(C)]
struct LoadedImage {
    revision: u32,
    parent: Handle,
    system: usize,
    device: Handle,
}

#[repr(C)]
struct FileSystem {
    revision: u64,
    open_volume: OpenVolume,
}

/// Fichier ou dossier ouvert.
#[repr(C)]
struct File {
    revision: u64,
    open: OpenFile,
    close_and_delete: [usize; 2],
    read: ReadFile,
    write: usize,
    get_position: GetPosition,
    set_position: SetPosition,
}

/// Ce qu'un dossier dit d'un fichier.
#[repr(C)]
struct Entry {
    sizes: [u64; 3],
    dates: [u64; 6],
    attributes: u64,
    /// Terminé par un zéro.
    name: [u16; 256],
}

const LOADED_IMAGE: Guid = Guid(
    0x5B1B_31A1,
    0x9562,
    0x11D2,
    [0x8E, 0x3F, 0x00, 0xA0, 0xC9, 0x69, 0x72, 0x3B],
);
const FILE_SYSTEM: Guid = Guid(
    0x964E_5B22,
    0x6459,
    0x11D2,
    [0x8E, 0x39, 0x00, 0xA0, 0xC9, 0x69, 0x72, 0x3B],
);

type OpenVolume =
    unsafe extern "efiapi" fn(volume: *mut FileSystem, root: *mut *mut File) -> Status;
type OpenFile = unsafe extern "efiapi" fn(
    folder: *mut File,
    file: *mut *mut File,
    path: *const u16,
    mode: u64,
    attributes: u64,
) -> Status;
type ReadFile =
    unsafe extern "efiapi" fn(file: *mut File, bytes: *mut usize, buffer: *mut u8) -> Status;
type GetPosition = unsafe extern "efiapi" fn(file: *mut File, position: *mut u64) -> Status;
type SetPosition = unsafe extern "efiapi" fn(file: *mut File, position: u64) -> Status;

const READ_ONLY: u64 = 1;
/// Position qui désigne la fin d'un fichier.
const END: u64 = u64::MAX;
/// Attribut des dossiers.
const FOLDER: u64 = 0x10;

// Comme dans firmware.rs, un champ mal placé appellerait une autre fonction.
const _: () = {
    assert!(offset_of!(LoadedImage, device) == 24);
    assert!(offset_of!(FileSystem, open_volume) == 8);
    assert!(offset_of!(File, open) == 8);
    assert!(offset_of!(File, read) == 32);
    assert!(offset_of!(File, get_position) == 48);
    assert!(offset_of!(File, set_position) == 56);
    assert!(offset_of!(Entry, attributes) == 72);
    assert!(offset_of!(Entry, name) == 80);
};

/// Volume d'où vient le noyau.
#[derive(Clone, Copy)]
pub struct Volume {
    boot: *const BootServices,
    root: *mut File,
}

impl Volume {
    /// # Safety
    ///
    /// `boot` doit être la table du micrologiciel, encore aux commandes. Aucune copie de ce
    /// volume ne doit servir après son départ.
    pub unsafe fn open(image: Handle, boot: *const BootServices) -> Result<Self, Status> {
        let mut root = ptr::null_mut();
        // SAFETY: chaque structure vient du micrologiciel, après un code de succès.
        unsafe {
            let own_image: *mut LoadedImage = interface(boot, image, &LOADED_IMAGE)?.cast();
            let volume = interface(boot, (*own_image).device, &FILE_SYSTEM)?;
            let volume: *mut FileSystem = volume.cast();
            succeed(((*volume).open_volume)(volume, &mut root))?;
        }
        Ok(Volume { boot, root })
    }

    pub fn read(self, path: &str) -> BootFile {
        let file = self.find(self.root, &wide(path))?;
        file.map(|file| self.content(file)).transpose()
    }

    /// Lit les programmes d'un dossier. S'il n'existe pas, il n'y en a aucun.
    pub fn read_programs(self, path: &str) -> Programs {
        static LIBRARY: Reserved<Library> = Reserved::new(Library::new());
        let library = LIBRARY.take().expect("un seul dossier de programmes");
        let Some(folder) = self.find(self.root, &wide(path))? else {
            return Ok(library);
        };
        loop {
            let mut entry = Entry {
                sizes: [0; 3],
                dates: [0; 6],
                attributes: 0,
                name: [0; 256],
            };
            let mut bytes = size_of_val(&entry);
            // SAFETY: `folder` vient d'être ouvert. `bytes` borne l'écriture dans `entry`,
            // faite d'entiers.
            succeed(unsafe { ((*folder).read)(folder, &mut bytes, (&raw mut entry).cast()) })?;
            if bytes == 0 {
                return Ok(library);
            }
            if entry.attributes & FOLDER != 0 {
                continue;
            }
            let units = entry.name.into_iter().take_while(|&unit| unit != 0);
            let name = char::decode_utf16(units).map(|sign| sign.unwrap_or('\u{FFFD}'));
            library.add(name, || {
                let file = self.find(folder, &entry.name)?.ok_or(NOT_FOUND)?;
                self.content(file)
            })?;
        }
    }

    /// Ouvre un fichier ou un dossier, s'il existe.
    fn find(self, folder: *mut File, path: &[u16]) -> Result<Option<*mut File>, Status> {
        assert!(path.contains(&0), "chemin sans fin");
        let mut file = ptr::null_mut();
        // SAFETY: `folder` a été ouvert par le micrologiciel. `path` finit par un zéro.
        match unsafe { ((*folder).open)(folder, &mut file, path.as_ptr(), READ_ONLY, 0) } {
            NOT_FOUND => Ok(None),
            status => succeed(status).map(|()| Some(file)),
        }
    }

    /// Lit un fichier ouvert, au plus un octet au-delà de la limite de NOVA : s'il est trop
    /// long, cela se voit. Rien n'est refermé ni rendu, le micrologiciel va disparaître.
    fn content(self, file: *mut File) -> Result<&'static [u8], Status> {
        let mut size = 0;
        // SAFETY: `file` a été ouvert par le micrologiciel. `bytes` borne l'écriture dans
        // `buffer`, réservé pour ce fichier, et dit ensuite combien d'octets y ont été mis.
        unsafe {
            succeed(((*file).set_position)(file, END))?;
            succeed(((*file).get_position)(file, &mut size))?;
            succeed(((*file).set_position)(file, 0))?;
            let mut bytes = size.min(MAX_FILE_BYTES as u64 + 1) as usize;
            let buffer = allocate(self.boot, bytes)?;
            succeed(((*file).read)(file, &mut bytes, buffer))?;
            Ok(slice::from_raw_parts(buffer, bytes))
        }
    }
}

/// Chemin tel que le micrologiciel l'attend, terminé par un zéro.
fn wide(path: &str) -> [u16; 64] {
    let mut wide = [0; 64];
    assert!(path.len() < wide.len(), "chemin trop long");
    for (unit, character) in wide.iter_mut().zip(path.encode_utf16()) {
        *unit = character;
    }
    wide
}
