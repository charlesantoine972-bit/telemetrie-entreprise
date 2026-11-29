//! Réglages par jeu (port de src/game-settings.js) : ETS2 et ATS ont chacun leur copie des
//! réglages « de jeu » dans `games`, le jeu actif (`activeGame`) est chargé à la racine.
use crate::js::{objet, vrai};
use serde_json::{json, Map, Value};

pub const JEUX: [&str; 2] = ["ets2", "ats"];
pub const CLES_DE_JEU: [&str; 8] = ["vehicleType", "limitTruck", "limitCar", "racePct", "hud", "modules", "units", "atelier"];
/// Réglages d'un jeu modifiables depuis les Paramètres généraux sans changer de jeu.
const CLES_A_DISTANCE: [&str; 1] = ["atelier"];

fn unites_par_defaut(jeu: &str) -> &'static str {
    if jeu == "ats" { "imperial" } else { "metric" }
}

/// `pick(settings)` : les réglages de jeu présents à la racine.
fn prendre(r: &Map<String, Value>) -> Map<String, Value> {
    CLES_DE_JEU.iter().filter_map(|k| r.get(*k).map(|v| (k.to_string(), v.clone()))).collect()
}

fn racine(r: &mut Value) -> &mut Map<String, Value> {
    if !r.is_object() { *r = json!({}); }
    r.as_object_mut().expect("objet")
}

fn actif(r: &Map<String, Value>) -> Option<String> {
    r.get("activeGame").and_then(Value::as_str).filter(|g| JEUX.contains(g)).map(String::from)
}

/// Charge à la racine les réglages du jeu donné (`Object.assign(settings, games[jeu])`).
fn charger(r: &mut Map<String, Value>, jeu: &str) {
    if let Some(Value::Object(j)) = r.get("games").and_then(|g| g.get(jeu)).cloned() {
        r.extend(j);
    }
}

/// `initGameSettings` : au premier lancement, les réglages actuels sont repris pour les deux jeux.
pub fn initialiser(r: &mut Value) {
    let r = racine(r);
    let mut jeux = match r.get("games") { Some(Value::Object(m)) => m.clone(), _ => Map::new() };
    for g in JEUX {
        let mut j = match jeux.get(g) {
            Some(Value::Object(j)) => j.clone(),
            _ => { let mut j = prendre(r); j.insert("units".into(), json!(unites_par_defaut(g))); j }
        };
        if !matches!(j.get("units").and_then(Value::as_str), Some("metric" | "imperial")) {
            j.insert("units".into(), json!(unites_par_defaut(g)));
        }
        if !j.get("atelier").is_some_and(Value::is_boolean) {
            j.insert("atelier".into(), json!(vrai(r.get("atelier"))));
        }
        jeux.insert(g.into(), Value::Object(j));
    }
    r.insert("games".into(), Value::Object(jeux));
    let a = actif(r).unwrap_or_else(|| "ets2".into());
    r.insert("activeGame".into(), json!(a));
    charger(r, &a);
}

/// `rememberActive` : après un changement de réglage, la copie du jeu actif suit.
pub fn retenir_actif(r: &mut Value) {
    let r = racine(r);
    let Some(a) = actif(r) else { return };
    if !vrai(r.get("games")) { return; }
    let copie = prendre(r);
    if let Some(Value::Object(jeux)) = r.get_mut("games") {
        let j = crate::js::etaler(objet(jeux.get(&a)), copie);
        jeux.insert(a, Value::Object(j));
    }
}

/// `switchGame` : passe sur l'autre jeu. Renvoie vrai si quelque chose a changé.
pub fn changer_de_jeu(r: &mut Value, jeu: &str) -> bool {
    if !JEUX.contains(&jeu) || !vrai(r.get("games")) { return false; }
    if r.get("activeGame").and_then(Value::as_str) == Some(jeu) { return false; }
    retenir_actif(r);
    let m = racine(r);
    m.insert("activeGame".into(), json!(jeu));
    charger(m, jeu);
    true
}

/// `copyGameSettings` : tous les réglages de jeu sauf les unités, propres à chaque jeu.
pub fn copier(r: &mut Value, de: &str, vers: &str) -> bool {
    if !JEUX.contains(&de) || !JEUX.contains(&vers) || de == vers || !vrai(r.get("games")) { return false; }
    retenir_actif(r);
    let m = racine(r);
    let Some(Value::Object(jeux)) = m.get_mut("games") else { return false };
    let mut src = objet(jeux.get(de));
    src.remove("units");
    let j = crate::js::etaler(objet(jeux.get(vers)), src);
    jeux.insert(vers.into(), Value::Object(j));
    if actif(m).as_deref() == Some(vers) { charger(m, vers); }
    true
}

