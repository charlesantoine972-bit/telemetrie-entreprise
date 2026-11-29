//! Paramètres : `reglages.json` dans le dossier de données de Diamond (passé par l'appelant).
//! Même forme et mêmes règles que la version classique (`src/settings.js`, `src/game-settings.js`,
//! handlers `settings:*` de main.js) : voir CONTRAT-NOYAU.md.
//!
//! - [`lire`] / [`Reglages::charger`] : lecture sûre (G5) et fusion avec les défauts ;
//! - [`Reglages`] : `set_settings` (S9), `set_game`, `set_game_key`, `copy_game_settings`, et les
//!   changements faits par le noyau ; toute écriture est atomique (G12).
use serde_json::{json, Value};
use std::path::Path;

mod js;
pub mod jeux;
pub mod migration;
mod reglages;
pub mod stockage;
pub mod systeme;
pub mod verification;

pub use reglages::{Effet, Reglages};
pub use stockage::Lecture;
pub use verification::{nettoyer_look, verifier_modification, CLES_REGLAGES};

pub const FICHIER: &str = "reglages.json";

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

/// Fusionne les réglages lus avec les défauts, comme `loadSettings` de main.js :
/// `mergeSavedSettings` (ancien `theme`, HUD à plat), filtrage de `mapTilesets`, puis `initGameSettings`.
pub fn fusionner(lus: &Value) -> Value {
    let mut r = migration::fusionner_lus(&defauts(), lus);
    migration::filtrer_tuiles(&mut r);
    let mut r = Value::Object(r);
    jeux::initialiser(&mut r);
    r
}

/// Lit les réglages du dossier donné (G5) : fichier illisible mis de côté et copie de secours reprise,
/// copie de secours du jour faite si besoin. Ne réécrit jamais `reglages.json` lui-même.
/// Pour modifier ensuite les réglages, préférer [`Reglages::charger`].
pub fn lire(dossier: &Path) -> (Value, Lecture) {
    let (r, etat) = Reglages::charger(dossier);
    (r.valeurs().clone(), etat)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dossier(nom: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("tch-diamond-test-{nom}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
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
        assert_eq!(etat, Lecture::Ok);
        assert_eq!(r["pseudo"], "Charles");
        assert_eq!(r["look"]["theme"], "sombre");
        assert_eq!(r["look"]["zoom"], "100");
        assert_eq!(r["hud"]["bus"]["opacity"], 50);
        assert_eq!(r["hud"]["bus"]["style"], "navigation");
        assert!(d.join("reglages.bak.json").exists(), "copie de secours du jour");
    }

    #[test]
    fn fichier_abime_n_est_pas_ecrase() {
        let d = dossier("abime");
        std::fs::write(d.join(FICHIER), "{ pas du json").unwrap();
        let (r, etat) = lire(&d);
        assert_eq!(etat.etat(), "defaut");
        assert_eq!(r["limitCar"], 110);
        assert_eq!(std::fs::read_to_string(etat.fichier_abime().unwrap()).unwrap(), "{ pas du json");
    }

    #[test]
    fn jeu_actif_charge_ses_reglages() {
        let r = fusionner(&json!({ "activeGame": "ats", "games": { "ats": { "limitTruck": 65, "units": "imperial" } } }));
        assert_eq!(r["limitTruck"], 65);
        assert_eq!(r["units"], "imperial");
    }

    #[test]
    fn anciens_reglages_migres() {
        let r = fusionner(&json!({ "theme": "sombre", "hud": { "style": "bandeau" }, "mapTilesets": { "ets2": 1 } }));
        assert_eq!(r["look"]["theme"], "sombre");
        assert!(r.get("theme").is_none());
        assert_eq!(r["hud"]["bus"]["style"], "bandeau");
        assert_eq!(r["games"]["ats"]["hud"]["truck"]["style"], "bandeau");
        assert_eq!(r["mapTilesets"], json!({}));
    }
}
