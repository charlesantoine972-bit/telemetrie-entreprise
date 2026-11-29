//! Les réglages en mémoire et leurs modifications (handlers `settings:*` de main.js, plus les
//! changements faits par le noyau : jeu détecté, cars reconnus, dossiers de jeu ajoutés).
//! Chaque modification est calculée sur une copie, écrite (G12), puis seulement gardée en mémoire :
//! si l'écriture échoue, l'appelant reçoit l'erreur et les réglages en mémoire n'ont pas bougé.
use crate::js::{etaler, objet, vrai};
use crate::stockage::{ecrire_reglages, lire_reglages, maintenant, Lecture};
use crate::verification::{discord_id_valide, nettoyer_look, steam_id_valide, verifier_modification};
use crate::{defauts, fusionner, jeux, migration, FICHIER};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// Réglages copiés tels quels depuis la modification vérifiée (`allowed` de `settings:set`).
const AUTORISES: [&str; 11] = ["vehicleType", "limitTruck", "limitCar", "racePct", "pseudo", "look", "atelier",
    "showSoon", "autoTelemetry", "steamId", "discordClientId"];
const CARS_RETENUS: usize = 40;

/// Ce que l'appelant doit faire après une modification.
#[derive(Debug, Clone, PartialEq)]
pub struct Effet {
    /// Les réglages complets (réponse du contrat).
    pub reglages: Value,
    /// Quelque chose a changé (et a été enregistré).
    pub change: bool,
    /// Le HUD doit être resynchronisé (`syncHud()`).
    pub hud: bool,
    /// Discord doit reprendre `reglages.discordClientId` (`discordPresence.setClientId`).
    pub discord: bool,
}

/// Les réglages de Diamond, avec le fichier où ils sont enregistrés.
#[derive(Debug, Clone)]
pub struct Reglages {
    fichier: PathBuf,
    valeurs: Value,
    /// Raison pour laquelle on n'écrit pas (fichier présent mais impossible à lire au démarrage).
    bloque: Option<String>,
}

impl Reglages {
    /// Lit `reglages.json` dans le dossier de données (voir [`crate::lire`]).
    pub fn charger(dossier: &Path) -> (Self, Lecture) {
        let fichier = dossier.join(FICHIER);
        let (lus, etat) = lire_reglages(&fichier, maintenant());
        let bloque = match &etat { Lecture::Erreur(e) => Some(e.clone()), _ => None };
        (Self { fichier, valeurs: fusionner(&Value::Object(lus)), bloque }, etat)
    }

    /// Réglages déjà en mémoire (ex. lus par [`crate::lire`]), enregistrés dans ce dossier.
    pub fn depuis(dossier: &Path, valeurs: Value) -> Self {
        Self { fichier: dossier.join(FICHIER), valeurs, bloque: None }
    }

    /// Les réglages complets (`getSettings()`).
    pub fn valeurs(&self) -> &Value { &self.valeurs }

    fn enregistrer(&self, nouveaux: &Value) -> Result<(), String> {
        if let Some(e) = &self.bloque {
            return Err(format!("Réglages non enregistrés : {FICHIER} n’a pas pu être lu au démarrage ({e})."));
        }
        ecrire_reglages(&self.fichier, nouveaux).map_err(|e| format!("Réglages non enregistrés : {e}."))
    }

    /// Enregistre la copie modifiée puis la garde en mémoire.
    fn appliquer(&mut self, nouveaux: Value, change: bool, hud: bool, discord: bool) -> Result<Effet, String> {
        if change {
            self.enregistrer(&nouveaux)?;
            self.valeurs = nouveaux;
        }
        Ok(Effet { reglages: self.valeurs.clone(), change, hud: hud && change, discord: discord && change })
    }

