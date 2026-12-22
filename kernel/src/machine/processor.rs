//! Segments, table des interruptions, fautes et registres du processeur.
//!
//! Le micrologiciel laisse ses propres tables dans une mémoire qu'il vient de rendre. Le
//! noyau installe donc les siennes dès qu'il est seul aux commandes.

use core::arch::{asm, global_asm};
use core::mem::offset_of;
use core::ptr;

use super::interrupts::{self, FIRST_VECTOR, LINES};
use super::reserved::Reserved;
use super::{image, memory};
use crate::Boot;
use crate::fault::Fault;

/// Les fautes du processeur, puis les lignes du matériel.
const VECTORS: usize = (FIRST_VECTOR + LINES) as usize;
const DOUBLE_FAULT: usize = 8;

/// Place de chaque segment dans sa table.
const CODE: u16 = 0x08;
const DATA: u16 = 0x10;
const TASK: u16 = 0x18;

/// En mode 64 bits, ces segments couvrent toute la mémoire. Ils ne fixent que les droits,
/// ici ceux du noyau.
const CODE_SEGMENT: u64 = 0x00AF_9B00_0000_FFFF;
const DATA_SEGMENT: u64 = 0x00CF_9300_0000_FFFF;

/// Entrée de la table des interruptions.
#[derive(Clone, Copy)]
#[repr(C)]
struct Gate(u64, u64);

impl Gate {
    const ABSENT: Gate = Gate(0, 0);

    /// Mène à `entry`, interruptions coupées. `spare_stack` choisit une pile de secours,
    /// zéro garde celle du code interrompu.
    fn to(entry: u64, spare_stack: u64) -> Self {
        const PRESENT_INTERRUPT: u64 = 0x8E;
        let low = entry & 0xFFFF | u64::from(CODE) << 16 | spare_stack << 32;
        let high = PRESENT_INTERRUPT << 40 | (entry >> 16 & 0xFFFF) << 48;
        Gate(low | high, entry >> 32)
    }
}

/// État que le processeur consulte pour changer de pile.
#[repr(C, packed(4))]
struct TaskState {
    unused: u32,
    privileged_stacks: [u64; 3],
    unused_too: u64,
    spare_stacks: [u64; 7],
    unused_again: [u16; 5],
    port_rights: u16,
}

const _: () = {
    assert!(size_of::<Gate>() == 16);
    assert!(size_of::<TaskState>() == 104);
    assert!(offset_of!(TaskState, spare_stacks) == 36);
    assert!(offset_of!(TaskState, port_rights) == 102);
    assert!(offset_of!(State, vector) == 15 * 8);
};

#[repr(C, align(16))]
struct Tables {
    gates: [Gate; VECTORS],
    segments: [u64; 5],
    task: TaskState,
}

static TABLES: Reserved<Tables> = Reserved::new(Tables {
    gates: [Gate::ABSENT; VECTORS],
    segments: [0; 5],
    task: TaskState {
        unused: 0,
        privileged_stacks: [0; 3],
        unused_too: 0,
        spare_stacks: [0; 7],
        unused_again: [0; 5],
        port_rights: size_of::<TaskState>() as u16, // aucun port n'est ouvert aux autres
    },
});

#[repr(align(16))]
struct Stack([u8; 16 * 1024]);

/// Pile de la faute double. Quand la pile ordinaire est la cause de la panne, il en faut
/// une autre pour la raconter.
static SPARE_STACK: Reserved<Stack> = Reserved::new(Stack([0; 16 * 1024]));

/// Forme attendue par `lgdt` et `lidt`.
#[repr(C, packed)]
struct TableAddress {
    last_byte: u16,
    address: u64,
}

impl TableAddress {
    fn of<T>(table: &'static T) -> Self {
        TableAddress {
            last_byte: (size_of::<T>() - 1) as u16,
            address: ptr::from_ref(table) as u64,
        }
    }
}

