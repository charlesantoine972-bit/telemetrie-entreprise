//! Paramètres : lecture de `reglages.json` dans le dossier de données de Diamond.
//! Même forme que `getSettings()` de la version classique (voir CONTRAT-NOYAU.md).
//! Étape 1 : lecture seule. Un fichier illisible n'est jamais écrasé (leçon G5 du tableau de bord).
use serde_json::{json, Map, Value};
use std::path::Path;

pub const FICHIER: &str = "reglages.json";
const JEUX: [&str; 2] = ["ets2", "ats"];
const CLES_DE_JEU: [&str; 8] = ["vehicleType", "limitTruck", "limitCar", "racePct", "hud", "modules", "units", "atelier"];

/// Réglages par défaut, identiques à `DEFAULTS` de main.js (version classique).
pub fn defauts() -> Value {
    let hud = json!({ "style": "navigation", "position": "haut", "logo": true, "opacity": 82, "scale": 100 });
    json!({
        "atelier": false, "showSoon": false, "autoTelemetry": true,
        "look": { "theme": "systeme", "accent": "defaut", "vision": "normale", "zoom": "100", "contrast": false, "motion": false },
        "vehicleType": "camion", "limitTruck": 100, "limitCar": 110, "racePct": 5,
        "customGamePaths": [], "mapTilesets": {}, "coachVehicles": [], "pseudo": "", "steamId": "", "discordClientId": "",
        "modules": { "hud": false }, "hud": { "truck": hud, "bus": hud }, "addons": { "tablette": false, "gps": false }
    })
}

/// État de la lecture, pour pouvoir prévenir le joueur plus tard.
#[derive(Debug, PartialEq)]
pub enum Lecture { Absent, Lu, Illisible }

fn objet(v: Option<&Value>) -> Map<String, Value> {
    v.and_then(Value::as_object).cloned().unwrap_or_default()
}

fn fusion(base: Map<String, Value>, dessus: Map<String, Value>) -> Value {
    let mut m = base;
    m.extend(dessus);
    Value::Object(m)
}

/// Fusionne les réglages lus avec les défauts (comme `mergeSavedSettings` + `initGameSettings`).
pub fn fusionner(lus: &Value) -> Value {
    let d = defauts();
    let mut r = fusion(objet(Some(&d)), objet(Some(lus)));
    r["look"] = fusion(objet(d.get("look")), objet(lus.get("look")));
    for p in ["truck", "bus"] {
        r["hud"][p] = fusion(objet(d["hud"].get(p)), objet(lus.get("hud").and_then(|h| h.get(p))));
    }
    // Réglages par jeu : une copie pour ETS2 et une pour ATS, le jeu actif est chargé à la racine.
    let mut jeux = objet(lus.get("games"));
    for g in JEUX {
        let mut j = jeux.get(g).and_then(Value::as_object).cloned().unwrap_or_else(|| {
            CLES_DE_JEU.iter().filter_map(|k| r.get(*k).map(|v| (k.to_string(), v.clone()))).collect()
        });
        if !matches!(j.get("units").and_then(Value::as_str), Some("metric" | "imperial")) {
            j.insert("units".into(), json!(if g == "ats" { "imperial" } else { "metric" }));
        }
        if !j.get("atelier").map_or(false, Value::is_boolean) {
            j.insert("atelier".into(), json!(r["atelier"].as_bool().unwrap_or(false)));
        }
        jeux.insert(g.into(), Value::Object(j));
    }
    let actif = match r.get("activeGame").and_then(Value::as_str) { Some("ats") => "ats", _ => "ets2" };
    r["activeGame"] = json!(actif);
    if let Some(Value::Object(j)) = jeux.get(actif) {
        for (k, v) in j { r[k] = v.clone(); }
    }
    r["games"] = Value::Object(jeux);
    r
}

/// Lit les réglages du dossier donné. Ne fait aucune écriture.
pub fn lire(dossier: &Path) -> (Value, Lecture) {
    match std::fs::read_to_string(dossier.join(FICHIER)) {
        Err(_) => (fusionner(&json!({})), Lecture::Absent),
        Ok(texte) => match serde_json::from_str::<Value>(&texte) {
            Ok(v) if v.is_object() => (fusionner(&v), Lecture::Lu),
            _ => (fusionner(&json!({})), Lecture::Illisible),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dossier(nom: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("tch-diamond-test-{nom}-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn fichier_absent_donne_les_defauts() {
        let (r, etat) = lire(&dossier("absent"));
        assert_eq!(etat, Lecture::Absent);
        assert_eq!(r["limitTruck"], 100);
        assert_eq!(r["activeGame"], "ets2");
        assert_eq!(r["games"]["ats"]["units"], "imperial");
        assert_eq!(r["units"], "metric");
    }

    #[test]
    fn fichier_lu_est_fusionne() {
        let d = dossier("lu");
        std::fs::write(d.join(FICHIER), r#"{"pseudo":"Charles","look":{"theme":"sombre"},"hud":{"bus":{"opacity":50}}}"#).unwrap();
        let (r, etat) = lire(&d);
        assert_eq!(etat, Lecture::Lu);
        assert_eq!(r["pseudo"], "Charles");
        assert_eq!(r["look"]["theme"], "sombre");
        assert_eq!(r["look"]["zoom"], "100");
        assert_eq!(r["hud"]["bus"]["opacity"], 50);
        assert_eq!(r["hud"]["bus"]["style"], "navigation");
    }

    #[test]
    fn fichier_abime_n_est_pas_ecrase() {
        let d = dossier("abime");
        std::fs::write(d.join(FICHIER), "{ pas du json").unwrap();
        let (r, etat) = lire(&d);
        assert_eq!(etat, Lecture::Illisible);
        assert_eq!(r["limitCar"], 110);
        assert_eq!(std::fs::read_to_string(d.join(FICHIER)).unwrap(), "{ pas du json");
    }

    #[test]
    fn jeu_actif_charge_ses_reglages() {
        let r = fusionner(&json!({ "activeGame": "ats", "games": { "ats": { "limitTruck": 65, "units": "imperial" } } }));
        assert_eq!(r["limitTruck"], 65);
        assert_eq!(r["units"], "imperial");
    }
}
