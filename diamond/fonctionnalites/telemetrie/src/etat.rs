//! État en mémoire de la télémétrie, mis à jour à chaque message du plugin : `onState` de
//! `src/telemetry.js` (missions suivies, kilomètres chargé / à vide, carburant).
use crate::coach::est_car;
use crate::historique;
use crate::js::{ajouter, egal_strict, en_nombre, fini, lire, nombre, vrai};
use crate::mission::{cle_jeu, mission_bus, mission_camion, mission_car_job, nom_vehicule};
use serde_json::{json, Map, Value};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const MAX_TICK_KM: f64 = 0.5; // au-delà : saut (ferry, train, changement de camion) -> non compté
pub(crate) const CONNECTE: Duration = Duration::from_secs(3);
pub(crate) const FRAIS: Duration = Duration::from_millis(700);
const SAUVEGARDE: Duration = Duration::from_secs(10);
const DELAI_FIN_CAMION: Duration = Duration::from_secs(2);
const DELAI_FIN_CAR: Duration = Duration::from_secs(60); // bus_job.completed peut arriver après le dernier arrêt
const FILE_MAX: usize = 200;

/// Point de tracé : x, z (mètres, arrondis), chargé 1 / 0. `None` = coupure du trait.
pub type Point = [f64; 3];

/// Ce que la version classique émet (`telemetry.emit`) ; l'appelant les lit avec `prendre_evenements()`.
#[derive(Debug, Clone, PartialEq)]
pub enum Evenement {
    /// « coachVehicle » : véhicule vu en service car, à ajouter à `settings.coachVehicles`.
    Car(String),
    /// « notCoachVehicle » : véhicule mémorisé comme car qui tire une remorque, à retirer.
    PasCar(String),
    /// « event » : évènement de jeu reçu (`lastEvent`).
    Jeu(Value),
    /// « job » : mission terminée, telle qu'enregistrée dans l'historique.
    Mission(Value),
    /// Nouveau (G5) : donnees.json était illisible ; à signaler à l'utilisateur.
    Historique(Value),
}

impl Evenement {
    pub fn nom(&self) -> &'static str {
        match self { Evenement::Car(_) => "coachVehicle", Evenement::PasCar(_) => "notCoachVehicle", Evenement::Jeu(_) => "event", Evenement::Mission(_) => "job", Evenement::Historique(_) => "history" }
    }
}

pub fn heure_systeme() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64) }

pub struct Etat {
    pub(crate) donnees: Map<String, Value>,
    pub(crate) live: Option<Value>,
    pub(crate) g: Option<[f64; 3]>,
    pub(crate) jolt_arme: bool,
    pub(crate) dernier_paquet: Option<Instant>,
    pub(crate) dernier_odo: Option<f64>, // None = null en JavaScript ; NaN = valeur non numérique
    pub(crate) dernier_carburant: Option<f64>,
    pub(crate) dernier_camion: Option<String>,
    pub(crate) dernier_jeu_carburant: Option<&'static str>,
    pub(crate) courante: Option<Map<String, Value>>,
    pub(crate) chemin: Vec<Option<Point>>, // tracé de la mission en cours (`current.path`)
    pub(crate) session: [f64; 2],
    pub(crate) session_debut: u64,
    pub(crate) dernier_evenement: Option<Value>,
    pub(crate) sale: bool,
    pub(crate) trace: Vec<Option<Point>>,
    pub(crate) jeu_trace: Option<&'static str>,
    minute_horloge: Option<Value>,
    pub(crate) horloge_a: Option<Instant>,
    id_vehicule: Option<Value>,
    pub(crate) odo_montee: Option<f64>,
    pub(crate) cle_terminee: Option<String>,
    pub(crate) fin_en_attente: Option<Instant>,
    pub(crate) configs: Map<String, Value>,
    pub(crate) car_job: Option<Value>,
    pub(crate) erreur_socket: Option<String>,
    pub(crate) reglages: Value,
    evenements: VecDeque<Evenement>,
    dossier: Option<PathBuf>,
    pub(crate) historique: Value,
    ecriture_permise: bool,
    derniere_sauvegarde: Option<Instant>,
    pub(crate) erreur_sauvegarde: Option<String>,
    arrete: bool,
    /// Heure murale en ms (`Date.now()`) et date locale du jour (`today()`), remplaçables dans les tests.
    pub(crate) horloge: fn() -> u64,
    pub(crate) date_locale: fn(u64) -> String,
}

impl Default for Etat {
    fn default() -> Self { Etat::nouveau(None) }
}