/// Installe les tables du noyau. À partir d'ici, chaque faute a un nom.
pub fn install() {
    let stack = SPARE_STACK.take().expect("pile de secours déjà prise");
    let tables = TABLES.take().expect("tables déjà installées");
    tables.task.spare_stacks[0] = stack.0.as_ptr_range().end as u64;
    let task = (&raw const tables.task) as u64;
    tables.segments = [
        0,
        CODE_SEGMENT,
        DATA_SEGMENT,
        task_segment(task),
        task >> 32,
    ];
    let entries = (&raw const origin_entries) as u64;
    for (vector, gate) in tables.gates.iter_mut().enumerate() {
        let spare_stack = u64::from(vector == DOUBLE_FAULT);
        *gate = Gate::to(entries + (vector * ENTRY_BYTES) as u64, spare_stack);
    }
    let tables: &'static Tables = tables;
    let segments = TableAddress::of(&tables.segments);
    let gates = TableAddress::of(&tables.gates);
    // SAFETY: les deux tables viennent d'être remplies et vivent aussi longtemps que le
    // noyau. Les nouveaux segments ont les mêmes droits que ceux du micrologiciel : le
    // code continue à l'instruction suivante, avec la même pile.
    unsafe {
        asm!(
            "cli",
            "lgdt [{segments}]",
            "push {code}",
            "lea {next}, [rip + 2f]",
            "push {next}",
            "retfq",
            "2:",
            "mov ds, {data:x}",
            "mov es, {data:x}",
            "mov ss, {data:x}",
            "mov fs, {none:x}",
            "mov gs, {none:x}",
            "ltr {task:x}",
            "lidt [{gates}]",
            segments = in(reg) &raw const segments,
            gates = in(reg) &raw const gates,
            code = in(reg) u64::from(CODE),
            data = in(reg) u64::from(DATA),
            task = in(reg) u64::from(TASK),
            none = in(reg) 0_u64,
            next = out(reg) _,
        )
    };
}

/// Première moitié du segment qui désigne l'état de la tâche.
fn task_segment(address: u64) -> u64 {
    const AVAILABLE_TASK: u64 = 0x89;
    let last_byte = size_of::<TaskState>() as u64 - 1;
    last_byte | (address & 0xFF_FFFF) << 16 | AVAILABLE_TASK << 40 | (address >> 24 & 0xFF) << 56
}

/// Fait appliquer les tables de pages qui commencent en `first_table`.
///
/// # Safety
///
/// Elles doivent donner accès au noyau, à sa pile et à tout ce qu'il utilise, et rester
/// en place.
pub unsafe fn use_tables(first_table: u64) {
    const OPTIONS: u32 = 0xC000_0080;
    const FORBID_EXECUTION: u64 = 1 << 11;
    const PROTECT_FROM_KERNEL: u64 = 1 << 16;
    const FIVE_STAGES: u64 = 1 << 12;
    let stages: u64;
    // SAFETY: lire ce registre ne change rien.
    unsafe { asm!("mov {}, cr4", out(reg) stages, options(nomem, nostack, preserves_flags)) };
    assert!(
        stages & FIVE_STAGES == 0,
        "le micrologiciel utilise cinq étages de tables"
    );
    // SAFETY: les deux options ne font que donner un effet aux droits écrits dans les
    // tables. Pour celles-ci, voir la condition de cette fonction.
    unsafe {
        write_register(OPTIONS, read_register(OPTIONS) | FORBID_EXECUTION);
        asm!(
            "mov cr3, {tables}",
            "mov {rules}, cr0",
            "or {rules}, {protect}",
            "mov cr0, {rules}",
            tables = in(reg) first_table,
            protect = in(reg) PROTECT_FROM_KERNEL,
            rules = out(reg) _,
            options(nostack),
        );
    }
}

