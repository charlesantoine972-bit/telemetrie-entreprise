//! Outils des tests : dossiers factices (Documents, copies du Hub, profils) dans le dossier temporaire.
use crate::Atelier;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

static N: AtomicUsize = AtomicUsize::new(0);
pub const SAVE: &str = include_str!("../essais/sauvegarde.sii");

/// Nouveau dossier vide, propre à un test.
pub fn dossier(nom: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("tch-atelier-{}-{}-{}", std::process::id(), nom, N.fetch_add(1, Ordering::SeqCst)));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Atelier sur des dossiers neufs ; `ouverts` = programmes « en cours » simulés.
pub fn atelier(ouverts: &[&str]) -> (Atelier, PathBuf, PathBuf) {
    let racine = dossier("atelier");
    let (docs, copies) = (racine.join("Documents"), racine.join("Sauvegardes de profils"));
    std::fs::create_dir_all(&docs).unwrap();
    let liste: Vec<String> = ouverts.iter().map(|s| s.to_string()).collect();
    (Atelier::avec_sonde(docs.clone(), copies.clone(), Box::new(move || liste.clone())), docs, copies)
}

/// Crée un profil factice (profile.sii en clair + une sauvegarde automatique) et renvoie son id.
pub fn faux_profil(docs: &std::path::Path, jeu: &str, kind: &str, nom: &str) -> String {
    let j = Atelier::jeu(jeu).unwrap();
    let folder: String = nom.bytes().map(|b| format!("{b:02X}")).collect();
    let dir = docs.join(j.dossier).join(kind).join(&folder);
    std::fs::create_dir_all(dir.join("save/autosave")).unwrap();
    std::fs::write(dir.join("profile.sii"), format!("SiiNunit\n{{\nuser_profile : _nameless.1 {{\n profile_name: {}\n company_name: \"TCH\"\n cached_experience: 0\n}}\n}}\n", crate::sii::enc_str(nom))).unwrap();
    std::fs::write(dir.join("save/autosave/game.sii"), SAVE).unwrap();
    std::fs::write(dir.join("save/autosave/info.sii"), "SiiNunit\n{\nsave_container : _nameless.2 {\n name: \"\"\n}\n}\n").unwrap();
    format!("{jeu}/{kind}/{folder}")
}
