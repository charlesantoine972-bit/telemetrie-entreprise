//! Atelier (Truck & Coach Tools) : profils et sauvegardes ETS2 / ATS, copies de secours, console, convoi.
//! Port de src/atelier.js et des parties lecture de src/save-editor.js / src/save-tools.js (version classique).
//! Bibliothèque sans Tauri : chaque fonction publique renvoie `Ok(data)` ou `Err(message en français)`,
//! la coquille enveloppe en `{ok, data}` / `{ok: false, error}` (voir CONTRAT-NOYAU.md, section Atelier).
//! L'interface ne donne jamais de chemin : seulement des id de profil et des noms vérifiés.
//! Les fonctions lisent des fichiers parfois gros (game.sii de 10 Mo et plus) : la coquille doit les appeler
//! hors du fil principal (`spawn_blocking`).
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

mod analyse;
mod bilan;
mod config;
mod copies;
mod dechiffrer;
#[cfg(test)]
mod essais;
mod fichiers;
mod flotte;
mod jeu;
mod lecture;
mod nombres;
mod outils;
mod profils;
mod sii;

/// Réponse d'une fonction du contrat : `data` ou message d'erreur.
pub type Resultat = Result<Value, String>;

pub struct Jeu { pub code: &'static str, pub nom: &'static str, pub dossier: &'static str, pub exe: &'static str }

pub const JEUX: [Jeu; 2] = [
    Jeu { code: "ets2", nom: "Euro Truck Simulator 2", dossier: "Euro Truck Simulator 2", exe: "eurotrucks2.exe" },
    Jeu { code: "ats", nom: "American Truck Simulator", dossier: "American Truck Simulator", exe: "amtrucks.exe" },
];
const TYPES_PROFIL: [&str; 2] = ["profiles", "steam_profiles"];

/// Compétences : (clé dans la sauvegarde, libellé, rang maximum).
pub(crate) const COMPETENCES_CAMION: [(&str, &str, u32); 6] = [
    ("adr", "ADR (matières dangereuses)", 63), ("long_dist", "Longue distance", 6), ("heavy", "Cargaisons lourdes", 6),
    ("fragile", "Cargaisons fragiles", 6), ("urgent", "Livraisons urgentes", 6), ("mechanical", "Éco-conduite", 6),
];
/// Compétences du DLC Coaches : 3 rangs chacune.
pub(crate) const COMPETENCES_CAR: [(&str, &str, u32); 6] = [
    ("long_duty", "Longues tournées", 3), ("tight_schedule", "Horaires serrés", 3), ("satisfaction_increase", "Favori des passagers", 3),
    ("satisfaction_decrease", "Passagers patients", 3), ("low_acceleration", "Conduite en douceur", 3), ("ecodriving", "Éco-conduite (car)", 3),
];

/// Liste des programmes en cours (noms en minuscules). Remplaçable dans les tests.
type Sonde = Box<dyn Fn() -> Vec<String> + Send + Sync>;

pub struct Atelier {
    documents: PathBuf,
    copies: PathBuf,
    sonde: Sonde,
}

/// Un profil désigné par un id vérifié.
pub(crate) struct Profil {
    pub jeu: &'static Jeu,
    pub kind: &'static str,
    pub folder: String,
    /// Dossier du profil dans les Documents du jeu.
    pub dir: PathBuf,
    /// Dossier des copies du Hub pour ce profil.
    pub store: PathBuf,
}

impl Profil {
    pub fn id(&self) -> String { format!("{}/{}/{}", self.jeu.code, self.kind, self.folder) }
}

/// Nom simple et sûr : 1 à 64 caractères parmi ceux permis (jamais « . », « / » ni « \ »).
pub(crate) fn nom_sur(t: &str, permis: impl Fn(char) -> bool) -> bool {
    !t.is_empty() && t.len() <= 64 && t.chars().all(permis)
}

impl Atelier {
    /// `documents` : dossier Documents de l'utilisateur ; `copies` : `<données>/Sauvegardes de profils`.
    pub fn new(documents: PathBuf, copies: PathBuf) -> Self {
        Atelier { documents, copies, sonde: Box::new(jeu::programmes_en_cours) }
    }

    #[cfg(test)]
    pub(crate) fn avec_sonde(documents: PathBuf, copies: PathBuf, sonde: Sonde) -> Self {
        Atelier { documents, copies, sonde }
    }

