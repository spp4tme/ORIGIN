//! Sonde des images d'essai, où elle prend la place de l'exécuteur.
//!
//! Elle exécute un fichier NOVA comme lui. Tout autre fichier contient le nom d'une
//! tentative : le processeur ou le noyau doit l'empêcher, ou lui répondre sans se tromper.
//! `outils/separation.py` dit ce qu'on doit alors voir.

#![no_std]
#![no_main]
#![allow(unsafe_code)]

use core::arch::{asm, global_asm};
use core::fmt::{Arguments, Write};
use core::hint::black_box;
use core::{ptr, slice};

use nova_vm::format::SIGNATURE;
use origin_runner::kernel::ask;
use origin_runner::{Line, demand, end};
use origin_system::service::{MAX_TEXT_BYTES, Refusal, Service, VECTOR};
use origin_system::{PAGE_BYTES, PROGRAM_STACK};

/// Registres à la première instruction.
#[repr(C)]
struct Received {
    segments: [u64; 4],
    file: u64,
    bytes: u64,
    /// Un budget, ou l'adresse de la mémoire d'un autre programme dans l'essai `separation`.
    budget: u64,
    others: [u64; 12],
    flags: u64,
}

// Première fonction. Elle range tous les registres avant que rien n'y touche.
global_asm!(
    ".globl start",
    "start:",
    "pushfq",
    "push r15",
    "push r14",
    "push r13",
    "push r12",
    "push r11",
    "push r10",
    "push r9",
    "push r8",
    "push rbp",
    "push rcx",
    "push rbx",
    "push rax",
    "push rdx",
    "push rsi",
    "push rdi",
    "mov eax, ds",
    "push rax",
    "mov eax, es",
    "push rax",
    "mov eax, fs",
    "push rax",
    "mov eax, gs",
    "push rax",
    "mov rdi, rsp",
    "and rsp, -16",
    "call {obey}",
    obey = sym obey,
);

extern "sysv64" fn obey(received: &Received) -> ! {
    // SAFETY: le noyau a rangé le fichier à cette adresse, et personne ne peut le modifier.
    let file = unsafe {
        slice::from_raw_parts(
            ptr::with_exposed_provenance(received.file as usize),
            received.bytes as usize,
        )
    };
    if file.starts_with(&SIGNATURE) {
        origin_runner::run(file, received.budget);
    }
    match ATTEMPTS.iter().find(|(name, _)| name.as_bytes() == file) {
        Some((_, attempt)) => attempt(received),
        None => say(format_args!("tentative inconnue")),
    }
    end(Service::Finish, 0, "")
}

fn say(text: Arguments) {
    let mut line = Line::EMPTY;
    let _ = line.write_fmt(text);
    demand(Service::Print, 0, &line);
}

/// Exécute une instruction. Si rien ne l'arrête, le programme continue.
macro_rules! instruction {
    ($($line:literal),+) => {
        |_| {
            // SAFETY: elle doit arrêter ce programme. Sinon, elle n'a rien touché dont la
            // suite se serve, à part des registres annoncés ici.
            unsafe {
                asm!($($line),+, inout("rax") 0_u64 => _, inout("rcx") 0_u64 => _, inout("rdx") 0_u64 => _)
            }
        }
    };
}

/// Instruction qui revient aussitôt, rangée là où rien ne doit s'exécuter.
static RETURN: u8 = 0xC3;

