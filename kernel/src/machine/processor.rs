//! Segments, table des interruptions, fautes, registres du processeur, et passage de la main
//! à un programme sans droits.
//!
//! Le micrologiciel laisse ses propres tables dans une mémoire qu'il vient de rendre. Le
//! noyau installe donc les siennes dès qu'il est seul aux commandes.

use core::arch::{asm, global_asm};
use core::mem::offset_of;
use core::ops::Range;
use core::ptr;
use core::sync::atomic::{AtomicPtr, AtomicU32, Ordering};

use super::interrupts::{self, FIRST_VECTOR, LINES};
use super::reserved::Reserved;
use super::{image, memory};
use crate::Boot;
use origin_system::service::{self, Call};
use origin_system::{Fault, PROGRAM_GUARD, Space, Start};

/// Les fautes du processeur, les lignes du matériel, puis les demandes des programmes.
const VECTORS: usize = SERVICE as usize + 1;
const SERVICE: u64 = service::VECTOR as u64;

/// Fautes qui prennent une pile de secours. La pile ordinaire peut être en cause pour la
/// deuxième. Les deux autres viennent du matériel, à tout moment.
const HARDWARE_ALERT: usize = 2;
const DOUBLE_FAULT: usize = 8;
const HARDWARE_FAILURE: usize = 18;

/// Place de chaque segment dans sa table. Les deux derniers bits d'un segment de programme
/// disent son niveau de privilège, le plus bas.
const CODE: u16 = 0x08;
const DATA: u16 = 0x10;
const TASK: u16 = 0x18;
const PROGRAM_DATA: u16 = 0x28 | 3;
const PROGRAM_CODE: u16 = 0x30 | 3;

/// En mode 64 bits, ces segments couvrent toute la mémoire. Ils ne fixent que les droits,
/// ici ceux du noyau.
const CODE_SEGMENT: u64 = 0x00AF_9B00_0000_FFFF;
const DATA_SEGMENT: u64 = 0x00CF_9300_0000_FFFF;
/// Bits qui ouvrent aux programmes un segment ou une entrée des interruptions.
const FOR_PROGRAMS: u64 = 3 << 45;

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
#[repr(C)]
struct TaskState {
    unused: u32,
    /// Prise quand un programme rend la main. Ses registres s'y rangent.
    program_registers: StackTop,
    unused_too: [u32; 6],
    spare_stack: StackTop,
    unused_again: [u32; 14],
    unused_at_last: u16,
    port_rights: u16,
}

/// Fin d'une pile, en deux moitiés : le processeur ne l'aligne que sur quatre octets.
#[repr(C)]
struct StackTop([AtomicU32; 2]);

impl StackTop {
    const fn none() -> Self {
        StackTop([AtomicU32::new(0), AtomicU32::new(0)])
    }

    fn set(&self, address: u64) {
        let StackTop([low, high]) = self;
        low.store(address as u32, Ordering::Relaxed);
        high.store((address >> 32) as u32, Ordering::Relaxed);
    }
}

const _: () = {
    assert!(size_of::<Gate>() == 16);
    assert!(size_of::<TaskState>() == 104);
    assert!(offset_of!(TaskState, program_registers) == 4);
    assert!(offset_of!(TaskState, spare_stack) == 36);
    assert!(offset_of!(TaskState, port_rights) == 102);
    assert!(offset_of!(State, vector) == 15 * 8);
    // Le processeur aligne toute pile sur seize octets avant d'y écrire.
    assert!(offset_of!(Context, kernel_stack) % 16 == 0);
    assert!(offset_of!(Context, kernel_stack) == size_of::<State>());
    assert!(SERVICE == FIRST_VECTOR + LINES);
};

#[repr(C, align(16))]
struct Tables {
    gates: [Gate; VECTORS],
    segments: [u64; 7],
}

static TABLES: Reserved<Tables> = Reserved::new(Tables {
    gates: [Gate::ABSENT; VECTORS],
    segments: [0; 7],
});

static TASK_STATE: TaskState = TaskState {
    unused: 0,
    program_registers: StackTop::none(),
    unused_too: [0; 6],
    spare_stack: StackTop::none(),
    unused_again: [0; 14],
    unused_at_last: 0,
    port_rights: size_of::<TaskState>() as u16, // aucun port n'est ouvert aux programmes
};

#[repr(align(16))]
struct Stack([u8; 16 * 1024]);

