//! Compare le compilateur aux fichiers `corpus/nvc-*/valides.tsv`, produits par un second
//! compilateur, indépendant.

mod common;

use std::fs;

use common::{
    assert_no_gap, nova, program, project, stderr, temporary, valid_files, write_temporary,
};
use nova_vm::format::{CHECKSUM_BYTES, checksum};

fn hexadecimal(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02X}")).collect()
}

fn compiled(name: &str) -> Vec<u8> {
    let source = fs::read(program(name)).expect("programme du corpus");
    nova::compile(&nova::analyze(&source).expect("programme valide"))
}

/// La version 4 est réservée aux textes et aux tableaux, la version 3 aux fonctions.
#[test]
fn compiled_programs_have_exactly_the_expected_bytes() {
    let rows = [valid_files(2), valid_files(3), valid_files(4)].concat();
    let mut gaps = Vec::new();
    for [name, _, _, expected] in &rows {
        let file = hexadecimal(&compiled(name));
        if file != *expected {
            gaps.push(format!("{name}\n  attendu {expected}\n  obtenu  {file}"));
        }
    }
    assert_no_gap(&gaps, rows.len());
}

/// Seules la version et la somme de contrôle distinguent un programme NOVA-0 de sa
/// traduction d'origine.
#[test]
fn a_nova_0_program_keeps_its_code() {
    let rows = valid_files(1);
    let mut gaps = Vec::new();
    for [name, _, _, expected] in &rows {
        let mut file = compiled(name);
        file[4] = 1;
        let end = file.len() - CHECKSUM_BYTES;
        let sum = checksum(&file[..end]);
        file[end..].copy_from_slice(&sum.to_le_bytes());
        if hexadecimal(&file) != *expected {
            gaps.push(name.clone());
        }
    }
    assert_no_gap(&gaps, rows.len());
}

#[test]
fn command_writes_the_same_file_each_time() {
    let example = project("examples/tours.nova");
    let rows = valid_files(2);
    let [.., expected] = rows
        .iter()
        .find(|[name, ..]| name == "nova-0/tours-6")
        .expect("cas tours-6");
    for name in ["tours-a.nvc", "tours-b.nvc"] {
        let target = temporary(name);
        let output = nova(&["compile".as_ref(), example.as_os_str(), target.as_os_str()]);
        assert_eq!(
            (stderr(&output).as_str(), output.status.code()),
            ("", Some(0))
        );
        assert_eq!(output.stdout, b"");
        assert_eq!(
            hexadecimal(&fs::read(target).expect("fichier produit")),
            *expected
        );
    }
}

#[test]
fn refused_source_leaves_the_target_untouched() {
    let source = write_temporary("refuse.nova", b"print(tour);\n");
    let target = write_temporary("ancien.nvc", b"ancien contenu");
    let output = nova(&["compile".as_ref(), source.as_os_str(), target.as_os_str()]);
    assert!(
        stderr(&output).contains("refuse.nova:1:7: erreur[N401]: "),
        "{}",
        stderr(&output)
    );
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(fs::read(target).expect("fichier intact"), b"ancien contenu");
}

#[test]
fn target_must_be_named_nvc() {
    let source = write_temporary("a-proteger.nova", b"print(1);\n");
    let output = nova(&["compile".as_ref(), source.as_os_str(), source.as_os_str()]);
    assert!(stderr(&output).contains(".nvc"), "{}", stderr(&output));
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(fs::read(source).expect("source intact"), b"print(1);\n");
}
