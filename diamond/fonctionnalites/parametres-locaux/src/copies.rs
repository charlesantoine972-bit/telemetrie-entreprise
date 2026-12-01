//! Copies de tes données (réglages + historique), au format d'échange, dans « Copies de tes données ».
//! - `copie-<date>.json` : sauvegarde automatique (les plus anciennes sont effacées au-delà du nombre choisi) ;
//! - `avant-import-<date>.json`, `avant-restauration-<date>.json` : faites avant de remplacer tes données
//!   (les 5 plus récentes sont gardées).
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub const AUTO: &str = "copie";
pub const AVANT_IMPORT: &str = "avant-import";
pub const AVANT_RESTAURATION: &str = "avant-restauration";
const GARDER_AVANT: usize = 5;

pub fn dossier(donnees: &Path) -> PathBuf { donnees.join(crate::DOSSIER_COPIES) }

/// Nom de copie accepté : `<préfixe connu>-AAAA-MM-JJ_HH-MM-SS[-n].json`, rien d'autre (aucun chemin).
pub fn nom_valide(nom: &str) -> bool {
    let Some(base) = nom.strip_suffix(".json") else { return false };
    let Some(reste) = [AUTO, AVANT_IMPORT, AVANT_RESTAURATION].iter().find_map(|p| base.strip_prefix(p).and_then(|r| r.strip_prefix('-'))) else { return false };
    reste.len() >= 19 && reste.len() <= 24 && reste.bytes().all(|b| b.is_ascii_digit() || b == b'-' || b == b'_')
}

fn prefixe(nom: &str) -> &'static str {
    if nom.starts_with(AVANT_IMPORT) { AVANT_IMPORT } else if nom.starts_with(AVANT_RESTAURATION) { AVANT_RESTAURATION } else { AUTO }
}

/// Écrit une copie (écriture atomique) ; renvoie son nom.
pub fn creer(donnees: &Path, quoi: &str, contenu: &Value, ms: i64) -> Result<String, String> {
    let d = dossier(donnees);
    std::fs::create_dir_all(&d).map_err(|e| format!("Dossier des copies impossible à créer : {e}."))?;
    let base = format!("{quoi}-{}", crate::horodatage(ms));
    let mut nom = format!("{base}.json");
    for n in 2..100 { if !d.join(&nom).exists() { break; } nom = format!("{base}-{n}.json"); }
    let texte = serde_json::to_string(contenu).map_err(|_| "Copie impossible.".to_string())?;
    tch_parametres::stockage::ecrire_atomique(&d.join(&nom), &texte).map_err(|e| format!("Copie impossible : {e}."))?;
    Ok(nom)
}

/// Copies présentes, de la plus récente à la plus ancienne : `[{nom, type, octets, modifie}]`.
pub fn lister(donnees: &Path) -> Vec<Value> {
    let mut l: Vec<(String, u64, i64)> = std::fs::read_dir(dossier(donnees)).map(|it| it.flatten().filter_map(|e| {
        let nom = e.file_name().to_string_lossy().into_owned();
        let m = e.metadata().ok().filter(|m| m.is_file() && nom_valide(&nom))?;
        let ms = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as i64;
        Some((nom, m.len(), ms))
    }).collect()).unwrap_or_default();
    // Le nom contient la date : il départage deux copies écrites dans la même seconde.
    l.sort_by(|a, b| b.2.cmp(&a.2).then(b.0.cmp(&a.0)));
    l.into_iter().map(|(nom, octets, ms)| json!({ "nom": nom, "type": prefixe(&nom), "octets": octets, "modifie": ms })).collect()
}

/// Efface les plus anciennes au-delà de `garder` (copies automatiques) et de 5 (copies « avant »).
pub fn limiter(donnees: &Path, garder: usize) -> usize {
    let mut vus = std::collections::HashMap::new();
    let mut effacees = 0;
    for c in lister(donnees) {
        let t = c["type"].as_str().unwrap_or(AUTO).to_string();
        let n = vus.entry(t.clone()).or_insert(0usize);
        *n += 1;
        let max = if t == AUTO { garder.max(1) } else { GARDER_AVANT };
        if *n > max && std::fs::remove_file(dossier(donnees).join(c["nom"].as_str().unwrap_or(""))).is_ok() { effacees += 1; }
    }
    effacees
}

/// Une copie automatique est-elle due ? `frequence` = « jour », « semaine » ou « jamais ».
pub fn due(donnees: &Path, frequence: &str, ms: i64) -> bool {
    let ecart: i64 = match frequence { "jour" => 86_400_000, "semaine" => 7 * 86_400_000, _ => return false };
    let derniere = lister(donnees).into_iter().find(|c| c["type"] == AUTO).and_then(|c| c["modifie"].as_i64());
    derniere.is_none_or(|d| ms - d >= ecart - 60_000)
}

/// Contenu d'une copie (nom vérifié).
pub fn lire(donnees: &Path, nom: &str) -> Result<Value, String> {
    if !nom_valide(nom) { return Err("Copie inconnue.".into()); }
    let p = dossier(donnees).join(nom);
    let o = std::fs::read(&p).map_err(|_| "Copie introuvable.".to_string())?;
    serde_json::from_slice(&o).map_err(|_| "Copie abîmée : elle ne peut pas être reprise.".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::essais::dossier as tmp;

    #[test]
    fn noms_acceptes_seulement() {
        assert!(nom_valide("copie-2026-12-01_10-00-00.json"));
        assert!(nom_valide("avant-import-2026-12-01_10-00-00-2.json"));
        for n in ["../reglages.json", "copie-2026-12-01_10-00-00.txt", "copie-..\\x.json", "autre-2026-12-01_10-00-00.json", "copie-.json", "reglages.json"] {
            assert!(!nom_valide(n), "{n}");
        }
    }

    #[test]
    fn creation_rotation_et_lecture() {
        let d = tmp("copies");
        assert!(due(&d, "jour", 0));
        assert!(!due(&d, "jamais", 0));
        let mut noms = Vec::new();
        for i in 0..5 { noms.push(creer(&d, AUTO, &json!({ "i": i }), 1_700_000_000_000).unwrap()); }
        assert_eq!(noms.iter().collect::<std::collections::HashSet<_>>().len(), 5, "jamais deux copies sous le même nom");
        creer(&d, AVANT_IMPORT, &json!({}), 1_700_000_000_000).unwrap();
        assert!(!due(&d, "jour", crate::maintenant_ms()), "copie toute récente");
        assert_eq!(limiter(&d, 3), 2);
        let l = lister(&d);
        assert_eq!(l.iter().filter(|c| c["type"] == AUTO).count(), 3);
        assert_eq!(l.iter().filter(|c| c["type"] == AVANT_IMPORT).count(), 1);
        let nom = l.iter().find(|c| c["type"] == AUTO).unwrap()["nom"].as_str().unwrap().to_string();
        assert!(lire(&d, &nom).unwrap().get("i").is_some());
        assert!(lire(&d, "../preferences-locales.json").is_err());
    }
}
