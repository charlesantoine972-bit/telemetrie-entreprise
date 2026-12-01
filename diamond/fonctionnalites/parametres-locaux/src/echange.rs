//! Fichier d'échange de tes données (export, import, copies automatiques) : un seul format JSON.
//! `{ format, version, appli, date, reglages?, historique?, interface? }`
//! - `reglages` : le contenu de reglages.json (la clé API Steam n'y est jamais : elle est dans integrations.json) ;
//! - `historique` : le contenu de donnees.json (trajets, jours, totaux) ;
//! - `interface` : les préférences de l'interface (mémoire locale de la fenêtre, clés « tch.* »).
use serde_json::{json, Map, Value};

pub const FORMAT: &str = "truck-coach-hub-donnees";
pub const VERSION: i64 = 1;
/// Fichier importé : 256 Mo au plus (un historique de plusieurs années tient largement).
pub const TAILLE_MAX: u64 = 256 * 1024 * 1024;

pub fn construire(appli: &str, date: &str, reglages: Option<&Value>, historique: Option<&Value>, interface: Option<&Value>) -> Value {
    let mut v = json!({ "format": FORMAT, "version": VERSION, "appli": appli, "date": date });
    if let Some(r) = reglages { v["reglages"] = r.clone(); }
    if let Some(h) = historique { v["historique"] = h.clone(); }
    if let Some(i) = interface.and_then(|i| interface_propre(i).ok()) { v["interface"] = i; }
    v
}

/// Préférences de l'interface : des textes, sous des clés « tch.* », 2 000 au plus, 2 Mo au plus.
pub fn interface_propre(v: &Value) -> Result<Value, String> {
    let o = v.as_object().ok_or("Préférences de l’interface illisibles.")?;
    if o.len() > 2000 { return Err("Trop de préférences d’interface.".into()); }
    let mut propre = Map::new();
    let mut total = 0usize;
    for (k, x) in o {
        let Some(t) = x.as_str() else { continue };
        if !k.starts_with("tch.") || k.len() > 80 || k.chars().any(char::is_control) { continue; }
        total += k.len() + t.len();
        if total > 2 * 1024 * 1024 { return Err("Préférences d’interface trop grosses.".into()); }
        propre.insert(k.clone(), json!(t));
    }
    Ok(Value::Object(propre))
}

/// Ce que contient un fichier importé (montré au joueur avant de confirmer).
pub fn resume(v: &Value) -> Result<Value, String> {
    if v["format"] != FORMAT { return Err("Ce fichier n’est pas un export de Truck & Coach Hub.".into()); }
    if v["version"].as_i64().is_none_or(|n| n > VERSION) { return Err("Ce fichier vient d’une version plus récente de l’appli : mets l’appli à jour d’abord.".into()); }
    let reglages = v.get("reglages").filter(|r| r.is_object()).is_some();
    let historique = match v.get("historique") {
        None => None,
        Some(h) => Some(historique_valide(h)?),
    };
    let interface = v.get("interface").is_some_and(|i| interface_propre(i).is_ok_and(|p| p.as_object().is_some_and(|o| !o.is_empty())));
    if !reglages && historique.is_none() && !interface { return Err("Ce fichier ne contient rien à reprendre.".into()); }
    Ok(json!({ "reglages": reglages, "historique": historique.is_some(), "trajets": historique.unwrap_or(0),
        "interface": interface, "date": v["date"].as_str().unwrap_or(""), "appli": v["appli"].as_str().unwrap_or("") }))
}

/// Historique acceptable (même forme que donnees.json) : renvoie le nombre de trajets.
pub fn historique_valide(h: &Value) -> Result<usize, String> {
    let o = h.as_object().ok_or("Historique illisible dans ce fichier.")?;
    let jobs = match o.get("jobs") { None => 0, Some(Value::Array(a)) => a.len(), _ => return Err("Historique illisible dans ce fichier.".into()) };
    for k in ["days", "totals"] { if o.get(k).is_some_and(|x| !x.is_object()) { return Err("Historique illisible dans ce fichier.".into()); } }
    Ok(jobs)
}

