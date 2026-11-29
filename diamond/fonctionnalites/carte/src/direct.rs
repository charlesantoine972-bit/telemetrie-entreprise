//! Messages de l'envoi en direct vers TCH Map (port de `tchMap.visible` et de `pickTheme`, main.js).
//! Fonctions pures : l'appelant fait la boucle (état toutes les 250 ms, tracé toutes les 5 s, seulement
//! quand la page Carte est affichée) et envoie le résultat avec `ServeurCarte::envoyer`.
use serde_json::{json, Map, Value};
use std::path::Path;

/// Nombre de points du tracé envoyés au plus (les plus récents).
pub const TRACE_MAX: usize = 20_000;
const COULEURS: [&str; 7] = ["bg", "land", "border", "text", "muted", "accent", "trail"];

/// Vérité au sens de JavaScript (`!!v`).
fn vrai(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0 && !f.is_nan()),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

/// Objet ou rien (comme `sn.live` qui peut manquer).
fn objet(v: &Value) -> Option<&Map<String, Value>> { v.as_object().filter(|_| vrai(v)) }

/// Jeu affiché : `'ats'` si le jeu en cours est ATS, `'ets2'` pour tout autre jeu en cours, sinon le jeu
/// choisi dans la page (`jeu_affiche`, autre valeur → `'ets2'`).
pub fn jeu_en_cours(snapshot: &Value, jeu_affiche: &str) -> &'static str {
    match objet(&snapshot["live"]).map(|l| l.get("game").unwrap_or(&Value::Null)) {
        Some(Value::String(g)) if g == "ats" => "ats",
        Some(g) if vrai(g) => "ets2",
        _ => crate::jeu(jeu_affiche),
    }
}

/// Message `{type: 'state', game, connected, paused, x, z, heading, speed, destId}` tiré du snapshot de la
/// télémétrie. Comme le JS : sans `live`, `x`/`z` valent `null`, `heading`/`speed` 0 ; un champ absent de
/// `live` est omis.
pub fn message_etat(snapshot: &Value, jeu_affiche: &str) -> Value {
    let game = jeu_en_cours(snapshot, jeu_affiche);
    let l = objet(&snapshot["live"]);
    let mut m = Map::new();
    m.insert("type".into(), json!("state"));
    m.insert("game".into(), json!(game));
    m.insert("connected".into(), json!(vrai(&snapshot["connected"])));
    m.insert("paused".into(), json!(l.is_some_and(|l| l.get("paused").is_some_and(vrai))));
    for (k, defaut) in [("x", Value::Null), ("z", Value::Null), ("heading", json!(0)), ("speed", json!(0))] {
        match l {
            None => { m.insert(k.into(), defaut); }
            Some(l) => if let Some(v) = l.get(k) { m.insert(k.into(), v.clone()); },
        }
    }
    let job = [&snapshot["job"], &snapshot["busJob"]].into_iter().find(|j| vrai(j));
    let dest = job.map(|j| &j["toId"]).filter(|v| vrai(v)).cloned().unwrap_or(Value::Null);
    m.insert("destId".into(), dest);
    Value::Object(m)
}

/// Message `{type: 'trail', game, points}` : trajets des missions puis tracé de la session pour ce jeu,
/// `null` entre deux morceaux (la carte ne les relie pas), 20 000 points au plus (les derniers).
pub fn message_trace(map_history: &Value, jeu: &str) -> Value {
    let game = crate::jeu(jeu);
    let du_jeu = |v: &Value| match v { Value::String(s) if !s.is_empty() => s == game, v if vrai(v) => false, _ => game == "ets2" };
    let mut points: Vec<Value> = Vec::new();
    for jb in map_history["jobs"].as_array().into_iter().flatten() {
        if let (true, Some(p)) = (du_jeu(&jb["game"]), jb["path"].as_array()) {
            points.push(Value::Null);
            points.extend(p.iter().cloned());
        }
    }
    if let (true, Some(t)) = (du_jeu(&map_history["game"]), map_history["trail"].as_array()) {
        points.push(Value::Null);
        points.extend(t.iter().cloned());
    }
    let debut = points.len().saturating_sub(TRACE_MAX);
    json!({ "type": "trail", "game": game, "points": points.split_off(debut) })
}

/// Couleurs du thème (`pickTheme`) : seulement `bg, land, border, text, muted, accent, trail`, en `#hex`
/// de 3 à 8 chiffres. Tout le reste est ignoré.
pub fn nettoyer_theme(t: &Value) -> Value {
    let ok = |s: &str| s.len() >= 4 && s.len() <= 9 && s.starts_with('#') && s[1..].bytes().all(|b| b.is_ascii_hexdigit());
    let mut m = Map::new();
    for k in COULEURS {
        if let Some(s) = t.get(k).and_then(Value::as_str).filter(|s| ok(s)) { m.insert(k.into(), json!(s)); }
    }
    Value::Object(m)
}