impl Etat {
    /// État neuf ; avec un dossier, l'historique `donnees.json` y est lu (et y sera écrit).
    pub fn nouveau(dossier: Option<PathBuf>) -> Self {
        let maintenant = heure_systeme();
        let (donnees, historique, ecriture_permise) = match &dossier {
            Some(d) => { let c = historique::charger(d, maintenant); (c.donnees, c.etat, c.ecriture_permise) }
            None => (historique::vide(), json!({ "etat": "absent" }), true),
        };
        let mut e = Etat {
            donnees, live: None, g: None, jolt_arme: true, dernier_paquet: None, dernier_odo: None, dernier_carburant: None,
            dernier_camion: None, dernier_jeu_carburant: None, courante: None, chemin: Vec::new(), session: [0.0; 2],
            session_debut: maintenant, dernier_evenement: None, sale: false, trace: Vec::new(), jeu_trace: None,
            minute_horloge: None, horloge_a: None, id_vehicule: None, odo_montee: None, cle_terminee: None, fin_en_attente: None,
            configs: Map::new(), car_job: None, erreur_socket: None, reglages: json!({}), evenements: VecDeque::new(),
            dossier, historique: historique.clone(), ecriture_permise, derniere_sauvegarde: None, erreur_sauvegarde: None,
            arrete: false, horloge: heure_systeme, date_locale: historique::date_locale,
        };
        if matches!(historique["etat"].as_str(), Some("restaure" | "defaut" | "bloque")) { e.emettre(Evenement::Historique(historique)); }
        e
    }

    /// Réglages (forme de getSettings()) utilisés jusqu'au prochain appel.
    pub fn definir_reglages(&mut self, reglages: &Value) { self.reglages = reglages.clone(); }

    pub(crate) fn ms(&self) -> u64 { (self.horloge)() }
    pub(crate) fn aujourdhui(&self) -> String { (self.date_locale)(self.ms()) }

    pub(crate) fn emettre(&mut self, ev: Evenement) {
        // Le JS réémet « coachVehicle » à chaque paquet tant que les réglages n'ont pas changé : on n'empile
        // pas deux fois de suite le même, et la file reste bornée si personne ne la lit.
        if matches!(ev, Evenement::Car(_) | Evenement::PasCar(_)) && self.evenements.back() == Some(&ev) { return; }
        if self.evenements.len() >= FILE_MAX { self.evenements.pop_front(); }
        self.evenements.push_back(ev);
    }
    pub fn prendre_evenements(&mut self) -> Vec<Evenement> { self.evenements.drain(..).collect() }

    pub(crate) fn cars_connus(&self) -> Vec<String> {
        self.reglages.get("coachVehicles").and_then(Value::as_array)
            .map(|l| l.iter().filter_map(|v| v.as_str().map(String::from)).collect()).unwrap_or_default()
    }

    pub fn connecte(&self, t: Instant) -> bool { self.dernier_paquet.is_some_and(|p| t.duration_since(p) < CONNECTE) }
    /// Données assez récentes pour afficher le HUD (le jeu n'envoie plus rien quand il est réduit).
    pub fn frais(&self, t: Instant) -> bool { self.dernier_paquet.is_some_and(|p| t.duration_since(p) < FRAIS) }

    /// Traite un message brut du plugin. Un message illisible est ignoré, comme dans la version classique.
    pub fn recevoir(&mut self, octets: &[u8], t: Instant) {
        let Ok(msg) = serde_json::from_str::<Value>(&String::from_utf8_lossy(octets)) else { return };
        self.dernier_paquet = Some(t);
        match msg.get("type").and_then(Value::as_str) {
            Some("state") => self.sur_etat(msg, t),
            Some("gameplay") => self.sur_evenement(&msg, t),
            Some("config") => if let Some(id) = msg.get("id").and_then(Value::as_str) {
                let data = msg.get("data").cloned().unwrap_or(Value::Null); // diagnostic
                if id == "car_job" { self.car_job = Some(data.clone()).filter(|d| d.is_object() || d.is_array()); }
                self.configs.insert(id.to_string(), data);
            },
            Some("shutdown") => {
                self.live = None; self.dernier_odo = None; self.dernier_carburant = None;
                self.dernier_camion = None; self.dernier_jeu_carburant = None; self.car_job = None;
            }
            _ => {}
        }
    }

