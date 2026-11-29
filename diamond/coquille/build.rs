// Déclare les commandes de l'appli : sans permission accordée dans capabilities/, aucune n'est appelable.
// La liste doit suivre generate_handler! de src/main.rs (vérifié par src/coherence.rs).
const COMMANDES: &[&str] = &[
        "parametres_lire", "parametres_ecrire", "parametres_jeu", "parametres_cle_jeu",
        "parametres_copier_jeu", "accent_systeme", "telemetrie_instantane", "telemetrie_journal",
        "telemetrie_capacites", "hud_test", "version_etat", "version_verifier", "version_telecharger", "version_installer", "plugin_etat", "plugin_installer",
        "plugin_choisir", "jeu_lancer", "lien_ouvrir", "jeu_contenu", "steam_actus", "integration_etat",
        "steam_cle_ecrire", "steam_cle_effacer", "steam_profil", "discord_tester", "acces_info",
        "acces_session", "acces_rangs", "acces_rang_ecrire", "acces_rang_supprimer", "acces_cles",
        "acces_cles_creer", "acces_cle_revoquer", "acces_cle_utiliser", "acces_apercu", "acces_effacer",
        "acces_vtc", "atelier_etat", "atelier_profils", "atelier_profils_supprimes", "atelier_editeur",
        "atelier_analyser", "atelier_copier", "atelier_supprimer_profil", "atelier_purger", "atelier_console",
        "atelier_sauvegardes", "atelier_cams", "atelier_convoi", "atelier_dupliquer", "atelier_restaurer",
        "atelier_supprimer_copie", "atelier_bilan", "atelier_regler_console", "atelier_regler_convoi",
        "atelier_modifier", "atelier_copier_reglages", "atelier_ouvrir_copies",
        "carte_info", "carte_historique", "carte_choisir", "carte_ancienne", "carte_cache", "carte_vider_cache", "tchmap_demarrer", "tchmap_visible", "tchmap_theme", "tchmap_statut", "tchmap_preparer", "tchmap_annuler", "mods_analyser", "mods_ouvrir",
];

fn main() {
    tauri_build::try_build(
        tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(COMMANDES)),
    )
    .expect("construction Tauri impossible");
}
