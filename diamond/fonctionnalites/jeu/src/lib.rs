//! Jeu et plugin : trouver ETS2 / ATS (Steam + dossiers ajoutés à la main), installer le plugin
//! de télémétrie, inventaire du contenu installé, lancement par Steam et liens connus.
//! Port de `src/plugin-installer.js`, `src/game-content.js` et des handlers `game:launch` /
//! `link:open` de main.js (voir CONTRAT-NOYAU.md). Bibliothèque sans Tauri.
use std::path::{Path, PathBuf};

mod contenu;
mod detection;
mod installation;
mod outils;
mod steam;

pub use contenu::{archives, contenu, contenu_avec, racine_depuis_journal};
pub use detection::{dossier_bin, dossier_de_jeu_valide, trouver_jeux, trouver_jeux_dans, Jeu};
pub use installation::{installer, installer_dans, DLL_NAME};
pub use steam::{analyser_vdf, bibliotheques, racine_steam};

/// Les deux jeux : identifiant, nom complet (aussi le nom du dossier dans Documents), dossier Steam.
pub const JEUX: [(&str, &str, &str); 2] = [
    ("ets2", "Euro Truck Simulator 2", "Euro Truck Simulator 2"),
    ("ats", "American Truck Simulator", "American Truck Simulator"),
];

/// Numéros Steam des jeux (`STEAM_IDS` de main.js).
const STEAM_IDS: [(&str, u32); 2] = [("ets2", 227_300), ("ats", 270_880)];

/// Liens connus de `openLink(key)` : jamais d'adresse libre venant de l'interface.
const LIENS: [(&str, &str); 5] = [
    ("truckersmp", "https://truckersmp.com"),
    ("trucky", "https://truckyapp.com"),
    ("trucksbook", "https://trucksbook.eu"),
    ("haulmp", "https://haulmp.com"),
    ("github", "https://github.com/charlesantoine972-bit/telemetrie-entreprise/releases"),
];

/// Adresse web d'un lien connu (`truckersmp`, `trucky`, `trucksbook`, `haulmp`, `github`).
pub fn lien(cle: &str) -> Option<&'static str> {
    LIENS.iter().find(|(k, _)| *k == cle).map(|(_, url)| *url)
}

/// Adresse de lancement par Steam (`steam://rungameid/227300` ou `…/270880`), jeu vérifié.
/// L'appelant installe d'abord le plugin ([`installer`]), comme `game:launch`.
pub fn adresse_lancement(jeu: &str) -> Option<String> {
    STEAM_IDS.iter().find(|(id, _)| *id == jeu).map(|(_, n)| format!("steam://rungameid/{n}"))
}

/// Dossier des mods du jeu donné (`Documents\<nom du jeu>\mod`), s'il existe.
/// Corrige G16 : l'appelant passe le jeu actif (la version classique ouvrait toujours celui d'ETS2).
pub fn dossier_mods(documents: &Path, jeu: &str) -> Option<PathBuf> {
    let (_, nom, _) = JEUX.iter().find(|(id, _, _)| *id == jeu)?;
    let dir = documents.join(nom).join("mod");
    dir.is_dir().then_some(dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn liens_connus_seulement() {
        assert_eq!(lien("truckersmp"), Some("https://truckersmp.com"));
        assert_eq!(lien("github"), Some("https://github.com/charlesantoine972-bit/telemetrie-entreprise/releases"));
        for k in ["trucky", "trucksbook", "haulmp"] { assert!(lien(k).unwrap().starts_with("https://")); }
        assert_eq!(lien("https://exemple.com"), None);
        assert_eq!(lien("mods"), None, "les mods passent par dossier_mods");
    }

    #[test]
    fn lancement_par_steam() {
        assert_eq!(adresse_lancement("ets2").as_deref(), Some("steam://rungameid/227300"));
        assert_eq!(adresse_lancement("ats").as_deref(), Some("steam://rungameid/270880"));
        assert_eq!(adresse_lancement("227300"), None);
    }

    #[test]
    fn dossier_des_mods_du_jeu_actif() {
        let docs = std::env::temp_dir().join(format!("tch-jeu-mods-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&docs);
        std::fs::create_dir_all(docs.join("American Truck Simulator/mod")).unwrap();
        assert_eq!(dossier_mods(&docs, "ats"), Some(docs.join("American Truck Simulator").join("mod")), "G16 : ATS, pas ETS2");
        assert_eq!(dossier_mods(&docs, "ets2"), None, "pas de dossier : rien à ouvrir");
        assert_eq!(dossier_mods(&docs, "../x"), None);
    }
}