/// Continue le démarrage sur la pile qui finit en `top`. L'ancienne ne sert plus.
///
/// # Safety
///
/// `top` doit être la fin d'une zone alignée que rien d'autre n'utilise.
pub unsafe fn start_on(top: u64, boot: Boot) -> ! {
    extern "sysv64" fn arrive(boot: *const Boot) -> ! {
        // SAFETY: `boot` est sur l'ancienne pile, intacte, et n'est lu qu'ici.
        crate::start(unsafe { boot.read() })
    }
    // SAFETY: rien de l'ancienne pile ne sert, sauf `boot`, donné par son adresse.
    unsafe {
        asm!(
            "mov rsp, {top}",
            "xor ebp, ebp",
            "call {arrive}",
            top = in(reg) top,
            arrive = sym arrive,
            in("rdi") &raw const boot,
            options(noreturn),
        )
    }
}

pub fn read_register(number: u32) -> u64 {
    let (low, high): (u32, u32);
    // SAFETY: les registres que lit ce dossier existent sur tout processeur de 64 bits.
    unsafe {
        asm!("rdmsr", in("ecx") number, out("eax") low, out("edx") high, options(nomem, nostack))
    };
    u64::from(high) << 32 | u64::from(low)
}

/// # Safety
///
/// Le registre `number` doit exister, et `value` convenir au noyau en cours.
pub unsafe fn write_register(number: u32, value: u64) {
    let (low, high) = (value as u32, (value >> 32) as u32);
    // SAFETY: garanti par l'appelant.
    unsafe { asm!("wrmsr", in("ecx") number, in("eax") low, in("edx") high, options(nostack)) };
}

/// Ce que l'assembleur a rangé sur la pile, puis ce que le processeur y a mis.
#[repr(C)]
struct State {
    registers: [u64; 15],
    vector: u64,
    code: u64,
    instruction: u64,
    code_segment: u64,
    flags: u64,
    stack: u64,
    stack_segment: u64,
}

unsafe extern "C" {
    static origin_entries: u8;
}

const ENTRY_BYTES: usize = 16;

// Une entrée par numéro. Le processeur n'ajoute un code que pour certaines fautes : les
// autres entrées ajoutent un zéro, pour que la pile ait toujours la même forme. La cible
// UEFI n'emploie aucun registre vectoriel, il n'y a donc que ceux-ci à sauver.
global_asm!(
    "
    .balign {entry_bytes}
    .globl origin_entries
origin_entries:
    .set .Lvector, 0
    .rept {vectors}
    .balign {entry_bytes}
    .if (.Lvector != 8) && ((.Lvector < 10) || (.Lvector > 14)) && (.Lvector != 17) && (.Lvector != 21) && (.Lvector != 29) && (.Lvector != 30)
    pushq $0
    .endif
    pushq $.Lvector
    jmp origin_dispatch
    .set .Lvector, .Lvector + 1
    .endr

origin_dispatch:
    pushq %rax
    pushq %rbx
    pushq %rcx
    pushq %rdx
    pushq %rsi
    pushq %rdi
    pushq %rbp
    pushq %r8
    pushq %r9
    pushq %r10
    pushq %r11
    pushq %r12
    pushq %r13
    pushq %r14
    pushq %r15
    cld
    movq %rsp, %rdi
    movq %rsp, %rbp
    andq $-16, %rsp
    call {handler}
    movq %rbp, %rsp
    popq %r15
    popq %r14
    popq %r13
    popq %r12
    popq %r11
    popq %r10
    popq %r9
    popq %r8
    popq %rbp
    popq %rdi
    popq %rsi
    popq %rdx
    popq %rcx
    popq %rbx
    popq %rax
    addq $16, %rsp
    iretq
    ",
    entry_bytes = const ENTRY_BYTES,
    vectors = const VECTORS,
    handler = sym on_interrupt,
    options(att_syntax),
);

extern "sysv64" fn on_interrupt(state: &State) {
    if state.vector >= FIRST_VECTOR {
        return interrupts::answer(state.vector);
    }
    let address: u64;
    // SAFETY: lire ce registre ne change rien.
    unsafe { asm!("mov {}, cr2", out(reg) address, options(nomem, nostack, preserves_flags)) };
    crate::fail(format_args!(
        "faute {}",
        Fault {
            vector: state.vector,
            code: state.code,
            instruction: state.instruction,
            stack: state.stack,
            address,
            kernel: image::addresses(),
            guard: memory::guard(),
        }
    ))
}

