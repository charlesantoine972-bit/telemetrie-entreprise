//! Historique `donnees.json` (totaux, jours, missions), même forme de fichier que la version classique.
//! G12 : écriture atomique (`.tmp`, puis renommage). G5 : un fichier illisible n'est JAMAIS écrasé ; il est
//! renommé en `donnees.corrompu-<date>.json`, puis on reprend la copie de secours `donnees.bak.json`
//! (refaite au plus une fois par jour à partir d'un fichier lisible), comme `lireReglages` (src/settings.js).
use chrono::TimeZone;
use serde_json::{json, Map, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

pub const FICHIER: &str = "donnees.json";
pub const SECOURS: &str = "donnees.bak.json";
const UN_JOUR: Duration = Duration::from_secs(24 * 60 * 60);

/// Historique vide (`load()` de telemetry.js).
pub fn vide() -> Map<String, Value> {
    let v = json!({ "totals": { "loaded": 0, "empty": 0, "real": 0, "race": 0, "deliveries": 0, "cancelled": 0, "revenue": 0,
        "fuelUsed": 0, "fuelAdded": 0, "fines": 0, "finesAmount": 0, "expenses": 0, "money": {} }, "days": {}, "jobs": [] });
    match v { Value::Object(o) => o, _ => unreachable!() }
}

/// `{ ...vide, ...lu, totals: { ...vide.totals, ...(lu.totals || {}) } }` : les clés inconnues sont gardées.
pub fn fusionner(lu: Map<String, Value>) -> Map<String, Value> {
    let mut d = vide();
    let mut totaux = match d.get("totals") { Some(Value::Object(t)) => t.clone(), _ => Map::new() };
    if let Some(Value::Object(t)) = lu.get("totals") { for (k, v) in t { totaux.insert(k.clone(), v.clone()); } }
    for (k, v) in lu { d.insert(k, v); }
    d.insert("totals".into(), Value::Object(totaux));
    d
}

/// Contenu utilisable : un objet dont `jobs` est une liste, `days` un objet, `totals` un objet (ou rien).
/// La version classique planterait plus tard sur un fichier d'une autre forme : on le traite comme abîmé.
pub(crate) fn lire_json(octets: &[u8]) -> Result<Map<String, Value>, String> {
    let texte = String::from_utf8_lossy(octets);
    let v: Value = serde_json::from_str(&texte).map_err(|e| e.to_string())?;
    let Value::Object(o) = v else { return Err("le contenu n'est pas un objet".into()) };
    let forme = |cle: &str, ok: fn(&Value) -> bool| o.get(cle).is_none_or(ok);
    if !forme("jobs", Value::is_array) || !forme("days", Value::is_object) || !forme("totals", |t| t.is_object() || t.is_null()) {
        return Err("forme inattendue (jobs, days ou totals)".into());
    }
    Ok(o)
}

/// Résultat du chargement, à signaler à l'utilisateur quand `etat` n'est pas « ok » ni « absent ».
pub struct Chargement {
    pub donnees: Map<String, Value>,
    /// `{etat: "ok" | "absent" | "restaure" | "defaut" | "bloque", fichierAbime?, erreur?}`
    pub etat: Value,
    /// Faux quand le fichier n'a pas pu être lu ni mis de côté : on n'écrit alors plus rien.
    pub ecriture_permise: bool,
}

fn etat(nom: &str, abime: Option<&Path>, erreur: Option<String>) -> Value {
    let mut o = Map::new();
    o.insert("etat".into(), json!(nom));
    if let Some(a) = abime { o.insert("fichierAbime".into(), json!(a.to_string_lossy())); }
    if let Some(e) = erreur { o.insert("erreur".into(), json!(e)); }
    Value::Object(o)
}

pub fn charger(dossier: &Path, maintenant_ms: u64) -> Chargement {
    let fichier = dossier.join(FICHIER);
    let secours = dossier.join(SECOURS);
    let octets = match std::fs::read(&fichier) {
        Ok(o) => o,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Chargement { donnees: vide(), etat: etat("absent", None, None), ecriture_permise: true },
        // Illisible sans être absent (droits, dossier à la place du fichier…) : on n'y touche pas du tout.
        Err(e) => return Chargement { donnees: vide(), etat: etat("bloque", None, Some(e.to_string())), ecriture_permise: false },
    };
    match lire_json(&octets) {
        Ok(lu) => {
            // Fichier lisible : copie de secours du jour (au plus une fois par 24 h).
            let ancienne = std::fs::metadata(&secours).and_then(|m| m.modified()).map_or(true, |t| SystemTime::now().duration_since(t).unwrap_or_default() > UN_JOUR);
            if ancienne { let _ = ecrire_atomique(&secours, &octets); }
            Chargement { donnees: fusionner(lu), etat: etat("ok", None, None), ecriture_permise: true }
        }
        Err(erreur) => {
            let garde = dossier.join(format!("donnees.corrompu-{}.json", horodatage(maintenant_ms)));
            let mis_de_cote = std::fs::rename(&fichier, &garde).is_ok();
            let reprise = std::fs::read(&secours).ok().and_then(|o| lire_json(&o).ok());
            let nom = match (mis_de_cote, reprise.is_some()) { (false, _) => "bloque", (true, true) => "restaure", (true, false) => "defaut" };
            Chargement {
                donnees: reprise.map_or_else(vide, fusionner),
                etat: etat(nom, mis_de_cote.then_some(garde.as_path()), Some(erreur)),
                ecriture_permise: mis_de_cote,
            }
        }
    }
}

/// Écriture atomique : fichier `.tmp` complet (forcé sur le disque), puis renommage.
pub fn ecrire_atomique(fichier: &Path, octets: &[u8]) -> std::io::Result<()> {
    if let Some(d) = fichier.parent() { std::fs::create_dir_all(d)?; }
    let mut tmp = fichier.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    let mut f = std::fs::File::create(&tmp)?;
    f.write_all(octets)?;
    f.sync_all()?;
    drop(f);
    std::fs::rename(&tmp, fichier)
}

/// `JSON.stringify(this.data)` dans donnees.json.
pub fn sauver(dossier: &Path, donnees: &Map<String, Value>) -> std::io::Result<()> {
    let octets = serde_json::to_vec(donnees).map_err(std::io::Error::other)?;
    ecrire_atomique(&dossier.join(FICHIER), &octets)
}

/// `new Date(ms).toISOString()` sans « : » ni « . » (nom du fichier mis de côté, comme settings.js).
pub fn horodatage(ms: u64) -> String {
    chrono::Utc.timestamp_millis_opt(ms as i64).single().map_or_else(|| ms.to_string(), |d| d.format("%Y-%m-%dT%H-%M-%S-%3fZ").to_string())
}

/// `today()` : date locale « AAAA-MM-JJ ».
pub fn date_locale(ms: u64) -> String {
    match chrono::Local.timestamp_millis_opt(ms as i64).single() {
        Some(d) => d.format("%Y-%m-%d").to_string(),
        None => chrono::Utc.timestamp_millis_opt(ms as i64).single().map_or_else(String::new, |d| d.format("%Y-%m-%d").to_string()),
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Dossier temporaire propre à un test.
    pub fn dossier(nom: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("tch-telemetrie-{}-{nom}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    const MS: u64 = 1_764_412_530_123; // 29 novembre 2025, 10:35:30.123 UTC

    #[test]
    fn absent_puis_ecriture_atomique_g12() {
        let d = dossier("g12");
        let c = charger(&d, MS);
        assert_eq!(c.etat["etat"], "absent");
        assert_eq!(c.donnees["totals"]["fuelUsed"], 0);
        sauver(&d, &c.donnees).unwrap();
        assert!(!d.join("donnees.json.tmp").exists(), "pas de fichier temporaire laissé");
        let relu: Value = serde_json::from_slice(&std::fs::read(d.join(FICHIER)).unwrap()).unwrap();
        assert_eq!(relu, Value::Object(c.donnees.clone()));
        // Écriture impossible (un dossier occupe la place du .tmp) : l'ancien fichier reste intact.
        std::fs::create_dir(d.join("donnees.json.tmp")).unwrap();
        let mut autre = c.donnees.clone();
        autre.insert("jobs".into(), json!([{ "from": "Paris" }]));
        assert!(sauver(&d, &autre).is_err());
        assert_eq!(serde_json::from_slice::<Value>(&std::fs::read(d.join(FICHIER)).unwrap()).unwrap(), relu);
    }

    #[test]
    fn fichier_de_la_version_classique_repris_tel_quel() {
        let d = dossier("classique");
        std::fs::write(d.join(FICHIER), r#"{"totals":{"loaded":12.5,"money":{"ets2":{"revenue":100,"expenses":5}},"inconnu":1},"days":{"2026-11-28":{"loaded":3,"empty":1}},"jobs":[{"from":"Paris","path":[[1,2,1]]}],"autre":true}"#).unwrap();
        let c = charger(&d, MS);
        assert_eq!(c.etat["etat"], "ok");
        assert_eq!(c.donnees["totals"]["loaded"], 12.5);
        assert_eq!(c.donnees["totals"]["deliveries"], 0, "totaux manquants complétés");
        assert_eq!(c.donnees["totals"]["inconnu"], 1);
        assert_eq!(c.donnees["autre"], true, "clé inconnue gardée");
        assert_eq!(c.donnees["jobs"][0]["path"], json!([[1, 2, 1]]));
        assert!(d.join(SECOURS).exists(), "copie de secours faite");
    }

    #[test]
    fn fichier_illisible_jamais_ecrase_g5() {
        let d = dossier("g5");
        std::fs::write(d.join(FICHIER), b"{\"totals\":{\"loaded\":12").unwrap();
        let c = charger(&d, MS);
        assert_eq!(c.etat["etat"], "defaut");
        assert!(c.ecriture_permise);
        let garde = d.join("donnees.corrompu-2025-11-29T10-35-30-123Z.json");
        assert_eq!(c.etat["fichierAbime"], json!(garde.to_string_lossy()));
        assert_eq!(std::fs::read(&garde).unwrap(), b"{\"totals\":{\"loaded\":12", "contenu abîmé gardé à l'identique");
        assert!(!d.join(FICHIER).exists());
        assert_eq!(c.donnees["totals"]["loaded"], 0);
    }

    #[test]
    fn copie_de_secours_reprise_g5() {
        let d = dossier("g5-secours");
        std::fs::write(d.join(FICHIER), r#"{"jobs":[],"days":{},"totals":{"loaded":40}}"#).unwrap();
        assert_eq!(charger(&d, MS).etat["etat"], "ok");
        std::fs::write(d.join(FICHIER), r#"{"jobs": 5}"#).unwrap(); // forme impossible
        let c = charger(&d, MS + 1);
        assert_eq!(c.etat["etat"], "restaure");
        assert_eq!(c.donnees["totals"]["loaded"], 40);
        assert!(d.join("donnees.corrompu-2025-11-29T10-35-30-124Z.json").exists());
        // La copie de secours n'est pas refaite à partir d'un fichier abîmé, ni plus d'une fois par jour.
        std::fs::write(d.join(FICHIER), r#"{"totals":{"loaded":1}}"#).unwrap();
        charger(&d, MS + 2);
        let secours: Value = serde_json::from_slice(&std::fs::read(d.join(SECOURS)).unwrap()).unwrap();
        assert_eq!(secours["totals"]["loaded"], 40);
    }

    #[test]
    fn fichier_inaccessible_bloque_toute_ecriture_g5() {
        let d = dossier("g5-bloque");
        std::fs::create_dir(d.join(FICHIER)).unwrap();
        let c = charger(&d, MS);
        assert_eq!(c.etat["etat"], "bloque");
        assert!(!c.ecriture_permise);
    }

    #[test]
    fn dates() {
        assert_eq!(horodatage(MS), "2025-11-29T10-35-30-123Z");
        assert_eq!(date_locale(MS).len(), 10);
    }
}
