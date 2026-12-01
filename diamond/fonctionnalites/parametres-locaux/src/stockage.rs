//! Place prise par l'appli dans son dossier de données, et nettoyage des fichiers temporaires.
//! Le nettoyage ne touche JAMAIS aux réglages, à l'historique, ni aux copies (profils et données).
use serde_json::{json, Value};
use std::path::Path;
use std::time::{Duration, SystemTime};

/// Taille d'un fichier ou d'un dossier (récursif, sans suivre les liens).
pub fn taille(p: &Path) -> u64 {
    let Ok(m) = std::fs::symlink_metadata(p) else { return 0 };
    if m.is_file() { return m.len(); }
    if !m.is_dir() { return 0; }
    std::fs::read_dir(p).map(|l| l.flatten().map(|e| taille(&e.path())).sum()).unwrap_or(0)
}

/// Rubriques montrées au joueur : `(identifiant, libellé, entrées du dossier de données)`.
/// Une entrée qui finit par `*` désigne tous les fichiers qui commencent ainsi.
pub const RUBRIQUES: &[(&str, &str, &[&str])] = &[
    ("reglages", "Tes réglages", &["reglages*", "preferences-locales.json"]),
    ("historique", "Ton historique de trajets", &["donnees*"]),
    ("steam", "Ta clé API Steam (chiffrée)", &["integrations.json"]),
    ("acces", "Rangs et clés (aperçu)", &["acces-apercu*"]),
    ("copiesProfils", "Copies de tes profils du jeu", &["Sauvegardes de profils"]),
    ("copiesDonnees", "Copies de tes données", &[crate::DOSSIER_COPIES]),
    ("carte", "Cache de la carte", &["Carte (cache)", "TCH Map"]),
    ("majs", "Mises à jour téléchargées", &["Mises à jour"]),
    ("journaux", "Journaux", &[crate::DOSSIER_JOURNAUX]),
];

fn correspond(nom: &str, motif: &str) -> bool {
    match motif.strip_suffix('*') { Some(debut) => nom.starts_with(debut), None => nom == motif }
}

/// `{ total, rubriques: [{id, libelle, octets}], autres }` pour le dossier de données.
pub fn inventaire(dossier: &Path) -> Value {
    let mut tailles = vec![0u64; RUBRIQUES.len()];
    let mut autres = 0u64;
    if let Ok(l) = std::fs::read_dir(dossier) {
        for e in l.flatten() {
            let nom = e.file_name().to_string_lossy().into_owned();
            let t = taille(&e.path());
            match RUBRIQUES.iter().position(|(_, _, m)| m.iter().any(|x| correspond(&nom, x))) {
                Some(i) => tailles[i] += t,
                None => autres += t,
            }
        }
    }
    let total = tailles.iter().sum::<u64>() + autres;
    let rubriques: Vec<Value> = RUBRIQUES.iter().zip(&tailles)
        .map(|((id, libelle, _), t)| json!({ "id": id, "libelle": libelle, "octets": t })).collect();
    json!({ "total": total, "rubriques": rubriques, "autres": autres })
}

/// Dossiers jamais parcourus par le nettoyage (copies du joueur).
const PROTEGES: [&str; 2] = ["Sauvegardes de profils", crate::DOSSIER_COPIES];

fn vieux(p: &Path, age: Duration, maintenant: SystemTime) -> bool {
    std::fs::symlink_metadata(p).and_then(|m| m.modified()).ok()
        .and_then(|t| maintenant.duration_since(t).ok()).is_some_and(|a| a >= age)
}

fn temporaire(nom: &str) -> bool { nom.ends_with(".tmp") || nom.ends_with(".part") }

fn balayer(dir: &Path, age: Duration, maintenant: SystemTime, bilan: &mut (u64, u64)) {
    let Ok(l) = std::fs::read_dir(dir) else { return };
    for e in l.flatten() {
        let (p, nom) = (e.path(), e.file_name().to_string_lossy().into_owned());
        let Ok(m) = std::fs::symlink_metadata(&p) else { continue };
        if m.is_dir() { if !PROTEGES.contains(&nom.as_str()) { balayer(&p, age, maintenant, bilan); } continue; }
        if m.is_file() && temporaire(&nom) && vieux(&p, age, maintenant) && std::fs::remove_file(&p).is_ok() {
            bilan.0 += 1; bilan.1 += m.len();
        }
    }
}

