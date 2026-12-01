//! HUD : données du bandeau affiché par-dessus le jeu (`onHud` du contrat), comme `hudData()`
//! de main.js : profil, visibilité, données de démonstration du test, position de la fenêtre.
//! La fenêtre transparente elle-même est créée par la coquille (elle seule connaît Tauri).
use serde_json::{json, Value};

/// Profil du bandeau selon le véhicule (camion ou car).
pub fn options(reglages: &Value, vehicule: &str) -> Value {
    let profil = if vehicule == "car" { "bus" } else { "truck" };
    reglages["hud"][profil].clone()
}

/// Le bandeau ne s'affiche que quand on joue vraiment : données fraîches, pas de pause, jeu au premier plan.
pub fn visible(instantane: &Value, frais: bool, test: bool) -> bool {
    let l = &instantane["live"];
    let joue = instantane["connected"] == true && frais && l["paused"] != true && l["focused"] != false;
    joue || test
}

/// Données envoyées à la fenêtre du HUD.
pub fn donnees(instantane: &Value, reglages: &Value, frais: bool, test: bool) -> Value {
    let mut d = instantane.clone();
    if let Some(o) = d.as_object_mut() { o.remove("jobs"); }
    let vehicule = instantane["vehicleType"].as_str().unwrap_or("camion");
    d["options"] = options(reglages, vehicule);
    d["units"] = json!(if reglages["units"] == "imperial" { "imperial" } else { "metric" });
    d["game"] = reglages["activeGame"].clone();
    d["show"] = json!(visible(instantane, frais, test));
    d
}

/// Alerte montrée dans le bandeau (Paramètres → Notifications → « Afficher les alertes dans le bandeau ») :
/// textes sur une ligne et courts, durée bornée entre 3 et 30 s. Renvoie `(alerte, durée en secondes)`.
pub fn alerte(titre: &str, texte: &str, duree_s: f64) -> (Value, u64) {
    let propre = |t: &str, max: usize| t.chars().map(|c| if c.is_control() { ' ' } else { c }).take(max).collect::<String>().trim().to_string();
    let duree = if duree_s.is_finite() { duree_s.round().clamp(3.0, 30.0) as u64 } else { 10 };
    (json!({ "titre": propre(titre, 60), "texte": propre(texte, 160) }), duree)
}

/// Taille maximale du bandeau (assez large pour le style « Grand »), comme HUD_W / HUD_H de main.js.
pub const LARGEUR: f64 = 1440.0;
pub const HAUTEUR: f64 = 440.0;

/// Position et taille de la fenêtre (hudBounds) sur l'écran principal `(x, y, largeur, hauteur)`.
pub fn bornes(ecran: (f64, f64, f64, f64), reglages: &Value, vehicule: &str) -> (f64, f64, f64, f64) {
    let (ex, ey, ew, eh) = ecran;
    let (w, h) = (LARGEUR.min(ew), HAUTEUR.min(eh));
    let bas = options(reglages, vehicule)["position"] == "bas";
    let y = if bas { ey + (eh - h - 24.0).max(0.0) } else { ey + 4.0 };
    ((ex + (ew - w) / 2.0).round(), y, w, h)
}

/// Pendant le test (10 s) sans jeu : données d'exemple, comme hudData() de main.js. `t` en secondes.
pub fn demonstration(instantane: &mut Value, t: f64) {
    if instantane["connected"] == true { return; }
    instantane["live"] = json!({ "speed": (88.0 + t.sin() * 8.0) / 3.6, "speedLimit": 90.0 / 3.6, "odometer": 154320.5,
        "navDistance": 214000, "navTime": 10800, "localScale": 19, "gameTime": 1400, "job": { "delivery.time": 1460 } });
    instantane["job"] = json!({ "from": "Paris", "to": "Lyon", "cargo": "Électronique", "mass": 18000, "loaded": 38.4,
        "mode": "réel", "overPct": 1.2 });
    instantane["truckPreview"] = json!(true);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reglages() -> Value {
        json!({ "units": "imperial", "activeGame": "ats", "hud": { "truck": { "style": "navigation" }, "bus": { "style": "car" } } })
    }

    #[test]
    fn affiche_seulement_en_jeu() {
        let en_jeu = json!({ "connected": true, "live": { "paused": false }, "vehicleType": "camion", "jobs": [] });
        let d = donnees(&en_jeu, &reglages(), true, false);
        assert_eq!(d["show"], true);
        assert_eq!(d["units"], "imperial");
        assert_eq!(d["options"]["style"], "navigation");
        assert!(d.get("jobs").is_none());
        let pause = json!({ "connected": true, "live": { "paused": true } });
        assert!(!visible(&pause, true, false));
        assert!(!visible(&en_jeu, false, false), "données trop anciennes");
        assert!(visible(&pause, false, true), "le test force l'affichage");
    }

    #[test]
    fn bornes_et_demonstration() {
        let r = json!({ "hud": { "truck": { "position": "bas" }, "bus": {} } });
        assert_eq!(bornes((0.0, 0.0, 1920.0, 1080.0), &r, "camion"), (240.0, 616.0, 1440.0, 440.0));
        assert_eq!(bornes((0.0, 0.0, 1280.0, 720.0), &r, "car"), (0.0, 4.0, 1280.0, 440.0));
        let mut s = json!({ "connected": false });
        demonstration(&mut s, 0.0);
        assert_eq!(s["job"]["to"], "Lyon");
        let mut c = json!({ "connected": true, "live": { "speed": 1 } });
        demonstration(&mut c, 0.0);
        assert_eq!(c["live"]["speed"], 1, "en jeu, les vraies données restent");
    }

    #[test]
    fn profil_car() {
        assert_eq!(options(&reglages(), "car")["style"], "car");
    }

    #[test]
    fn alerte_courte_et_bornee() {
        let (a, d) = alerte("Carburant\nbas", &"x".repeat(500), 1.0);
        assert_eq!(a["titre"], "Carburant bas");
        assert_eq!(a["texte"].as_str().unwrap().len(), 160);
        assert_eq!(d, 3);
        assert_eq!(alerte("a", "b", 99.0).1, 30);
        assert_eq!(alerte("a", "b", f64::NAN).1, 10);
    }
}