    /// `onState` : état reçu du plugin.
    pub(crate) fn sur_etat(&mut self, mut s: Value, t: Instant) {
        // Une livraison camion en cours prime : le jeu peut laisser l'ancienne configuration bus_job remplie.
        if vrai(s.get("job")) && vrai(s.get("busJob")) { if let Some(o) = s.as_object_mut() { o.insert("busJob".into(), Value::Null); } }
        self.live = Some(s.clone());
        let kmh = en_nombre(s.get("speed")) * 3.6;
        let now = self.ms();
        // Horloge : le jeu ne donne que les minutes ; on note quand la minute change pour estimer les secondes.
        if !egal_strict(s.get("gameTime"), self.minute_horloge.as_ref()) { self.minute_horloge = s.get("gameTime").cloned(); self.horloge_a = Some(t); }
        // Véhicule : distance depuis la montée à bord, et apprentissage des cars vus en service.
        let truck = s.get("truck");
        let id_v = if !vrai(truck) { truck.cloned() } else if vrai(lire(truck, "id")) { lire(truck, "id").cloned() } else { Some(Value::String(nom_vehicule(truck))) };
        if !egal_strict(id_v.as_ref(), self.id_vehicule.as_ref()) { self.id_vehicule = id_v; self.odo_montee = fini(s.get("odometer")); }
        let connus = self.cars_connus();
        if let Some(Value::String(id)) = lire(truck, "id") {
            if vrai(s.get("busJob")) && !id.is_empty() && !connus.contains(id) && !est_car(truck, &[]) { self.emettre(Evenement::Car(id.clone())); }
            // Un véhicule mémorisé comme car par erreur (ancien bus_job resté rempli) qui tire une remorque est un camion.
            if vrai(s.get("job")) && vrai(s.get("trailerConnected")) && connus.contains(id) { self.emettre(Evenement::PasCar(id.clone())); }
        }

        // bus_job fournit les étapes d'autocar ; job fournit les livraisons camion.
        let active = mission_bus(s.get("busJob"))
            .or_else(|| if vrai(s.get("job")) { Some(mission_camion(s.get("job"))) } else { mission_car_job(self.car_job.as_ref()) });
        let cle = active.as_ref().and_then(|m| m.get("key")).and_then(Value::as_str).map(String::from);
        if cle.is_none() { self.cle_terminee = None; }
        let cle_courante = self.courante.as_ref().and_then(|c| c.get("key")).and_then(Value::as_str).map(String::from);
        match (&cle, active) {
            (Some(k), Some(m)) if Some(k) != self.cle_terminee.as_ref() && cle_courante.as_ref() != Some(k) => {
                if self.courante.is_some() { self.finir("interrompue", None, false, t); }
                let mut c: Map<String, Value> = Map::new();
                c.insert("key".into(), json!(k));
                c.insert("started".into(), json!(now));
                let (depart, societe) = (crate::js::ou(m.get("from"), Value::Null), crate::js::ou(m.get("fromCompany"), Value::Null));
                c.extend(m);
                for (cle, v) in [("loaded", 0), ("empty", 0), ("over", 0), ("maxSpeed", 0), ("fuelUsed", 0), ("fuelAdded", 0)] { c.insert(cle.into(), json!(v)); }
                c.insert("fuelStops".into(), json!([]));
                c.insert("expenses".into(), json!(0));
                c.insert("expenseItems".into(), json!([]));
                c.insert("truck".into(), json!(if vrai(truck) { nom_vehicule(truck) } else { String::new() }));
                c.insert("game".into(), json!(cle_jeu(s.get("game"))));
                c.insert("path".into(), json!([])); // place gardée ; les points sont dans `self.chemin`
                // Feuille de route : points de passage (départ, arrêts desservis, arrivée ou abandon)
                c.insert("stops".into(), json!([{ "kind": "départ", "name": depart, "company": societe, "at": now, "km": 0 }]));
                self.courante = Some(c);
                self.chemin.clear();
            }
            (Some(k), Some(m)) if cle_courante.as_ref() == Some(k) && m.get("missionType") == Some(&json!("bus")) => {
                // Le car est passé à l'étape suivante : l'arrêt visé jusqu'ici vient d'être desservi.
                let avant = self.courante.as_ref().map_or(0.0, |c| { let v = en_nombre(c.get("stageCurrent")); if v.is_nan() { 0.0 } else { v } });
                if en_nombre(m.get("stageCurrent")) > avant {
                    let arret = self.courante.as_ref().and_then(|c| c.get("nextStop")).cloned();
                    self.marquer_arret("arrêt", arret.as_ref(), None);
                }
                if let Some(c) = self.courante.as_mut() { for k in ["nextStop", "stageCurrent", "stageCount"] { if let Some(v) = m.get(k) { c.insert(k.into(), v.clone()); } } }
            }
            (None, _) if self.courante.is_some() && self.fin_en_attente.is_none() => {
                // Ancienne version du jeu sans évènement de livraison : on clôture quand la mission disparaît
                let car = self.courante.as_ref().and_then(|c| c.get("missionType")) == Some(&json!("bus"));
                self.fin_en_attente = Some(t + if car { DELAI_FIN_CAR } else { DELAI_FIN_CAMION });
            }
            _ => {}
        }

        // Kilomètres
        let odo = s.get("odometer");
        let odo_brut = if odo == Some(&Value::Null) { None } else { Some(en_nombre(odo)) };
        match self.dernier_odo {
            Some(avant) if !vrai(s.get("paused")) => {
                let d = en_nombre(odo) - avant;
                self.dernier_odo = odo_brut;
                if d > 0.0 && d < MAX_TICK_KM { self.compter_km(&s, d, kmh, t); }
            }
            _ => self.dernier_odo = odo_brut,
        }

        self.force_g(&s);
        self.tracer(&s);
        self.carburant(&s, kmh, now);
    }