/// Message `{type: 'theme', …couleurs}` prêt à envoyer.
pub fn message_theme(t: &Value) -> Value {
    let mut m = Map::new();
    m.insert("type".into(), json!("theme"));
    if let Value::Object(c) = nettoyer_theme(t) { m.extend(c); }
    Value::Object(m)
}

/// Villes du jeu lues dans `app/data/villes.js` (licence MIT) : l'objet entre la première `{` et la dernière
/// `}`. Fichier absent ou illisible → `{ets2: [], ats: []}` (comme `tchMapCities`).
pub fn lire_villes(fichier: &Path) -> Value {
    let vide = || json!({ "ets2": [], "ats": [] });
    let Ok(s) = std::fs::read_to_string(fichier) else { return vide() };
    let (Some(a), Some(b)) = (s.find('{'), s.rfind('}')) else { return vide() };
    if b < a { return vide(); }
    serde_json::from_str::<Value>(&s[a..=b]).ok().filter(Value::is_object).unwrap_or_else(vide)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn etat_du_camion() {
        let sn = json!({ "connected": true, "live": { "game": "ats", "paused": 0, "x": 10.5, "z": -3, "heading": 0.25, "speed": 22 },
            "job": null, "busJob": { "toId": "dallas" } });
        assert_eq!(message_etat(&sn, "ets2"), json!({ "type": "state", "game": "ats", "connected": true, "paused": false,
            "x": 10.5, "z": -3, "heading": 0.25, "speed": 22, "destId": "dallas" }));
        // Pas de live : jeu choisi dans la page, valeurs par défaut
        let vide = message_etat(&json!({ "connected": false, "live": null }), "ats");
        assert_eq!(vide, json!({ "type": "state", "game": "ats", "connected": false, "paused": false, "x": null, "z": null, "heading": 0, "speed": 0, "destId": null }));
        assert_eq!(message_etat(&json!({}), "../x")["game"], "ets2");
        // Autre jeu en cours → ets2 ; champ absent de live → omis ; mission sans toId → null
        let m = message_etat(&json!({ "live": { "game": "eut2", "x": 1 }, "job": { "toId": "" } }), "ats");
        assert_eq!(m["game"], "ets2");
        assert!(m.get("z").is_none());
        assert_eq!(m["destId"], Value::Null);
    }

    #[test]
    fn trace_avec_coupures() {
        let h = json!({ "game": "ets2", "trail": [[5, 5], [6, 6]], "jobs": [
            { "game": "ats", "path": [[1, 1]] }, { "path": [[2, 2], [3, 3]] }, { "game": "ets2", "path": "abîmé" } ] });
        assert_eq!(message_trace(&h, "ets2"), json!({ "type": "trail", "game": "ets2", "points": [null, [2, 2], [3, 3], null, [5, 5], [6, 6]] }));
        assert_eq!(message_trace(&h, "ats")["points"], json!([null, [1, 1]]));
        let long: Vec<Value> = (0..25_000).map(|i| json!([i, i])).collect();
        let t = message_trace(&json!({ "trail": long }), "ets2");
        let p = t["points"].as_array().unwrap();
        assert_eq!(p.len(), TRACE_MAX);
        assert_eq!(p[0], json!([5000, 5000]));
        assert_eq!(p[TRACE_MAX - 1], json!([24_999, 24_999]));
        assert_eq!(message_trace(&json!(null), "ats")["points"], json!([]));
    }

    #[test]
    fn theme_nettoye() {
        let t = json!({ "bg": "#101418", "land": "#ABC", "border": "rouge", "text": "#1234567890", "accent": 12,
            "trail": "#ff00aa80", "muted": "#ggg", "autre": "#fff" });
        assert_eq!(nettoyer_theme(&t), json!({ "bg": "#101418", "land": "#ABC", "trail": "#ff00aa80" }));
        assert_eq!(message_theme(&json!({ "bg": "#000" })), json!({ "type": "theme", "bg": "#000" }));
        assert_eq!(nettoyer_theme(&json!(null)), json!({}));
    }

    #[test]
    fn villes() {
        let d = crate::essais::dossier("villes");
        let f = d.join("villes.js");
        std::fs::write(&f, "// MIT\nwindow.VILLES = {\"ets2\": [[\"paris\", \"Paris\", 1, 2]], \"ats\": []};\n").unwrap();
        assert_eq!(lire_villes(&f)["ets2"][0][1], "Paris");
        std::fs::write(&f, "rien").unwrap();
        assert_eq!(lire_villes(&f), json!({ "ets2": [], "ats": [] }));
        assert_eq!(lire_villes(&d.join("absent.js")), json!({ "ets2": [], "ats": [] }));
        // Le vrai fichier de l'appli
        let vrai = crate::essais::depot().join("app/data/villes.js");
        if vrai.exists() { assert!(lire_villes(&vrai)["ets2"].as_array().unwrap().len() > 10); }
    }
}