    /// Jeu vérifié (défaut S11 : un jeu inconnu donne un message clair).
    pub(crate) fn jeu(code: &str) -> Result<&'static Jeu, String> {
        JEUX.iter().find(|j| j.code == code).ok_or_else(|| "Jeu inconnu.".to_string())
    }

    pub(crate) fn dossier_jeu(&self, j: &Jeu) -> PathBuf { self.documents.join(j.dossier) }

    /// Id `'<jeu>/<profiles|steam_profiles>/<hex>'` ; tout autre format → « Profil inconnu. ».
    pub(crate) fn resoudre(&self, id: &str) -> Result<Profil, String> {
        let inconnu = || "Profil inconnu.".to_string();
        let morceaux: Vec<&str> = id.split('/').collect();
        let [g, k, f] = morceaux[..] else { return Err(inconnu()) };
        let jeu = JEUX.iter().find(|j| j.code == g).ok_or_else(inconnu)?;
        let kind = *TYPES_PROFIL.iter().find(|t| **t == k).ok_or_else(inconnu)?;
        if !(2..=200).contains(&f.len()) || !f.bytes().all(|b| b.is_ascii_hexdigit()) { return Err(inconnu()); }
        Ok(Profil {
            jeu, kind, folder: f.to_string(),
            dir: self.dossier_jeu(jeu).join(kind).join(f),
            store: self.copies.join(jeu.code).join(kind).join(f),
        })
    }

    /// Jeux ouverts, en un seul passage sur la liste des programmes.
    fn ouverts(&self) -> Vec<&'static str> {
        let p = (self.sonde)();
        JEUX.iter().filter(|j| p.iter().any(|n| n == j.exe)).map(|j| j.code).collect()
    }

    pub(crate) fn en_cours(&self, j: &Jeu) -> bool { self.ouverts().contains(&j.code) }

    /// Refus si le jeu est ouvert : « Ferme <jeu> <suite> ».
    pub(crate) fn exiger_ferme(&self, j: &Jeu, suite: &str) -> Result<(), String> {
        if self.en_cours(j) { Err(format!("Ferme {} {suite}", j.nom)) } else { Ok(()) }
    }

    /// `atelier.status()` : `{ets2: {installed, running}, ats: {…}}`.
    pub fn status(&self) -> Resultat {
        let ouverts = self.ouverts();
        let mut m = serde_json::Map::new();
        for j in &JEUX {
            m.insert(j.code.into(), json!({ "installed": self.dossier_jeu(j).exists(), "running": ouverts.contains(&j.code) }));
        }
        Ok(Value::Object(m))
    }

    /// `atelier.editorInfo()` : le déchiffrement est intégré, donc toujours disponible.
    pub fn editor_info(&self) -> Resultat {
        let liste = |l: &[(&str, &str, u32)]| -> Vec<Value> {
            l.iter().map(|(k, lib, max)| if *k == "adr" { json!({ "key": k, "label": lib, "max": max, "adr": true }) }
                else { json!({ "key": k, "label": lib, "max": max }) }).collect()
        };
        Ok(json!({ "available": true, "truckSkills": liste(&COMPETENCES_CAMION), "coachSkills": liste(&COMPETENCES_CAR) }))
    }

    /// `atelier.apply(id, slot, edits)` : pas encore porté (voir LISEZ-MOI).
    pub fn apply(&self, _id: &str, _slot: &str, _edits: &Value) -> Resultat {
        Err("Pas encore disponible dans Diamond.".into())
    }

    /// Dossier des copies du Hub, créé si besoin (pour `atelier.openBackups`, que la coquille ouvre).
    pub fn dossier_copies(&self) -> Result<PathBuf, String> {
        std::fs::create_dir_all(&self.copies).map_err(|_| "Impossible de créer le dossier des copies.".to_string())?;
        Ok(self.copies.clone())
    }

    pub(crate) fn copies(&self) -> &Path { &self.copies }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn atelier() -> Atelier { Atelier::avec_sonde("/docs".into(), "/copies".into(), Box::new(|| vec!["amtrucks.exe".into()])) }

    #[test]
    fn id_de_profil_strict() {
        let a = atelier();
        let p = a.resoudre("ets2/profiles/4A65616E").unwrap();
        assert_eq!(p.dir, Path::new("/docs/Euro Truck Simulator 2/profiles/4A65616E"));
        assert_eq!(p.store, Path::new("/copies/ets2/profiles/4A65616E"));
        assert_eq!(p.id(), "ets2/profiles/4A65616E");
        for faux in ["", "ets2/profiles", "ets2/profiles/..", "ets2/profiles/4A/x", "ets3/profiles/4A", "ats/autre/4A",
            "ats/profiles/4", "ats/profiles/4G", "ats/profiles/../4A", &format!("ats/profiles/{}", "A".repeat(202))] {
            assert_eq!(a.resoudre(faux).err().as_deref(), Some("Profil inconnu."), "{faux}");
        }
    }

    #[test]
    fn etat_et_jeu_ouvert() {
        let a = atelier();
        let s = a.status().unwrap();
        assert_eq!(s["ats"]["running"], true);
        assert_eq!(s["ets2"]["running"], false);
        assert_eq!(s["ets2"]["installed"], false);
        assert_eq!(a.exiger_ferme(&JEUX[1], "avant de restaurer.").unwrap_err(), "Ferme American Truck Simulator avant de restaurer.");
        assert!(a.exiger_ferme(&JEUX[0], "x").is_ok());
        assert_eq!(Atelier::jeu("gta").err().as_deref(), Some("Jeu inconnu."));
    }

    #[test]
    fn infos_editeur() {
        let i = atelier().editor_info().unwrap();
        assert_eq!(i["available"], true);
        assert_eq!(i["truckSkills"][0], json!({ "key": "adr", "label": "ADR (matières dangereuses)", "max": 63, "adr": true }));
        assert_eq!(i["coachSkills"].as_array().unwrap().len(), 6);
        assert_eq!(atelier().apply("x", "y", &json!({})).unwrap_err(), "Pas encore disponible dans Diamond.");
    }
}