    fn compter_km(&mut self, s: &Value, d: f64, kmh: f64, t: Instant) {
        // Car : les km en service (passagers à bord) comptent comme « chargés ».
        let en_car = self.courante.as_ref().and_then(|c| c.get("missionType")) == Some(&json!("bus")) && vrai(s.get("busJob"));
        let k = if (vrai(s.get("job")) && vrai(s.get("trailerConnected"))) || en_car { "loaded" } else { "empty" };
        if let Some(Value::Object(tot)) = self.donnees.get_mut("totals") { ajouter(tot, k, d); }
        self.session[usize::from(k == "empty")] += d;
        let jour = self.aujourdhui();
        if let Some(Value::Object(jours)) = self.donnees.get_mut("days") {
            let j = jours.entry(jour).or_insert_with(|| json!({ "loaded": 0, "empty": 0 }));
            if !vrai(Some(j)) { *j = json!({ "loaded": 0, "empty": 0 }); }
            if let Some(o) = j.as_object_mut() { ajouter(o, k, d); }
        }
        let limite = self.seuils(self.live.as_ref(), self.connecte(t)).0;
        if let Some(c) = self.courante.as_mut() {
            ajouter(c, k, d);
            if limite.is_some_and(|l| kmh > en_nombre(Some(&l))) { ajouter(c, "over", d); }
            let max = crate::js::max_js(en_nombre(c.get("maxSpeed")), kmh);
            c.insert("maxSpeed".into(), nombre(max));
        } else if let Some(Value::Object(tot)) = self.donnees.get_mut("totals") {
            ajouter(tot, "real", d); // hors mission : roulage normal
        }
        self.sale = true;
    }

    /// Minuteries de la version classique : fin de mission différée (2 s ou 60 s) et sauvegarde toutes les 10 s.
    pub fn tic(&mut self, t: Instant) {
        if self.fin_en_attente.is_some_and(|f| t >= f) {
            self.fin_en_attente = None;
            let en_jeu = self.live.as_ref().is_some_and(|l| vrai(l.get("job")) || vrai(l.get("busJob")));
            if self.courante.is_some() && !en_jeu && mission_car_job(self.car_job.as_ref()).is_none() { self.finir("terminée", None, false, t); }
        }
        if self.derniere_sauvegarde.is_none_or(|d| t.duration_since(d) >= SAUVEGARDE) {
            self.derniere_sauvegarde = Some(t);
            self.sauver();
        }
    }

    /// `save()` : seulement si quelque chose a changé ; jamais si donnees.json n'a pas pu être mis de côté (G5).
    pub(crate) fn sauver(&mut self) {
        let Some(d) = self.dossier.clone() else { return };
        if !self.sale { return; }
        if !self.ecriture_permise { self.erreur_sauvegarde = Some("donnees.json illisible : écriture bloquée pour ne pas l'écraser".into()); return; }
        match historique::sauver(&d, &self.donnees) {
            Ok(()) => { self.sale = false; self.erreur_sauvegarde = None; }
            Err(e) => self.erreur_sauvegarde = Some(format!("Sauvegarde impossible : {e}")),
        }
    }

    /// `stop()` : la mission en cours est notée « interrompue » (sans évènement), puis sauvegarde finale.
    pub fn arreter(&mut self, t: Instant) {
        if self.arrete { return; }
        self.arrete = true;
        self.finir("interrompue", None, true, t);
        self.sauver();
    }
}