    /// `setSettings(patch)` : vérifie (S9), applique, enregistre. Erreur en français sinon.
    pub fn set_settings(&mut self, patch: &Value) -> Result<Effet, String> {
        let propre = verifier_modification(patch)?;
        if propre.get("steamId").and_then(Value::as_str).is_some_and(|s| !s.is_empty() && !steam_id_valide(s)) {
            return Err("Saisis un SteamID64 valide (17 chiffres).".into());
        }
        if propre.get("discordClientId").and_then(Value::as_str).is_some_and(|s| !s.is_empty() && !discord_id_valide(s)) {
            return Err("Saisis un ID d’application Discord valide (17 à 20 chiffres).".into());
        }
        let d = defauts();
        let mut r = self.valeurs.clone();
        let ancien_look = objet(r.get("look"));
        let m = r.as_object_mut().ok_or("Réglages invalides.")?;
        for k in AUTORISES {
            if let Some(v) = propre.get(k) { m.insert(k.into(), v.clone()); }
        }
        if let Some(l) = propre.get("look") {
            // Corrigé : l'apparence envoyée complète l'ancienne (main.js repartait des défauts).
            m.insert("look".into(), nettoyer_look(&etaler(ancien_look, objet(Some(l)))));
        }
        if let Some(md) = propre.get("modules") {
            let modules = etaler(etaler(objet(d.get("modules")), objet(m.get("modules"))), objet(Some(md)));
            m.insert("modules".into(), Value::Object(modules));
        }
        if let Some(h) = propre.get("hud") {
            let hud = migration::fusionner_hud(&d["hud"], m.get("hud"), Some(h));
            m.insert("hud".into(), hud);
        }
        if let Some(u) = propre.get("units") {
            m.insert("units".into(), json!(if u == "imperial" { "imperial" } else { "metric" }));
        }
        jeux::retenir_actif(&mut r);
        let hud = propre.contains_key("modules") || propre.contains_key("hud");
        self.appliquer(r, true, hud, propre.contains_key("discordClientId"))
    }

    /// `setGame(game)` : range les réglages du jeu actuel, charge ceux de l'autre.
    pub fn set_game(&mut self, jeu: &str) -> Result<Effet, String> {
        let mut r = self.valeurs.clone();
        let change = jeux::changer_de_jeu(&mut r, jeu);
        self.appliquer(r, change, true, false)
    }

    /// `setGameKey(game, key, value)` : aujourd'hui seulement `atelier` (converti en vrai/faux).
    pub fn set_game_key(&mut self, jeu: &str, cle: &str, valeur: &Value) -> Result<Effet, String> {
        let mut r = self.valeurs.clone();
        let change = jeux::changer_cle(&mut r, jeu, cle, valeur);
        self.appliquer(r, change, true, false)
    }

    /// `copyGameSettings(from, to)` : tout sauf les unités.
    pub fn copy_game_settings(&mut self, de: &str, vers: &str) -> Result<Effet, String> {
        let mut r = self.valeurs.clone();
        let change = jeux::copier(&mut r, de, vers);
        self.appliquer(r, change, true, false)
    }

    /// Jeu détecté en cours de partie : vrai si les réglages ont changé (alors resynchroniser le HUD
    /// et envoyer `settings:changed`). Comme main.js, un échec d'écriture n'annule pas le changement
    /// (le HUD doit suivre le jeu lancé) ; il est seulement signalé dans la console.
    pub fn changer_jeu_detecte(&mut self, jeu: &str) -> bool {
        let jeu = if jeu == "ats" { "ats" } else { "ets2" };
        if !jeux::changer_de_jeu(&mut self.valeurs, jeu) { return false; }
        if let Err(e) = self.enregistrer(&self.valeurs) { eprintln!("Réglages : {e}"); }
        true
    }

    /// Car vu en service (`est_car`) ou camion finalement (`!est_car`) : liste `coachVehicles`
    /// (40 derniers au plus). Vrai si la liste a changé. Échec d'écriture signalé seulement.
    pub fn noter_vehicule_car(&mut self, id: &str, est_car: bool) -> bool {
        let mut liste: Vec<Value> = self.valeurs.get("coachVehicles").and_then(Value::as_array).cloned().unwrap_or_default();
        let present = liste.iter().any(|v| v == id);
        if present == est_car { return false; }
        if est_car {
            liste.push(json!(id));
            let trop = liste.len().saturating_sub(CARS_RETENUS);
            liste.drain(..trop);
        } else {
            liste.retain(|v| v != id);
        }
        self.valeurs["coachVehicles"] = Value::Array(liste);
        if let Err(e) = self.enregistrer(&self.valeurs) { eprintln!("Réglages : {e}"); }
        true
    }

    /// Dossier de jeu choisi à la main (`plugin:choose`), à vérifier AVANT avec
    /// `tch_jeu::dossier_de_jeu_valide`. Ajouté à `customGamePaths` s'il n'y est pas.
    pub fn ajouter_dossier_jeu(&mut self, dossier: &str) -> Result<Effet, String> {
        let mut r = self.valeurs.clone();
        let mut liste: Vec<Value> = r.get("customGamePaths").and_then(Value::as_array).cloned().unwrap_or_default();
        let change = !liste.iter().any(|v| v == dossier);
        if change { liste.push(json!(dossier)); }
        r["customGamePaths"] = Value::Array(liste);
        self.appliquer(r, change, false, false)
    }

