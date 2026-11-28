// Déclare les commandes de l'appli : sans permission accordée dans capabilities/, aucune n'est appelable.
fn main() {
    let commandes = &["parametres_lire", "telemetrie_instantane", "version_etat"];
    tauri_build::try_build(
        tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(commandes)),
    )
    .expect("construction Tauri impossible");
}
