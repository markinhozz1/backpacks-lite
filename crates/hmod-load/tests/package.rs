use hmod_load::{check_block_parts, load_hmod_file};
use std::path::Path;

#[test]
fn mod_source_has_no_duplicate_block_parts() {
    let source = include_str!("../../../mod/src/lib.rs");
    let check = check_block_parts(source);
    assert!(
        check.refused.is_empty(),
        "partes duplicadas recusadas pelo servidor: {:?}",
        check.refused
    );
}

#[test]
fn built_hmod_passes_loader_checks_when_present() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("dist")
        .join("backpacks_lite.hmod");
    if !path.exists() {
        return;
    }
    let report = load_hmod_file(&path).expect("dist/backpacks_lite.hmod inválido");
    assert_eq!(report.id, "backpacks_lite");
    assert!(report.wasm_bytes > 0);
}