/// Réglages importés, découpés en modifications vérifiables une à une par `tch_parametres` :
/// `(jeu ou None pour les réglages généraux, modification)`. Les clés inconnues sont ignorées.
/// Les dossiers des jeux et les cars connus ne sont pas repris (ils sont retrouvés sur ce PC).
pub fn decouper_reglages(r: &Value) -> (Vec<(Option<String>, Map<String, Value>)>, Option<String>) {
    use tch_parametres::jeux::{CLES_DE_JEU, JEUX};
    use tch_parametres::CLES_REGLAGES;
    let mut sortie = Vec::new();
    for g in JEUX {
        if let Some(Value::Object(j)) = r.get("games").and_then(|x| x.get(g)) {
            let m: Map<String, Value> = j.iter().filter(|(k, _)| CLES_DE_JEU.contains(&k.as_str()) && CLES_REGLAGES.contains(&k.as_str()))
                .map(|(k, v)| (k.clone(), v.clone())).collect();
            if !m.is_empty() { sortie.push((Some(g.to_string()), m)); }
        }
    }
    let generaux: Map<String, Value> = r.as_object().map(|o| o.iter()
        .filter(|(k, _)| CLES_REGLAGES.contains(&k.as_str()) && !CLES_DE_JEU.contains(&k.as_str()))
        .map(|(k, v)| (k.clone(), v.clone())).collect()).unwrap_or_default();
    if !generaux.is_empty() { sortie.push((None, generaux)); }
    let actif = r.get("activeGame").and_then(Value::as_str).filter(|g| JEUX.contains(g)).map(String::from);
    (sortie, actif)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aller_retour_et_resume() {
        let r = json!({ "pseudo": "James", "activeGame": "ets2" });
        let h = json!({ "jobs": [{}, {}], "days": {}, "totals": {} });
        let i = json!({ "tch.look": "{}", "autre": "x", "tch.n": 3 });
        let v = construire("Diamond 0.6", "2026-12-01", Some(&r), Some(&h), Some(&i));
        assert_eq!(v["interface"], json!({ "tch.look": "{}" }), "seulement les textes tch.*");
        let s = resume(&v).unwrap();
        assert_eq!(s["trajets"], 2);
        assert_eq!(s["reglages"], true);
        assert_eq!(s["interface"], true);
    }

    #[test]
    fn fichiers_refuses() {
        assert!(resume(&json!({ "format": "autre" })).is_err());
        assert!(resume(&json!({ "format": FORMAT, "version": 99, "reglages": {} })).is_err());
        assert!(resume(&json!({ "format": FORMAT, "version": 1 })).is_err(), "vide");
        assert!(resume(&json!({ "format": FORMAT, "version": 1, "historique": { "jobs": 3 } })).is_err());
        assert!(resume(&json!({ "format": FORMAT, "version": 1, "historique": [] })).is_err());
    }

    #[test]
    fn reglages_decoupes_par_jeu() {
        let r = json!({ "pseudo": "J", "steamId": "", "gameDirs": ["C:/x"], "inconnue": 1, "activeGame": "ats",
            "games": { "ets2": { "limitTruck": 90, "units": "metric", "bizarre": 1 }, "ats": { "units": "imperial" }, "autre": {} } });
        let (l, actif) = decouper_reglages(&r);
        assert_eq!(actif.as_deref(), Some("ats"));
        assert_eq!(l.len(), 3);
        assert_eq!(l[0].0.as_deref(), Some("ets2"));
        assert!(l[0].1.contains_key("limitTruck") && !l[0].1.contains_key("bizarre"));
        let g = &l[2].1;
        assert!(g.contains_key("pseudo") && g.contains_key("steamId"));
        assert!(!g.contains_key("gameDirs") && !g.contains_key("inconnue") && !g.contains_key("units"));
    }
}
