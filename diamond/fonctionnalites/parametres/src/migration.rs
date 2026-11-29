//! Fusion des réglages lus avec les défauts : `mergeSavedSettings` et `mergeHudSettings`
//! (src/settings.js) et le filtrage de `mapTilesets` (loadSettings de main.js).
use crate::js::{etaler, objet, vrai};
use serde_json::{json, Map, Value};

const CLES_HUD_A_PLAT: [&str; 5] = ["style", "position", "logo", "opacity", "scale"];
const THEMES_ANCIENS: [&str; 2] = ["sombre", "clair"];

/// `mergeSavedSettings(defaults, saved)` : défauts + réglages lus, ancien `theme` → `look.theme`,
/// anciennes clés du HUD à plat (avant les profils camion / car) reprises dans les deux profils.
pub fn fusionner_lus(defauts: &Value, lus: &Value) -> Map<String, Value> {
    let mut r = etaler(objet(Some(defauts)), objet(Some(lus)));
    let look_defaut = objet(defauts.get("look"));
    if vrai(r.get("theme")) {
        let ancien = r.remove("theme").unwrap_or(Value::Null);
        let theme = match ancien.as_str() { Some(t) if THEMES_ANCIENS.contains(&t) => t, _ => "systeme" };
        let mut look = look_defaut.clone();
        look.insert("theme".into(), json!(theme));
        r.insert("look".into(), Value::Object(look));
    }
    let look = etaler(look_defaut, objet(r.get("look")));
    r.insert("look".into(), Value::Object(look));

    let hud_lu = objet(r.get("hud"));
    let hud_defaut = objet(defauts.get("hud"));
    let a_plat: Map<String, Value> = CLES_HUD_A_PLAT.iter()
        .filter_map(|k| hud_lu.get(*k).map(|v| (k.to_string(), v.clone()))).collect();
    let mut hud = Map::new();
    for p in ["truck", "bus"] {
        let profil = etaler(etaler(objet(hud_defaut.get(p)), a_plat.clone()), objet(hud_lu.get(p)));
        hud.insert(p.into(), Value::Object(profil));
    }
    r.insert("hud".into(), Value::Object(hud));
    r
}

/// `mapTilesets` : seulement `ets2` / `ats` vers un texte (dossier des tuiles de carte).
pub fn filtrer_tuiles(r: &mut Map<String, Value>) {
    let propre: Map<String, Value> = match r.get("mapTilesets") {
        Some(Value::Object(m)) => m.iter()
            .filter(|(jeu, dossier)| matches!(jeu.as_str(), "ets2" | "ats") && dossier.is_string())
            .map(|(k, v)| (k.clone(), v.clone())).collect(),
        _ => Map::new(),
    };
    r.insert("mapTilesets".into(), Value::Object(propre));
}

/// `mergeHudSettings(defaults, current, patch)` : profils camion et car indépendants.
pub fn fusionner_hud(defauts: &Value, actuel: Option<&Value>, modif: Option<&Value>) -> Value {
    let (d, a, m) = (objet(Some(defauts)), objet(actuel), objet(modif));
    let mut r = etaler(etaler(d.clone(), a.clone()), m.clone());
    for p in ["truck", "bus"] {
        let profil = etaler(etaler(objet(d.get(p)), objet(a.get(p))), objet(m.get(p)));
        r.insert(p.into(), Value::Object(profil));
    }
    Value::Object(r)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn defauts() -> Value {
        json!({ "look": { "theme": "systeme" }, "hud": {
            "truck": { "style": "navigation", "position": "haut", "logo": true, "opacity": 82, "scale": 100 },
            "bus": { "style": "navigation", "position": "haut", "logo": true, "opacity": 82, "scale": 100 } } })
    }

    // Port de « les profils HUD camion et bus restent indépendants et migrent les anciens réglages »
    #[test]
    fn profils_hud_independants_et_migration() {
        let d = defauts();
        let migre = Value::Object(fusionner_lus(&d, &json!({ "hud": { "style": "bandeau", "opacity": 60 } })));
        assert_eq!(migre["hud"]["truck"]["style"], "bandeau");
        assert_eq!(migre["hud"]["bus"]["style"], "bandeau");
        assert_eq!(migre["hud"]["truck"]["opacity"], 60);
        let separe = Value::Object(fusionner_lus(&d, &json!({ "hud": { "truck": { "style": "minimal" }, "bus": { "style": "compact" } } })));
        assert_eq!(separe["hud"]["truck"]["style"], "minimal");
        assert_eq!(separe["hud"]["bus"]["style"], "compact");
        assert_eq!(separe["hud"]["truck"]["position"], "haut");
        let bus = fusionner_hud(&d["hud"], Some(&separe["hud"]), Some(&json!({ "bus": { "opacity": 60 } })));
        assert_eq!(bus["truck"]["style"], "minimal");
        assert_eq!(bus["bus"]["style"], "compact");
        assert_eq!(bus["bus"]["opacity"], 60);
        let camion = fusionner_hud(&d["hud"], Some(&bus), Some(&json!({ "truck": { "scale": 125 } })));
        assert_eq!(camion["truck"]["style"], "minimal");
        assert_eq!(camion["truck"]["scale"], 125);
        assert_eq!(camion["bus"]["opacity"], 60);
    }

    #[test]
    fn ancien_theme_migre_vers_look() {
        let r = fusionner_lus(&defauts(), &json!({ "theme": "clair" }));
        assert!(!r.contains_key("theme"));
        assert_eq!(r["look"]["theme"], "clair");
        let r = fusionner_lus(&defauts(), &json!({ "theme": "rose" }));
        assert_eq!(r["look"]["theme"], "systeme");
    }

    #[test]
    fn tuiles_de_carte_filtrees() {
        let mut r = fusionner_lus(&defauts(), &json!({ "mapTilesets": { "ets2": "D:\\tuiles", "ats": 3, "autre": "x" } }));
        filtrer_tuiles(&mut r);
        assert_eq!(r["mapTilesets"], json!({ "ets2": "D:\\tuiles" }));
        let mut r = fusionner_lus(&defauts(), &json!({ "mapTilesets": ["x"] }));
        filtrer_tuiles(&mut r);
        assert_eq!(r["mapTilesets"], json!({}));
    }
}