/// `setGameKey` : change un réglage d'un jeu précis (aujourd'hui seulement `atelier`).
pub fn changer_cle(r: &mut Value, jeu: &str, cle: &str, valeur: &Value) -> bool {
    if !JEUX.contains(&jeu) || !CLES_A_DISTANCE.contains(&cle) || !vrai(r.get("games")) { return false; }
    let v = if cle == "atelier" { json!(vrai(Some(valeur))) } else { valeur.clone() };
    let m = racine(r);
    if let Some(Value::Object(jeux)) = m.get_mut("games") {
        let mut j = objet(jeux.get(jeu));
        j.insert(cle.into(), v.clone());
        jeux.insert(jeu.into(), Value::Object(j));
    }
    if actif(m).as_deref() == Some(jeu) { m.insert(cle.into(), v); }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    // Port de « bêta : réglages par jeu (ETS2 / ATS), copie et unités »
    #[test]
    fn reglages_par_jeu_copie_et_unites() {
        let mut st = json!({ "pseudo": "James", "vehicleType": "camion", "limitTruck": 100, "limitCar": 110, "racePct": 5,
            "hud": { "truck": { "scale": 100 } }, "modules": { "hud": true } });
        initialiser(&mut st);
        assert_eq!(st["activeGame"], "ets2");
        assert_eq!(st["units"], "metric");
        assert_eq!(st["games"]["ats"]["units"], "imperial");
        assert_eq!(st["games"]["ats"]["limitTruck"], 100, "les réglages actuels sont repris pour ATS");
        st["limitTruck"] = json!(90);
        retenir_actif(&mut st);
        assert_eq!(st["games"]["ets2"]["limitTruck"], 90);
        assert!(changer_de_jeu(&mut st, "ats"));
        assert_eq!(st["limitTruck"], 100);
        assert_eq!(st["units"], "imperial");
        assert_eq!(st["pseudo"], "James");
        assert!(!changer_de_jeu(&mut st, "ats"));
        copier(&mut st, "ets2", "ats");
        assert_eq!(st["limitTruck"], 90, "copié depuis ETS2");
        assert_eq!(st["units"], "imperial", "les unités restent propres à chaque jeu");
        st["hud"]["truck"]["scale"] = json!(120);
        retenir_actif(&mut st);
        assert_eq!(st["games"]["ets2"]["hud"]["truck"]["scale"], 100, "les deux jeux ne partagent pas le même HUD");
    }

    // Port de « bêta 4 : outils par jeu »
    #[test]
    fn outils_par_jeu() {
        let mut st = json!({ "atelier": true, "vehicleType": "camion" });
        initialiser(&mut st);
        assert_eq!(st["games"]["ats"]["atelier"], true, "reprend le réglage actuel");
        assert!(changer_cle(&mut st, "ats", "atelier", &json!(false)));
        assert_eq!(st["games"]["ats"]["atelier"], false);
        assert_eq!(st["atelier"], true, "ETS2 (jeu actif) inchangé");
        assert!(changer_cle(&mut st, "ets2", "atelier", &json!(0)));
        assert_eq!(st["atelier"], false);
        assert!(!changer_cle(&mut st, "ats", "units", &json!("metric")), "seuls certains réglages se changent à distance");
        changer_de_jeu(&mut st, "ats");
        changer_cle(&mut st, "ats", "atelier", &json!(true));
        changer_de_jeu(&mut st, "ets2");
        assert_eq!(st["atelier"], false);
        assert_eq!(st["games"]["ats"]["atelier"], true);
    }

    #[test]
    fn jeux_invalides_refuses() {
        let mut st = json!({});
        assert!(!changer_de_jeu(&mut st, "ats"), "pas encore de games");
        initialiser(&mut st);
        assert!(!changer_de_jeu(&mut st, "fs22"));
        assert!(!copier(&mut st, "ets2", "ets2"));
        assert!(!copier(&mut st, "ets2", "x"));
        let mut st = json!({ "activeGame": "fs22", "games": { "ats": { "units": "km" } } });
        initialiser(&mut st);
        assert_eq!(st["activeGame"], "ets2");
        assert_eq!(st["games"]["ats"]["units"], "imperial");
        assert_eq!(st["games"]["ats"]["atelier"], false);
    }
}
