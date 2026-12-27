//! Lancé automatiquement par `cargo build` : ajoute à rusty.exe son icône et
//! les informations affichées par Windows (clic droit > Propriétés > Détails).

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=icone/rusty.ico");

    // Le numéro de version est repris tout seul du Cargo.toml.
    winresource::WindowsResource::new()
        .set_icon("icone/rusty.ico")
        .set_language(0x040C) // français
        .set("ProductName", "rustyClipboad")
        .set("FileDescription", "rustyClipboad")
        .set("OriginalFilename", "rusty.exe")
        .set("LegalCopyright", "Copyright (c) 2026 Nuxhi, licence MIT")
        .compile()
        .expect("Impossible d'ajouter l'icône à rusty.exe");
}
