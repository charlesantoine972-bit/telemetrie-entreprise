//! Paramètres « locaux » de Diamond : les options des Paramètres qui marchent sans serveur
//! (mises à jour, sauvegarde automatique de tes données, journal, raccourcis en jeu, stockage,
//! export / import, rapport de diagnostic). Bibliothèque sans Tauri : la coquille ne fait que brancher.
//!
//! Règle de sécurité : aucune fonction ne reçoit de chemin venant de l'interface. Les dossiers sont
//! fixés ici (sous le dossier de données donné par la coquille) ; les fichiers choisis par le joueur
//! passent par la boîte de dialogue du système, ouverte par la coquille.
pub mod copies;
pub mod diagnostic;
pub mod echange;
pub mod journal;
pub mod preferences;
pub mod stockage;

pub use journal::Journal;
pub use preferences::Preferences;

/// Dossier des copies de tes données (réglages + historique), dans le dossier de données.
pub const DOSSIER_COPIES: &str = "Copies de tes données";
/// Dossier des journaux, dans le dossier de données.
pub const DOSSIER_JOURNAUX: &str = "Journaux";

/// Maintenant, en millisecondes depuis 1970.
pub fn maintenant_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// Date et heure locales « AAAA-MM-JJ_HH-MM-SS » (noms de fichiers).
pub fn horodatage(ms: i64) -> String {
    use chrono::TimeZone;
    chrono::Local.timestamp_millis_opt(ms).single().map_or_else(|| ms.to_string(), |d| d.format("%Y-%m-%d_%H-%M-%S").to_string())
}

/// Texte venu de l'interface, rendu sûr pour un fichier texte : une ligne, sans caractère de contrôle, longueur bornée.
pub fn texte_sur(t: &str, max: usize) -> String {
    t.chars().map(|c| if c.is_control() { ' ' } else { c }).take(max).collect::<String>().trim().to_string()
}

#[cfg(test)]
pub(crate) mod essais {
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// Dossier temporaire neuf, propre à un test.
    pub fn dossier(nom: &str) -> PathBuf {
        static N: AtomicUsize = AtomicUsize::new(0);
        let d = std::env::temp_dir().join(format!("tch-locaux-{}-{nom}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn texte_sur_une_ligne() {
        assert_eq!(super::texte_sur("  a\nb\u{0}c  ", 10), "a b c");
        assert_eq!(super::texte_sur("abcdef", 3), "abc");
        assert_eq!(super::horodatage(0).len(), 19);
    }
}
