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
        "locaux_preferences", "locaux_preferences_ecrire", "locaux_notifier", "locaux_alerte_hud", "locaux_stockage",
        "locaux_nettoyer", "locaux_ouvrir_dossier", "locaux_exporter", "locaux_importer", "locaux_importer_confirmer",
        "locaux_copies", "locaux_copie_restaurer", "locaux_journal", "locaux_diagnostic",
];

/// Notes de version de Diamond (../NOTES-VERSION.md) converties pour l'écran « Notes de version » de l'appli :
/// `[{version, date, titre, notes: [[rubrique, texte]]}]`. Une seule source : le fichier Markdown.
/// Les sections « en préparation » ne sont pas montrées.
fn notes_diamond() -> String {
    println!("cargo:rerun-if-changed=../NOTES-VERSION.md");
    let texte = std::fs::read_to_string("../NOTES-VERSION.md").unwrap_or_default();
    let mois = ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"];
    let propre = |s: &str| s.replace("**", "").replace('`', "");
    let mut sorties: Vec<serde_json::Value> = Vec::new();
    for section in texte.split("\n## ").skip(1) {
        let mut lignes = section.lines();
        let tete = lignes.next().unwrap_or("");
        if tete.contains("en préparation") { continue; }
        // « Diamond 0.1 à 0.5 — 28 et 29 novembre 2026 · Préversions »
        let (gauche, titre) = tete.split_once(" · ").unwrap_or((tete, ""));
        let (nom, quand) = gauche.split_once(" — ").unwrap_or((gauche, ""));
        let version = format!("Diamond {}", nom.split_whitespace().last().unwrap_or(""));
        let mots: Vec<&str> = quand.split_whitespace().collect();
        let date = mots.iter().position(|m| mois.contains(m)).and_then(|i| {
            let jour: u32 = mots.get(i.checked_sub(1)?)?.trim_end_matches("er").parse().ok()?;   // « 1er décembre »
            let an: u32 = mots.get(i + 1)?.parse().ok()?;
            Some(format!("{an:04}-{:02}-{jour:02}", mois.iter().position(|m| m == &mots[i])? + 1))
        }).unwrap_or_default();
        let mut rubrique = "";
        let mut notes: Vec<serde_json::Value> = Vec::new();
        for l in lignes {
            let l = l.trim();
            match l {
                "**Nouveautés**" => rubrique = "nouveau",
                "**Améliorations**" => rubrique = "ameliore",
                "**Changements**" => rubrique = "change",
                "**Corrections**" => rubrique = "corrige",
                "**Préversions**" => rubrique = "preversion",
                _ if l.starts_with("**") => rubrique = "",
                _ => if let (Some(t), false) = (l.strip_prefix("- "), rubrique.is_empty()) {
                    notes.push(serde_json::json!([rubrique, propre(t)]));
                },
            }
        }
        sorties.push(serde_json::json!({ "version": version, "date": date, "titre": titre, "notes": notes }));
    }
    serde_json::Value::Array(sorties).to_string()
}

fn main() {
    let sortie = std::path::PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    std::fs::write(sortie.join("notes-diamond.json"), notes_diamond()).expect("notes de version");
    tauri_build::try_build(
        tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(COMMANDES)),
    )
    .expect("construction Tauri impossible");
}