    /// Dossier de tuiles TsMap choisi pour l'ancienne carte (`map.selectTileset`), ou `None` pour
    /// revenir aux tuiles téléchargées (`map.useLegacy`). Le dossier est vérifié AVANT par tch-carte.
    pub fn regler_tuiles(&mut self, jeu: &str, dossier: Option<&str>) -> Result<Effet, String> {
        if !matches!(jeu, "ets2" | "ats") { return Err("Jeu de carte inconnu.".into()); }
        let mut r = self.valeurs.clone();
        let mut m = r.get("mapTilesets").and_then(Value::as_object).cloned().unwrap_or_default();
        let avant = m.get(jeu).cloned();
        match dossier { Some(d) => { m.insert(jeu.into(), json!(d)); } None => { m.remove(jeu); } }
        let change = avant != m.get(jeu).cloned();
        r["mapTilesets"] = Value::Object(m);
        self.appliquer(r, change, false, false)
    }

    /// Dossiers de jeu ajoutés à la main (pour `tch_jeu`).
    pub fn dossiers_de_jeu(&self) -> Vec<String> {
        self.valeurs.get("customGamePaths").and_then(Value::as_array)
            .map(|l| l.iter().filter_map(|v| v.as_str().map(String::from)).collect()).unwrap_or_default()
    }