/// Supprime les fichiers temporaires laissés par une écriture, un téléchargement ou une analyse interrompus :
/// - dans le dossier de données : fichiers `.tmp` et `.part` vieux d'au moins `age` (hors dossiers de copies) ;
/// - dans le dossier temporaire du système : dossiers `tch-mods-*` (analyse des mods) vieux d'au moins `age`.
///
/// Renvoie `{ fichiers, octets }`.
pub fn nettoyer(dossier: &Path, temp: &Path, age: Duration, maintenant: SystemTime) -> Value {
    let mut bilan = (0u64, 0u64);
    balayer(dossier, age, maintenant, &mut bilan);
    if let Ok(l) = std::fs::read_dir(temp) {
        for e in l.flatten() {
            let (p, nom) = (e.path(), e.file_name().to_string_lossy().into_owned());
            let dossier_mods = nom.starts_with("tch-mods-") && !nom.starts_with("tch-mods-test-");
            if dossier_mods && std::fs::symlink_metadata(&p).is_ok_and(|m| m.is_dir()) && vieux(&p, age, maintenant) {
                let t = taille(&p);
                if std::fs::remove_dir_all(&p).is_ok() { bilan.0 += 1; bilan.1 += t; }
            }
        }
    }
    json!({ "fichiers": bilan.0, "octets": bilan.1 })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::essais::dossier;

    #[test]
    fn inventaire_par_rubrique() {
        let d = dossier("stockage");
        std::fs::write(d.join("reglages.json"), "12345").unwrap();
        std::fs::write(d.join("reglages.bak.json"), "123").unwrap();
        std::fs::write(d.join("donnees.json"), "1234567890").unwrap();
        std::fs::create_dir_all(d.join("Sauvegardes de profils/ets2/a")).unwrap();
        std::fs::write(d.join("Sauvegardes de profils/ets2/a/game.sii"), "xx").unwrap();
        std::fs::write(d.join("autre.txt"), "1").unwrap();
        let v = inventaire(&d);
        let r = |id: &str| v["rubriques"].as_array().unwrap().iter().find(|x| x["id"] == id).unwrap()["octets"].as_u64().unwrap();
        assert_eq!(r("reglages"), 8);
        assert_eq!(r("historique"), 10);
        assert_eq!(r("copiesProfils"), 2);
        assert_eq!(v["autres"], 1);
        assert_eq!(v["total"], 21);
    }

    #[test]
    fn nettoyage_sans_toucher_aux_donnees_ni_aux_copies() {
        let (d, t) = (dossier("nettoyage"), dossier("nettoyage-temp"));
        for f in ["reglages.json", "donnees.json", "reglages.json.tmp", "Mises à jour/x.exe.part", "Carte (cache)/t.png.12.tmp",
            "Sauvegardes de profils/a/game.sii.tmp", "Copies de tes données/copie.json.tmp"] {
            let p = d.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, "abc").unwrap();
        }
        std::fs::create_dir_all(t.join("tch-mods-1-2-3")).unwrap();
        std::fs::write(t.join("tch-mods-1-2-3/demande.json"), "{}").unwrap();
        std::fs::create_dir_all(t.join("autre-programme")).unwrap();
        // Trop récents : rien n'est supprimé (une écriture peut être en cours).
        assert_eq!(nettoyer(&d, &t, Duration::from_secs(3600), SystemTime::now())["fichiers"], 0);
        let plus_tard = SystemTime::now() + Duration::from_secs(7200);
        let b = nettoyer(&d, &t, Duration::from_secs(3600), plus_tard);
        assert_eq!(b["fichiers"], 4);
        assert!(d.join("reglages.json").exists() && d.join("donnees.json").exists());
        assert!(!d.join("reglages.json.tmp").exists() && !d.join("Mises à jour/x.exe.part").exists());
        assert!(d.join("Sauvegardes de profils/a/game.sii.tmp").exists(), "copies de profils jamais touchées");
        assert!(d.join("Copies de tes données/copie.json.tmp").exists(), "copies de données jamais touchées");
        assert!(!t.join("tch-mods-1-2-3").exists() && t.join("autre-programme").exists());
    }
}