/// Quand la pile ordinaire est la cause d'une panne, il en faut une autre pour la raconter.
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
    let stack = stack.0.as_ptr_range().end as u64;
    TASK_STATE.spare_stack.set(stack);
    let task = &raw const TASK_STATE as u64;
    tables.segments = [
        0,
        CODE_SEGMENT,
        DATA_SEGMENT,
        task_segment(task),
        task >> 32,
        DATA_SEGMENT | FOR_PROGRAMS,
        CODE_SEGMENT | FOR_PROGRAMS,
    ];
    let entries = (&raw const origin_entries) as u64;
    for (vector, gate) in tables.gates.iter_mut().enumerate() {
        let spared = matches!(vector, HARDWARE_ALERT | DOUBLE_FAULT | HARDWARE_FAILURE);
        *gate = Gate::to(entries + (vector * ENTRY_BYTES) as u64, u64::from(spared));
    }
    tables.gates[SERVICE as usize].0 |= FOR_PROGRAMS;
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

/// Fait appliquer les tables de pages qui commencent en `first_table`, et ferme aux
/// programmes tout ce que ces tables ne règlent pas.
///
/// # Safety
///
/// Elles doivent donner accès au noyau, à sa pile et à tout ce qu'il utilise, et rester
/// en place.
pub unsafe fn use_tables(first_table: u64) {
    /// Un programme n'entre dans le noyau que par l'interruption des demandes : `syscall` et
    /// `sysenter` n'existent pas.
    const OPTIONS: u32 = 0xC000_0080;
    const FAST_CALLS: u64 = 1;
    const FORBID_EXECUTION: u64 = 1 << 11;
    const OTHER_FAST_CALLS: u32 = 0x174;

    const PROTECT_FROM_KERNEL: u64 = 1 << 16;
    /// Les grands registres sont interdits à tous : personne n'y laisse donc rien au suivant.
    const FORBID_LARGE_REGISTERS: u64 = 1 << 3;

    const FIVE_STAGES: u64 = 1 << 12;
    /// Traductions qu'un changement de tables n'oublierait pas.
    const LASTING_PAGES: u64 = 1 << 7;
    /// Deux registres de plus, que le noyau ne remet pas en état.
    const SEGMENT_BASES: u64 = 1 << 16;
    let settings: u64;
    // SAFETY: lire ce registre ne change rien.
    unsafe { asm!("mov {}, cr4", out(reg) settings, options(nomem, nostack, preserves_flags)) };
    assert!(
        settings & FIVE_STAGES == 0,
        "le micrologiciel utilise cinq étages de tables"
    );
    // SAFETY: le noyau n'emploie rien de ce qui est fermé ici, et le reste donne un effet aux
    // droits écrits dans les tables. Pour celles-ci, voir la condition de cette fonction.
    unsafe {
        let options = read_register(OPTIONS) & !FAST_CALLS;
        write_register(OPTIONS, options | FORBID_EXECUTION);
        write_register(OTHER_FAST_CALLS, 0);
        asm!(
            "mov cr3, {tables}",
            "mov cr4, {settings}",
            "mov {rules}, cr0",
            "or {rules}, {more}",
            "mov cr0, {rules}",
            tables = in(reg) first_table,
            settings = in(reg) settings & !(LASTING_PAGES | SEGMENT_BASES),
            more = in(reg) PROTECT_FROM_KERNEL | FORBID_LARGE_REGISTERS,
            rules = out(reg) _,
            options(nostack),
        );
    }
}

/// Permet à nouveau les grands registres. Le micrologiciel peut en avoir besoin.
pub fn allow_large_registers() {
    // SAFETY: aucun programme ne reprendra la main, et le noyau ne s'en sert pas.
    unsafe { asm!("clts", options(nomem, nostack, preserves_flags)) };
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
    others: [u64; 9],
    rdi: u64,
    rsi: u64,
    rdx: u64,
    rcx: u64,
    rbx: u64,
    rax: u64,
    vector: u64,
    code: u64,
    instruction: u64,
    code_segment: u64,
    flags: u64,
    stack: u64,
    stack_segment: u64,
}

impl State {
    /// Récit de la faute qui a interrompu ce code, sur une pile bornée par la page `guard`.
    fn fault(&self, guard: Range<u64>) -> Fault {
        let address: u64;
        // SAFETY: lire ce registre ne change rien.
        unsafe { asm!("mov {}, cr2", out(reg) address, options(nomem, nostack, preserves_flags)) };
        Fault {
            vector: self.vector,
            code: self.code,
            instruction: self.instruction,
            stack: self.stack,
            address,
            kernel: image::addresses(),
            guard,
        }
    }
}

/// Registres d'un programme sans droits, tant que le noyau a la main.
#[repr(C, align(16))]
pub struct Context {
    state: State,
    /// Sommet de la pile du noyau, tant que le programme a la main.
    kernel_stack: u64,
}

/// Pourquoi un programme a rendu la main.
pub enum Pause {
    /// Le matériel avait besoin du noyau, qui lui a répondu.
    Interrupted,
    Asked(Call),
    Fault(Fault),
}

