//! Lancé automatiquement par `cargo build` : compile l'interface de `ui/`.

fn main() {
    slint_build::compile("ui/app.slint").expect("Erreur dans un fichier .slint");
}