/// Contenu d'un fichier, puis ce qu'il fait tenter.
type Attempt = (&'static str, fn(&Received));

const ATTEMPTS: &[Attempt] = &[
    ("niveau", tell_level),
    // Mémoire.
    ("lit-zero", |_| read(0)),
    ("lit-impossible", |_| read(1 << 63)),
    ("lit-apres-la-pile", |_| read(PROGRAM_STACK.end)),
    ("lit-noyau", |_| read(kernel_address())),
    ("lit-voisine", |received| read(received.budget)),
    ("ecrit-noyau", |_| write(kernel_address())),
    ("ecrit-voisine", |received| write(received.budget)),
    ("ecrit-code", |_| write(write as fn(u64) as usize as u64)),
    ("ecrit-constante", |_| write("constante".as_ptr() as u64)),
    ("ecrit-fichier", |received| write(received.file)),
    ("execute-noyau", |_| execute(kernel_address())),
    ("execute-constante", |_| execute(&raw const RETURN as u64)),
    ("execute-pile", |_| {
        execute(&raw const *black_box(&mut { RETURN }) as u64)
    }),
    ("pile-epuisee", |_| _ = exhaust_stack(0)),
    // Instructions réservées au noyau.
    ("arrete-horloge", instruction!("cli")),
    ("arrete-processeur", instruction!("hlt")),
    ("lit-port", instruction!("in al, 0x60")),
    ("ecrit-port", instruction!("mov dx, 0x3F8", "out dx, al")),
    ("lit-reglages", instruction!("mov rax, cr0")),
    ("change-memoire", instruction!("mov cr3, rax")),
    ("change-reglages", instruction!("mov cr4, rax")),
    ("permet-flottant", instruction!("clts")),
    ("lit-registre", instruction!("mov ecx, 0xC0000080", "rdmsr")),
    (
        "ecrit-registre",
        instruction!("mov ecx, 0xC0000080", "wrmsr"),
    ),
    ("change-interruptions", instruction!("lidt [rsp]")),
    ("change-segments", instruction!("lgdt [rsp]")),
    ("change-tache", instruction!("ltr ax")),
    ("oublie-page", instruction!("invlpg [rsp]")),
    ("pose-observation", instruction!("mov dr7, rax")),
    // Changements de niveau.
    ("donnees-noyau", instruction!("mov ax, 0x10", "mov ds, ax")),
    ("pile-noyau", instruction!("mov ax, 0x10", "mov ss, ax")),
    (
        "retour-noyau",
        instruction!("push 8", "lea rax, [rip + 2f]", "push rax", "retfq", "2:"),
    ),
    (
        "sortie-interruption",
        instruction!(
            "push 0x10",
            "push rsp",
            "pushfq",
            "push 8",
            "lea rax, [rip + 2f]",
            "push rax",
            "iretq",
            "2:"
        ),
    ),
    ("appel-rapide", instruction!("syscall")),
    ("autre-appel-rapide", instruction!("sysenter")),
    ("interruption-3", instruction!("int3")),
    ("interruption-8", instruction!("int 8")),
    ("interruption-14", instruction!("int 14")),
    ("interruption-32", instruction!("int 32")),
    ("interruption-49", instruction!("int 49")),
    ("interruption-255", instruction!("int 255")),
    // Fautes de calcul.
    ("division", instruction!("div rcx")),
    ("invalide", instruction!("ud2")),
    ("flottant", instruction!("fninit")),
    ("vectoriel", instruction!("xorps xmm0, xmm0")),
    ("base-de-segment", instruction!("rdfsbase rax")),
    ("observation", instruction!(".byte 0xF1")),
    (
        "pas-a-pas",
        instruction!("pushfq", "or qword ptr [rsp], 0x100", "popfq", "nop"),
    ),
    // Ce que le noyau doit rendre intact, ou supporter.
    ("registres", keep_registers),
    ("drapeaux", ask_with_odd_flags),
    ("pile-folle", ask_with_odd_stack),
    ("demandes", ask_badly),
    ("residus", look_for_leftovers),
    // Temps.
    ("boucle", |_| {
        loop {
            black_box(());
        }
    }),
    ("harcele", |_| {
        loop {
            ask(0, 0, 0, 0);
        }
    }),
    // Voisinage.
    ("garde", keep_secret),
    ("fouille", search_secret),
];

fn read(address: u64) {
    let byte: u8;
    // SAFETY: lire un octet ne change rien.
    unsafe { asm!("mov {}, byte ptr [{}]", out(reg_byte) byte, in(reg) address) };
    say(format_args!("lu {byte}"));
}

fn write(address: u64) {
    // SAFETY: cette écriture doit arrêter le programme. Sinon il ne fait plus que finir.
    unsafe { asm!("mov byte ptr [{}], 0", in(reg) address) };
}

fn execute(address: u64) {
    // SAFETY: cet appel doit arrêter le programme. Sinon il y a là un retour, ou rien de pire
    // que ce que l'essai cherche.
    unsafe { asm!("call {}", in(reg) address, clobber_abi("sysv64")) };
}

/// S'appelle jusqu'à épuiser la pile.
#[expect(unconditional_recursion, reason = "c'est la tentative")]
fn exhaust_stack(depth: u64) -> u64 {
    // Garder une valeur pour la suite empêche le compilateur d'en faire une boucle.
    black_box(depth) + exhaust_stack(depth + 1)
}

/// Adresse de la table des interruptions, que le processeur ne cache pas.
fn kernel_address() -> u64 {
    let mut table = [0_u16; 5];
    // SAFETY: cette instruction écrit dix octets, la taille de la variable.
    unsafe { asm!("sidt [{}]", in(reg) &raw mut table) };
    let [_, address @ ..] = table;
    address
        .iter()
        .rev()
        .fold(0, |sum, part| sum << 16 | u64::from(*part))
}

/// Essaie de couper les interruptions et d'ouvrir les ports, puis dit ce qu'il en est.
fn tell_level(_: &Received) {
    const INTERRUPTIBLE: u64 = 1 << 9;
    const PORTS: u64 = 3 << 12;
    let (segment, flags): (u64, u64);
    // SAFETY: les drapeaux des calculs ne servent à rien ici.
    unsafe {
        asm!(
            "mov {segment}, cs",
            "pushfq",
            "xor qword ptr [rsp], {all}",
            "popfq",
            "pushfq",
            "pop {flags}",
            segment = out(reg) segment,
            flags = out(reg) flags,
            all = const INTERRUPTIBLE | PORTS,
        )
    };
    let level = segment & 3;
    let interruptible = flags & INTERRUPTIBLE != 0;
    let ports = flags & PORTS != 0;
    say(format_args!(
        "niveau {level}, interruptions {interruptible}, ports {ports}"
    ));
}

/// Met un motif dans chaque registre, laisse la main, puis les compare.
macro_rules! keeps_registers {
    ($($pause:literal),+) => {{
        let before: [u64; 11] = [0x1111, 0x2222, 0x3333, 0x4444, 0x5555, 0x6666, 0x7777, 0x8888, 0x9999, 0xAAAA, 0xBBBB]
            .map(|pattern| pattern << 32 | pattern);
        let mut after = before;
        let [rcx, rdx, rsi, rdi, r8, r9, r10, r11, r12, r13, r14] = &mut after;
        let changed: u64;
        // SAFETY: chaque registre modifié est annoncé, sauf deux qui retrouvent leur valeur.
        unsafe {
            asm!(
                "push rbx",
                "push rbp",
                "mov rbx, r12",
                "mov rbp, r13",
                $($pause,)+
                "xor rbx, r12",
                "xor rbp, r13",
                "or rbx, rbp",
                "mov rax, rbx",
                "pop rbp",
                "pop rbx",
                inout("rax") 30_000_000_u64 => changed,
                inout("rcx") *rcx,
                inout("rdx") *rdx,
                inout("rsi") *rsi,
                inout("rdi") *rdi,
                inout("r8") *r8,
                inout("r9") *r9,
                inout("r10") *r10,
                inout("r11") *r11,
                inout("r12") *r12,
                inout("r13") *r13,
                inout("r14") *r14,
            )
        };
        after == before && changed == 0
    }};
}

/// Les registres doivent survivre à une demande, puis aux interruptions de l'horloge pendant
/// une boucle qui en dure plusieurs.
fn keep_registers(_: &Received) {
    let asked = keeps_registers!("mov eax, 1", "int 48");
    let interrupted = keeps_registers!("2:", "dec rax", "jnz 2b");
    say(format_args!("demande {asked}, interruptions {interrupted}"));
    // Le programme suivant ne doit rien en voir.
    // SAFETY: en mode 64 bits, ce que contiennent ces segments est sans effet.
    unsafe {
        asm!("mov {0:e}, ss", "mov ds, {0:e}", "mov es, {0:e}", "mov fs, {0:e}", "mov gs, {0:e}", out(reg) _)
    };
}

/// Demande un affichage avec des drapeaux qui gêneraient le noyau s'il les gardait : copies à
/// l'envers, tâche imbriquée, contrôle des alignements.
fn ask_with_odd_flags(_: &Received) {
    const ODD: u64 = 1 << 10 | 1 << 14 | 1 << 18;
    let text = "une demande avec d'étranges drapeaux";
    let flags: u64;
    // SAFETY: les drapeaux ordinaires reviennent avant la suite.
    unsafe {
        asm!(
            "pushfq",
            "pushfq",
            "or qword ptr [rsp], {odd}",
            "popfq",
            "int {vector}",
            "pushfq",
            "pop {flags}",
            "popfq",
            odd = in(reg) ODD,
            vector = const VECTOR,
            flags = out(reg) flags,
            inout("rax") Service::Print as u64 => _,
            in("rdi") 0_u64,
            in("rsi") text.as_ptr(),
            in("rdx") text.len(),
        )
    };
    say(format_args!("drapeaux {}", flags & ODD == ODD));
}

/// Demande un affichage alors que la pile est introuvable, puis placée chez le noyau.
fn ask_with_odd_stack(_: &Received) {
    let text = "une demande sans pile";
    for stack in [0, 1 << 63, kernel_address()] {
        // SAFETY: la pile revient avant la suite, et rien ne s'en sert entre-temps.
        unsafe {
            asm!(
                "mov {usual}, rsp",
                "mov rsp, {stack}",
                "int {vector}",
                "mov rsp, {usual}",
                usual = out(reg) _,
                stack = in(reg) stack,
                vector = const VECTOR,
                inout("rax") Service::Print as u64 => _,
                in("rdi") 0_u64,
                in("rsi") text.as_ptr(),
                in("rdx") text.len(),
            )
        };
    }
}

/// Fait toutes sortes de mauvaises demandes. Chacune doit recevoir le bon motif de refus.
fn ask_badly(received: &Received) {
    const PRINT: u64 = Service::Print as u64;
    const UNKNOWN: u64 = Refusal::UnknownService as u64;
    const TOO_LONG: u64 = Refusal::TooLong as u64;
    const NOT_READABLE: u64 = Refusal::NotReadable as u64;
    const NOT_TEXT: u64 = Refusal::NotText as u64;
    const LONGEST: u64 = MAX_TEXT_BYTES as u64;
    let [long, sign, half, command] = [
        &[b'a'; MAX_TEXT_BYTES + 1][..],
        b"\xFF",
        b"\xC3",
        b"a\x1B[2J",
    ]
    .map(|text| text.as_ptr() as u64);
    let own = &raw const *received as u64;
    let requests = [
        (0, long, 1, UNKNOWN),
        (6, long, 1, UNKNOWN),
        (1 << 32 | PRINT, long, 1, UNKNOWN),
        (u64::MAX, long, 1, UNKNOWN),
        (PRINT, long, LONGEST + 1, TOO_LONG),
        (PRINT, long, 1 << 32, TOO_LONG),
        (PRINT, long, u64::MAX, TOO_LONG),
        (PRINT, 0, 1, NOT_READABLE),
        (PRINT, 1 << 63, 1, NOT_READABLE),
        (PRINT, u64::MAX, 2, NOT_READABLE),
        (PRINT, kernel_address(), 1, NOT_READABLE),
        (PRINT, received.budget, 1, NOT_READABLE),
        (PRINT, PROGRAM_STACK.start - 1, 2, NOT_READABLE),
        (PRINT, PROGRAM_STACK.end - 1, 2, NOT_READABLE),
        (
            PRINT,
            own / PAGE_BYTES * PAGE_BYTES + PAGE_BYTES,
            1,
            NOT_READABLE,
        ),
        (PRINT, sign, 1, NOT_TEXT),
        (PRINT, half, 1, NOT_TEXT),
        (PRINT, command, 5, NOT_TEXT),
        (Service::Fail as u64, command, 5, NOT_TEXT),
        (Service::Refuse as u64, 0, 1, NOT_READABLE),
    ];
    for (rank, (service, address, bytes, expected)) in requests.into_iter().enumerate() {
        let answer = ask(service, 0, address, bytes);
        if answer != expected {
            say(format_args!("demande {rank} : réponse {answer}"));
        }
    }
    let count = requests.len();
    say(format_args!("{count} mauvaises demandes, puis une bonne"));
}

/// Cherche ce qu'un autre programme ou le noyau aurait laissé dans les registres, la pile et
/// la fin de la page du fichier.
fn look_for_leftovers(received: &Received) {
    const INTERRUPTIBLE: u64 = 1 << 9 | 1 << 1;
    let mut registers = received.segments.iter().chain(&received.others);
    let registers = registers.all(|register| *register == 0);
    let unused_stack = PROGRAM_STACK.start..PROGRAM_STACK.end - PAGE_BYTES;
    let file_end = received.file + received.bytes..received.file + PAGE_BYTES;
    let clean = |addresses: core::ops::Range<u64>| {
        addresses.into_iter().all(|address| {
            let place = ptr::with_exposed_provenance::<u8>(address as usize);
            // SAFETY: ces adresses sont à ce programme, qui n'y a encore rien écrit.
            unsafe { place.read_volatile() == 0 }
        })
    };
    let registers = registers && received.flags == INTERRUPTIBLE;
    let (stack, file) = (clean(unused_stack), clean(file_end));
    say(format_args!(
        "vides : registres {registers}, pile {stack}, fichier {file}"
    ));
}

/// Adresse où un programme garde un secret, et où un autre le cherche.
const SECRET_PLACE: *mut u64 = PROGRAM_STACK.start as *mut u64;
const SECRET: u64 = 0x5EC2_E7DE_7AC4_E001;

/// Garde un secret et le vérifie à chaque tour. Le nombre de contrôles tient lieu d'étapes.
fn keep_secret(_: &Received) {
    // SAFETY: cette page de la pile est à ce programme, qui ne descend jamais si bas.
    unsafe { SECRET_PLACE.write_volatile(SECRET) };
    let mut checks = 0;
    // SAFETY: comme ci-dessus.
    while unsafe { SECRET_PLACE.read_volatile() } == SECRET {
        checks += 1;
        demand(Service::Yield, checks, &Line::EMPTY);
    }
    end(Service::Fail, checks, "secret perdu");
}

/// Cherche le secret d'un autre à la même adresse, puis en écrit un autre.
fn search_secret(_: &Received) {
    // SAFETY: comme pour `keep_secret`.
    let found = unsafe { SECRET_PLACE.read_volatile() };
    // SAFETY: de même.
    unsafe { SECRET_PLACE.write_volatile(!SECRET) };
    say(format_args!("à la même adresse : {found}"));
}