impl Context {
    /// Registres d'un programme à sa première instruction. Rien du noyau n'y paraît.
    pub fn new(start: Start, budget: u64) -> Self {
        const INTERRUPTIBLE: u64 = 1 << 9;
        const ALWAYS_SET: u64 = 1 << 1;
        Context {
            state: State {
                others: [0; 9],
                rdi: start.file,
                rsi: start.file_bytes,
                rdx: budget,
                rcx: 0,
                rbx: 0,
                rax: 0,
                vector: 0,
                code: 0,
                instruction: start.instruction,
                code_segment: u64::from(PROGRAM_CODE),
                flags: INTERRUPTIBLE | ALWAYS_SET,
                stack: start.stack,
                stack_segment: u64::from(PROGRAM_DATA),
            },
            kernel_stack: 0,
        }
    }

    /// Donne la main au programme jusqu'à ce qu'il la rende, ou qu'elle lui soit reprise.
    pub fn resume(&mut self, space: &Space) -> Pause {
        let context: *mut Context = self;
        let registers_end = context as u64 + offset_of!(Context, kernel_stack) as u64;
        interrupts::stop();
        TASK_STATE.program_registers.set(registers_end);
        // SAFETY: les tables d'un `Space` contiennent celles du noyau, et n'ouvrent au
        // programme que ses propres pages. Ses registres n'ont jamais été à sa portée : le
        // niveau de privilège écrit par `new` n'a donc pas changé.
        unsafe { origin_enter(context, ptr::from_ref(space.first_table()) as u64) };
        let pause = match self.state.vector {
            SERVICE => Pause::Asked(Call {
                service: self.state.rax,
                steps: self.state.rdi,
                address: self.state.rsi,
                bytes: self.state.rdx,
            }),
            vector @ FIRST_VECTOR.. => {
                interrupts::answer(vector);
                Pause::Interrupted
            }
            _ => Pause::Fault(self.state.fault(PROGRAM_GUARD)),
        };
        interrupts::allow();
        pause
    }

    /// Répond à la demande que le programme vient de faire.
    pub fn reply(&mut self, answer: u64) {
        self.state.rax = answer;
    }
}

/// Programme qui a la main. Nul quand c'est le noyau.
static RUNNING: AtomicPtr<Context> = AtomicPtr::new(ptr::null_mut());

unsafe extern "C" {
    static origin_entries: u8;
}

unsafe extern "sysv64" {
    /// Charge les registres d'un programme et ses tables. Revient quand il rend la main, ses
    /// registres rangés dans `context`. Les interruptions sont coupées avant comme après.
    fn origin_enter(context: *mut Context, first_table: u64);
}

const ENTRY_BYTES: usize = 16;

// Une entrée par numéro. Le processeur n'ajoute un code que pour certaines fautes : les
// autres entrées ajoutent un zéro, pour que la pile ait toujours la même forme. La cible
// UEFI n'emploie aucun registre vectoriel, il n'y a donc que ceux-ci à sauver.
//
// Quand le code interrompu est un programme, sa pile ne sert pas : le processeur range tout
// à la fin de son `Context`. Le reconnaître à cette adresse laisse de côté les fautes qui
// ont pris la pile de secours. Celles-là sont des pannes de la machine, pas du programme.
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
    cmpq {running}(%rip), %rsp
    je origin_leave
    cld
    movq %rsp, %rdi
    movq %rsp, %rbp
    andq $-16, %rsp
    call {handler}
    movq %rbp, %rsp
origin_resume:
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

    .globl origin_enter
origin_enter:
    pushq %rbx
    pushq %rbp
    pushq %r12
    pushq %r13
    pushq %r14
    pushq %r15
    pushfq
    movq %cr3, %rax
    pushq %rax
    movq %rsp, {kernel_stack}(%rdi)
    movq %rdi, {running}(%rip)
    movq %rsi, %cr3
    xorl %eax, %eax
    movl %eax, %ds
    movl %eax, %es
    movl %eax, %fs
    movl %eax, %gs
    movq %rdi, %rsp
    jmp origin_resume

origin_leave:
    movq $0, {running}(%rip)
    movq {kernel_stack}(%rsp), %rsp
    popq %rax
    movq %rax, %cr3
    popfq
    popq %r15
    popq %r14
    popq %r13
    popq %r12
    popq %rbp
    popq %rbx
    ret
    ",
    entry_bytes = const ENTRY_BYTES,
    vectors = const VECTORS,
    handler = sym on_interrupt,
    running = sym RUNNING,
    kernel_stack = const offset_of!(Context, kernel_stack),
    options(att_syntax),
);

/// Répond à une interruption arrivée pendant que le noyau avait la main.
extern "sysv64" fn on_interrupt(state: &State) {
    if state.vector >= FIRST_VECTOR {
        return interrupts::answer(state.vector);
    }
    crate::fail(format_args!("faute {}", state.fault(memory::guard())))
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
