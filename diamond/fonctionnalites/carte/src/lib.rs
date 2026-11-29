//! Carte (`tch-carte`) : partie « hôte » de la carte, en Rust, sans Tauri.
//!
//! - [`Tuiles`] : ancienne carte (tuiles TsMap), port de src/map.js + src/map-tileset.js ;
//! - [`CarteJeu`] : préparation de la carte depuis les fichiers du jeu (port de `carteJeu` de main.js),
//!   qui lance le programme séparé `tch-map/extraction/extraire.cjs` ;
//! - [`ServeurCarte`] : serveur TCH Map (port de `tchMap` de main.js), qui lance `tch-map/server.js`
//!   à travers `gpl/relais.cjs` ;
//! - [`message_etat`], [`message_trace`], [`nettoyer_theme`], [`lire_villes`] : fonctions pures pour
//!   l'envoi en direct que fait l'appelant.
//!
//! Aucun code GPL n'est compilé ici : TCH Map reste en Node, dans son propre processus, et ne reçoit
//! que des messages JSON. Aucun shell, aucune commande construite à partir de texte ; les seules
//! valeurs venant de l'interface sont un code de jeu (`'ets2'` | `'ats'`, autre → `'ets2'`) et un
//! chemin de tuile vérifié par une expression régulière.
mod direct;
mod extraction;
mod jeu;
mod processus;
mod serveur;
mod tuiles;
mod tuiles_http;

pub use direct::{lire_villes, message_etat, message_theme, message_trace, nettoyer_theme};
pub use jeu::{CarteJeu, Progression, CARTE_FORMAT};
pub use serveur::ServeurCarte;
pub use tuiles::Tuiles;

/// Code de jeu vérifié : `'ats'` reste `'ats'`, tout le reste devient `'ets2'` (comme main.js).
pub fn jeu(game: &str) -> &'static str {
    if game == "ats" { "ats" } else { "ets2" }
}

#[cfg(test)]
pub(crate) mod essais {
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};
    static N: AtomicUsize = AtomicUsize::new(0);

    /// Nouveau dossier vide, propre à un test.
    pub fn dossier(nom: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("tch-carte-{}-{}-{}", std::process::id(), nom, N.fetch_add(1, Ordering::SeqCst)));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// Node pour les tests : variable TCH_NODE, sinon /opt/node22/bin/node, sinon `node` du PATH.
    pub fn node() -> PathBuf {
        if let Ok(n) = std::env::var("TCH_NODE") { return n.into(); }
        let p = PathBuf::from("/opt/node22/bin/node");
        if p.exists() { p } else { "node".into() }
    }

    /// Racine du dépôt (pour gpl/relais.cjs et tch-map/).
    pub fn depot() -> PathBuf { PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..") }
}

#[cfg(test)]
mod tests {
    #[test]
    fn code_de_jeu() {
        assert_eq!(super::jeu("ats"), "ats");
        assert_eq!(super::jeu("ets2"), "ets2");
        assert_eq!(super::jeu("../x"), "ets2");
        assert_eq!(super::jeu(""), "ets2");
    }
}