    /// `true` si le module HUD est activé.
    pub fn hud_active(&self) -> bool { vrai(self.valeurs.get("modules").and_then(|m| m.get("hud"))) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dossier(nom: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("tch-parametres-reglages-{nom}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    fn sur_disque(d: &Path) -> Value { serde_json::from_str(&std::fs::read_to_string(d.join(FICHIER)).unwrap()).unwrap() }

    #[test]
    fn set_settings_applique_et_enregistre() {
        let d = dossier("set");
        let (mut r, etat) = Reglages::charger(&d);
        assert_eq!(etat, Lecture::Absent);
        let e = r.set_settings(&json!({ "pseudo": " James ", "limitTruck": 90, "hud": { "bus": { "opacity": 60 } }, "units": "imperial" })).unwrap();
        assert!(e.change && e.hud && !e.discord);
        assert_eq!(e.reglages["pseudo"], "James");
        assert_eq!(e.reglages["hud"]["bus"]["opacity"], 60);
        assert_eq!(e.reglages["hud"]["bus"]["style"], "navigation");
        assert_eq!(e.reglages["games"]["ets2"]["limitTruck"], 90, "rememberActive");
        assert_eq!(e.reglages["games"]["ets2"]["units"], "imperial");
        assert_eq!(sur_disque(&d)["pseudo"], "James");
        let e = r.set_settings(&json!({ "modules": { "hud": true }, "discordClientId": "" })).unwrap();
        assert!(e.hud && e.discord && r.hud_active());
        // relu au prochain démarrage
        let (r2, etat) = Reglages::charger(&d);
        assert_eq!(etat, Lecture::Ok);
        assert_eq!(r2.valeurs()["limitTruck"], 90);
    }

    #[test]
    fn identifiants_steam_et_discord_verifies() {
        let (mut r, _) = Reglages::charger(&dossier("ids"));
        assert_eq!(r.set_settings(&json!({ "steamId": "1234" })).unwrap_err(), "Saisis un SteamID64 valide (17 chiffres).");
        assert_eq!(r.set_settings(&json!({ "discordClientId": "abc" })).unwrap_err(), "Saisis un ID d’application Discord valide (17 à 20 chiffres).");
        assert_eq!(r.set_settings(&json!({ "steamId": "76561198000000000" })).unwrap().reglages["steamId"], "76561198000000000");
        assert_eq!(r.set_settings(&json!({ "steamId": "" })).unwrap().reglages["steamId"], "");
        assert_eq!(r.set_settings(&json!({ "inconnu": 1 })).unwrap_err(), "Réglage inconnu : inconnu.");
    }

    #[test]
    fn apparence_nettoyee_et_completee() {
        let (mut r, _) = Reglages::charger(&dossier("look"));
        r.set_settings(&json!({ "look": { "theme": "clair", "accent": "#4fd1a5", "zoom": "130" } })).unwrap();
        let e = r.set_settings(&json!({ "look": { "vision": "rg", "theme": "rose" } })).unwrap();
        assert_eq!(e.reglages["look"], json!({ "theme": "systeme", "accent": "#4FD1A5", "vision": "rg", "zoom": "130", "contrast": false, "motion": false }));
    }

    #[test]
    fn ecriture_ratee_rien_ne_change() {
        let d = dossier("rate");
        let (mut r, _) = Reglages::charger(&d);
        std::fs::create_dir_all(d.join("reglages.json.tmp")).unwrap();
        let avant = r.valeurs().clone();
        assert!(r.set_settings(&json!({ "pseudo": "Jo" })).unwrap_err().starts_with("Réglages non enregistrés"));
        assert!(r.set_game("ats").is_err());
        assert_eq!(r.valeurs(), &avant, "réglages en mémoire inchangés");
    }

    #[test]
    fn fichier_illisible_jamais_ecrase() {
        let d = dossier("bloque");
        std::fs::create_dir_all(d.join(FICHIER)).unwrap(); // « fichier » impossible à lire
        let (mut r, etat) = Reglages::charger(&d);
        assert_eq!(etat.etat(), "erreur");
        assert!(r.set_settings(&json!({ "pseudo": "Jo" })).is_err());
    }

    #[test]
    fn changements_de_jeu() {
        let d = dossier("jeu");
        let (mut r, _) = Reglages::charger(&d);
        let e = r.set_game("ats").unwrap();
        assert!(e.change && e.hud);
        assert_eq!(e.reglages["units"], "imperial");
        assert_eq!(sur_disque(&d)["activeGame"], "ats");
        let e = r.set_game("ats").unwrap();
        assert!(!e.change && !e.hud, "déjà actif : rien à faire");
        assert!(!r.set_game_key("ats", "units", &json!("metric")).unwrap().change);
        assert_eq!(r.set_game_key("ets2", "atelier", &json!(1)).unwrap().reglages["games"]["ets2"]["atelier"], true);
        r.set_settings(&json!({ "limitTruck": 70 })).unwrap();
        assert_eq!(r.copy_game_settings("ats", "ets2").unwrap().reglages["games"]["ets2"]["limitTruck"], 70);
        assert!(!r.changer_jeu_detecte("ats"), "déjà sur ATS");
        assert!(r.changer_jeu_detecte("eurotrucks2"), "tout autre nom = ETS2, comme main.js");
        assert_eq!(sur_disque(&d)["activeGame"], "ets2");
    }

    #[test]
    fn cars_reconnus_et_dossiers_de_jeu() {
        let d = dossier("cars");
        let (mut r, _) = Reglages::charger(&d);
        for i in 0..45 { assert!(r.noter_vehicule_car(&format!("bus{i}"), true)); }
        assert!(!r.noter_vehicule_car("bus44", true), "déjà connu");
        let liste = r.valeurs()["coachVehicles"].as_array().unwrap().clone();
        assert_eq!(liste.len(), 40);
        assert_eq!(liste[0], "bus5", "les plus anciens sortent");
        assert!(r.noter_vehicule_car("bus5", false));
        assert!(!r.noter_vehicule_car("bus5", false));
        assert_eq!(sur_disque(&d)["coachVehicles"].as_array().unwrap().len(), 39);
        assert!(r.ajouter_dossier_jeu("D:\\Jeux\\ETS2").unwrap().change);
        assert!(!r.ajouter_dossier_jeu("D:\\Jeux\\ETS2").unwrap().change);
        assert_eq!(r.dossiers_de_jeu(), vec!["D:\\Jeux\\ETS2".to_string()]);
        assert_eq!(sur_disque(&d)["customGamePaths"], json!(["D:\\Jeux\\ETS2"]));
    }

    #[test]
    fn tuiles_de_carte() {
        let d = dossier("tuiles");
        let (mut r, _) = Reglages::charger(&d);
        assert!(r.regler_tuiles("ets2", Some("C:\\TsMap")).unwrap().change);
        assert_eq!(sur_disque(&d)["mapTilesets"]["ets2"], "C:\\TsMap");
        assert!(!r.regler_tuiles("ets2", Some("C:\\TsMap")).unwrap().change);
        assert!(r.regler_tuiles("ets2", None).unwrap().change);
        assert!(sur_disque(&d)["mapTilesets"].get("ets2").is_none());
        assert!(r.regler_tuiles("fs22", None).is_err());
    }
}
