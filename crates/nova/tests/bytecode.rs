//! Compare le compilateur à `corpus/nvc-1/valides.tsv`, produit par un second
//! encodeur, indépendant.

mod common;

use std::fs;

use common::{assert_no_gap, nova, project, stderr, table, temporary, write_temporary};

fn hexadecimal(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02X}")).collect()
}

#[test]
fn compiled_programs_have_exactly_the_expected_bytes() {
    let rows = table::<4>("corpus/nvc-1/valides.tsv");
    let mut gaps = Vec::new();
    for [name, _, _, expected] in &rows {
        let path = project(&format!("corpus/nova-0/{name}.nova"));
        let program = nova::analyze(&fs::read(path).expect("programme du corpus"));
        let file = nova::compile(&program.expect("programme valide")).expect("compilation");
        if hexadecimal(&file) != *expected {
            gaps.push(format!(
                "{name}\n  attendu {expected}\n  obtenu  {}",
                hexadecimal(&file)
            ));
        }
    }
    assert_no_gap(&gaps, rows.len());
}

#[test]
fn command_writes_the_same_file_each_time() {
    let example = project("examples/tours.nova");
    let rows = table::<4>("corpus/nvc-1/valides.tsv");
    let [.., expected] = rows
        .iter()
        .find(|[name, ..]| name == "tours-6")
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
