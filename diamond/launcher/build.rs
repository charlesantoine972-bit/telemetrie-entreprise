// Commandes du launcher : sans permission accordée dans capabilities/, aucune n'est appelable.
fn main() {
    let commandes = &["versions", "lancer", "choisir", "tester", "arreter", "historique"];
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(commandes)))
        .expect("construction Tauri impossible");
}
