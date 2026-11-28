//! HUD : données du bandeau affiché par-dessus le jeu (`onHud` du contrat), comme `hudData()`
//! de main.js. Étape 1 : la logique seulement ; l'aperçu du HUD dans l'appli vit déjà grâce à la
//! télémétrie. La fenêtre transparente par-dessus le jeu arrive à l'étape 2.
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
    fn profil_car() {
        assert_eq!(options(&reglages(), "car")["style"], "car");
    }
}