/// Pannes volontaires. Chacune revient si le processeur n'a rien signalé.
pub mod provoke {
    use core::arch::asm;
    use core::sync::atomic::AtomicU8;

    use super::FIRST_VECTOR;

    /// Adresse bien au-delà de toute mémoire, à laquelle aucune page ne répond.
    const NOWHERE: u64 = 0x7000_0000_0000;

    pub fn invalid_instruction() {
        // SAFETY: le noyau ne revient pas d'une faute.
        unsafe { asm!("ud2", options(nomem, nostack)) };
    }

    pub fn division_by_zero() {
        // SAFETY: comme ci-dessus.
        unsafe {
            asm!(
                "div {zero}",
                zero = in(reg) 0_u64,
                inout("rax") 1_u64 => _,
                inout("rdx") 0_u64 => _,
                options(nomem, nostack),
            )
        };
    }

    pub fn absent_page() {
        // SAFETY: aucune mémoire ne se trouve à cette adresse, rien ne peut être abîmé.
        unsafe { asm!("mov byte ptr [{}], 0", in(reg) NOWHERE, options(nostack)) };
    }

    /// Écrit dans le code du noyau, ici cette fonction.
    pub fn write_code() {
        rewrite(write_code as fn() as *const u8);
    }

    /// Écrit dans une constante du noyau.
    pub fn write_constant() {
        static CONSTANT: u64 = 0;
        rewrite((&raw const CONSTANT).cast());
    }

    /// Remplace un octet par sa propre valeur : sans protection, rien n'est abîmé.
    fn rewrite(address: *const u8) {
        // SAFETY: l'octet garde sa valeur. L'écriture seule est interdite.
        unsafe {
            asm!(
                "mov {byte}, byte ptr [{address}]",
                "mov byte ptr [{address}], {byte}",
                address = in(reg) address,
                byte = out(reg_byte) _,
                options(nostack),
            )
        };
    }

    /// Exécute une donnée. Sans protection, cette instruction revient aussitôt.
    pub fn run_data() {
        const RETURN: u8 = 0xC3;
        static DATA: AtomicU8 = AtomicU8::new(RETURN);
        // SAFETY: l'instruction ne modifie aucun registre.
        unsafe { asm!("call {}", in(reg) DATA.as_ptr()) };
    }

    pub fn read_zero() {
        // SAFETY: lire un octet ne change rien.
        unsafe { asm!("mov {}, byte ptr [{}]", out(reg_byte) _, in(reg) 0_u64, options(nostack)) };
    }

    /// Reçoit une interruption qu'aucun appareil n'a demandée. Vrai si le code interrompu
    /// retrouve les registres qu'une fonction a le droit de modifier.
    pub fn unexpected_interrupt() -> bool {
        const UNUSED_LINE: u64 = 7;
        let before = [1_u64, 2, 3, 4, 5, 6, 7, 8, 9];
        let mut after = before;
        let [rax, rcx, rdx, rsi, rdi, r8, r9, r10, r11] = &mut after;
        // SAFETY: le noyau répond à toutes les lignes, celle-ci comprise.
        unsafe {
            asm!(
                "int {vector}",
                vector = const FIRST_VECTOR + UNUSED_LINE,
                inout("rax") *rax,
                inout("rcx") *rcx,
                inout("rdx") *rdx,
                inout("rsi") *rsi,
                inout("rdi") *rdi,
                inout("r8") *r8,
                inout("r9") *r9,
                inout("r10") *r10,
                inout("r11") *r11,
            )
        };
        after == before
    }

    /// Prive le noyau de sa pile. La faute qui suit ne peut pas être racontée sans la
    /// pile de secours.
    pub fn lost_stack() -> ! {
        // SAFETY: le noyau ne revient pas de cette fonction, sa pile ne sert plus.
        unsafe {
            asm!(
                "mov rsp, {}",
                "push 0",
                "2:",
                "hlt",
                "jmp 2b",
                in(reg) NOWHERE,
                options(noreturn),
            )
        }
    }
}
