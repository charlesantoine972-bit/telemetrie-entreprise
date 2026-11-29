//! Vérification des réglages envoyés par l'interface (S9, port de `validateSettingsPatch`) et
//! nettoyage de l'apparence (`sanitizeLook` de main.js). Messages identiques au caractère près.
use crate::js::{entier, longueur, rogner, texte, vrai};
use serde_json::{json, Map, Value};

pub const CLES_REGLAGES: [&str; 14] = ["vehicleType", "limitTruck", "limitCar", "racePct", "pseudo", "look", "atelier", "hud",
    "modules", "showSoon", "autoTelemetry", "steamId", "discordClientId", "units"];
const CLES_LOOK: [&str; 6] = ["theme", "accent", "vision", "zoom", "contrast", "motion"];

fn style_valide(s: &str) -> bool {
    (1..=32).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_lowercase() || b == b'-')
}

fn cle_de_case_valide(s: &str) -> bool {
    (1..=32).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn verifier_profil_hud(nom: &str, p: &Value) -> Result<Value, String> {
    let p = p.as_object().ok_or_else(|| format!("Réglages du bandeau {nom} invalides."))?;
    let mut out = Map::new();
    if let Some(v) = p.get("style") {
        if !v.as_str().is_some_and(style_valide) { return Err("Style du bandeau invalide.".into()); }
        out.insert("style".into(), v.clone());
    }
    if let Some(v) = p.get("position") {
        if !matches!(v.as_str(), Some("haut" | "bas")) { return Err("Position du bandeau invalide (haut ou bas).".into()); }
        out.insert("position".into(), v.clone());
    }
    if let Some(v) = p.get("logo") {
        if !v.is_boolean() { return Err("Logo du bandeau : vrai ou faux attendu.".into()); }
        out.insert("logo".into(), v.clone());
    }
    for (k, label, min, max) in [("opacity", "Opacité du bandeau", 20, 100), ("scale", "Taille du bandeau", 50, 200)] {
        let Some(v) = p.get(k) else { continue };
        match entier(v) {
            Some(n) if (min..=max).contains(&n) => { out.insert(k.into(), json!(n)); }
            _ => return Err(format!("{label} doit être un nombre entier entre {min} et {max}.")),
        }
    }
    if let Some(b) = p.get("boxes") {
        let erreur = || "Informations du bandeau invalides.".to_string();
        let b = b.as_object().filter(|b| b.len() <= 50).ok_or_else(erreur)?;
        let mut cases = Map::new();
        for (k, v) in b {
            if !cle_de_case_valide(k) || !v.is_boolean() { return Err(erreur()); }
            cases.insert(k.clone(), v.clone());
        }
        out.insert("boxes".into(), Value::Object(cases));
    }
    Ok(Value::Object(out))
}

/// `validateSettingsPatch(patch)` : chaque clé contrôlée ; renvoie une copie nettoyée, ou le
/// message d'erreur en français (et alors rien ne doit être enregistré).
pub fn verifier_modification(patch: &Value) -> Result<Map<String, Value>, String> {
    let patch = patch.as_object().ok_or("Réglages invalides.")?;
    if let Some(k) = patch.keys().find(|k| !CLES_REGLAGES.contains(&k.as_str())) {
        let court: String = k.chars().take(40).collect();
        return Err(format!("Réglage inconnu : {court}."));
    }
    let mut propre = patch.clone();
    for (k, label, min, max) in [("limitTruck", "Seuil camion", 60, 150), ("limitCar", "Seuil car", 60, 150), ("racePct", "Pourcentage de course", 0, 100)] {
        let Some(v) = patch.get(k) else { continue };
        match entier(v) {
            Some(n) if (min..=max).contains(&n) => { propre.insert(k.into(), json!(n)); }
            _ => return Err(format!("{label} doit être un nombre entier entre {min} et {max}.")),
        }
    }
    if let Some(v) = patch.get("pseudo") {
        let p = rogner(v.as_str().ok_or("Le pseudo doit être un texte.")?);
        if longueur(p) > 32 { return Err("Le pseudo fait 32 caractères au plus.".into()); }
        if p.chars().any(|c| (c as u32) < 0x20 || c == '\u{7f}' || c == '<' || c == '>') {
            return Err("Le pseudo contient des caractères non autorisés.".into());
        }
        propre.insert("pseudo".into(), json!(p));
    }
    if patch.get("vehicleType").is_some_and(|v| !matches!(v.as_str(), Some("camion" | "car"))) {
        return Err("Profil de carrière invalide (camion ou car).".into());
    }
    for k in ["atelier", "showSoon", "autoTelemetry"] {
        if patch.get(k).is_some_and(|v| !v.is_boolean()) { return Err(format!("Réglage {k} : vrai ou faux attendu.")); }
    }
    if patch.get("units").is_some_and(|v| !matches!(v.as_str(), Some("metric" | "imperial"))) {
        return Err("Unités invalides (metric ou imperial).".into());
    }
    for k in ["steamId", "discordClientId"] {
        if patch.get(k).is_some_and(|v| !v.as_str().is_some_and(|s| longueur(s) <= 20)) {
            return Err(format!("Réglage {k} : texte de 20 caractères au plus attendu."));
        }
    }
    if let Some(l) = patch.get("look") {
        let l = l.as_object().ok_or("Réglages d’apparence invalides.")?;
        // clés inconnues retirées sans erreur (apparence gardée par une ancienne version de l'interface)
        let l: Map<String, Value> = l.iter().filter(|(k, _)| CLES_LOOK.contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect();
        propre.insert("look".into(), Value::Object(l));
    }
    if let Some(m) = patch.get("modules") {
        let m = m.as_object().ok_or("Modules invalides.")?;
        if m.iter().any(|(k, v)| k != "hud" || !v.is_boolean()) { return Err("Modules invalides.".into()); }
    }
    if let Some(h) = patch.get("hud") {
        let h = h.as_object().ok_or("Réglages du bandeau invalides.")?;
        let mut hud = Map::new();
        for (k, v) in h {
            let nom = match k.as_str() { "truck" => "camion", "bus" => "car", _ => return Err("Réglages du bandeau invalides.".into()) };
            hud.insert(k.clone(), verifier_profil_hud(nom, v)?);
        }
        propre.insert("hud".into(), Value::Object(hud));
    }
    Ok(propre)
}

/// `steam.validSteamId` : SteamID64 = 17 chiffres.
pub fn steam_id_valide(s: &str) -> bool {
    s.len() == 17 && s.bytes().all(|b| b.is_ascii_digit())
}

/// ID d'application Discord : 17 à 20 chiffres.
pub fn discord_id_valide(s: &str) -> bool {
    (17..=20).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit())
}

/// `sanitizeLook(l)` : chaque réglage d'apparence ramené à une valeur permise.
pub fn nettoyer_look(l: &Map<String, Value>) -> Value {
    let choisir = |k: &str, liste: &[&str], d: &str| {
        let v = texte(l.get(k));
        if liste.contains(&v.as_str()) { v } else { d.to_string() }
    };
    let a = texte(l.get("accent"));
    let couleur = a.len() == 7 && a.starts_with('#') && a[1..].bytes().all(|b| b.is_ascii_hexdigit());
    let accent = if couleur { a.to_uppercase() } else { choisir("accent", &["defaut", "windows"], "defaut") };
    json!({
        "theme": choisir("theme", &["sombre", "clair", "systeme"], "systeme"), "accent": accent,
        "vision": choisir("vision", &["normale", "rg", "by"], "normale"), "zoom": choisir("zoom", &["100", "115", "130"], "100"),
        "contrast": vrai(l.get("contrast")), "motion": vrai(l.get("motion"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(p: Value) -> Map<String, Value> { verifier_modification(&p).unwrap_or_else(|e| panic!("{p} : {e}")) }
    fn ko(p: Value) -> String { verifier_modification(&p).expect_err(&p.to_string()) }

    // Port de « les seuils kilométriques sont bornés et entiers »
    #[test]
    fn seuils_bornes_et_entiers() {
        ok(json!({ "limitTruck": 60, "limitCar": 150, "racePct": 100 }));
        assert_eq!(ko(json!({ "limitTruck": 59 })), "Seuil camion doit être un nombre entier entre 60 et 150.");
        assert!(ko(json!({ "limitCar": 151 })).contains("entre 60 et 150"));
        assert_eq!(ko(json!({ "racePct": 2.5 })), "Pourcentage de course doit être un nombre entier entre 0 et 100.");
        assert_eq!(ok(json!({ "limitTruck": 100.0 }))["limitTruck"].to_string(), "100", "100.0 enregistré comme 100");
    }

    // Port de « réglages : chaque clé envoyée par l'interface est vérifiée (S9) »
    #[test]
    fn chaque_cle_est_verifiee() {
        for p in [json!({ "pseudo": " James ", "vehicleType": "car", "limitTruck": 100, "limitCar": 110, "racePct": 5 }), json!({ "units": "imperial" }),
            json!({ "showSoon": true }), json!({ "autoTelemetry": false }), json!({ "atelier": true }), json!({ "steamId": "76561198000000000" }),
            json!({ "discordClientId": "" }), json!({ "look": { "theme": "clair", "accent": "#4FD1A5" } }), json!({ "modules": { "hud": true } }),
            json!({ "hud": { "truck": { "style": "navigation", "position": "bas", "logo": true, "opacity": 82, "scale": 120, "boxes": { "route": true, "cargo": false } } } }),
            json!({ "hud": { "bus": { "opacity": 60 } } })] { ok(p); }
        assert_eq!(ok(json!({ "pseudo": " James " }))["pseudo"], "James");
        assert_eq!(ok(json!({ "hud": { "truck": { "scale": 80, "pirate": "x" } } }))["hud"], json!({ "truck": { "scale": 80 } }));
        assert_eq!(ok(json!({ "look": { "theme": "clair", "ancien": 1 } }))["look"], json!({ "theme": "clair" }));
        for p in [json!(null), json!([]), json!("x"), json!({ "inconnu": 1 }), json!({ "pseudo": 3 }), json!({ "pseudo": "x".repeat(33) }),
            json!({ "pseudo": "<img>" }), json!({ "vehicleType": "avion" }), json!({ "showSoon": "oui" }), json!({ "autoTelemetry": 1 }),
            json!({ "atelier": null }), json!({ "units": "km" }), json!({ "steamId": 7656 }), json!({ "discordClientId": "x".repeat(21) }),
            json!({ "look": "clair" }), json!({ "modules": { "hud": "oui" } }), json!({ "modules": { "autre": true } }), json!({ "hud": [] }),
            json!({ "hud": { "car": {} } }), json!({ "hud": { "truck": { "position": "gauche" } } }), json!({ "hud": { "truck": { "opacity": 500 } } }),
            json!({ "hud": { "bus": { "scale": 1.5 } } }), json!({ "hud": { "truck": { "boxes": { "route": "oui" } } } }),
            json!({ "hud": { "truck": { "style": "<b>" } } })] { ko(p); }
        assert_eq!(ko(json!(null)), "Réglages invalides.");
    }

    #[test]
    fn messages_au_caractere_pres() {
        assert_eq!(ko(json!({ "x".repeat(50): 1 })), format!("Réglage inconnu : {}.", "x".repeat(40)));
        assert_eq!(ko(json!({ "pseudo": "a\u{7}" })), "Le pseudo contient des caractères non autorisés.");
        assert_eq!(ko(json!({ "showSoon": 1 })), "Réglage showSoon : vrai ou faux attendu.");
        assert_eq!(ko(json!({ "steamId": 1 })), "Réglage steamId : texte de 20 caractères au plus attendu.");
        assert_eq!(ko(json!({ "look": 1 })), "Réglages d’apparence invalides.");
        assert_eq!(ko(json!({ "hud": { "bus": 1 } })), "Réglages du bandeau car invalides.");
        assert_eq!(ko(json!({ "hud": { "truck": { "logo": 1 } } })), "Logo du bandeau : vrai ou faux attendu.");
        assert_eq!(ko(json!({ "hud": { "truck": { "scale": 10 } } })), "Taille du bandeau doit être un nombre entier entre 50 et 200.");
    }

    #[test]
    fn apparence_nettoyee() {
        let l = json!({ "theme": "rose", "accent": "#4fd1a5", "vision": "rg", "zoom": 115, "contrast": 1 });
        assert_eq!(nettoyer_look(l.as_object().unwrap()),
            json!({ "theme": "systeme", "accent": "#4FD1A5", "vision": "rg", "zoom": "115", "contrast": true, "motion": false }));
        assert_eq!(nettoyer_look(&Map::new())["accent"], "defaut");
        assert!(steam_id_valide("76561198000000000") && !steam_id_valide("7656119800000000"));
        assert!(discord_id_valide("12345678901234567890") && !discord_id_valide("1234567890123456789x"));
    }
}
