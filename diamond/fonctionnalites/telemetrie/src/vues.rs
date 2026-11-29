//! Ce que l'interface lit : `snapshot()`, `journal()`, `map.history()` et `telemetryCapabilities()`
//! (handler `telemetry:capabilities` de main.js), à l'identique de la version classique.
use crate::coach::{decrire, est_car, liste_champs};
use crate::etat::{Etat, Point};
use crate::js::{cles_valeur, en_nombre, fini, lire, nombre, vrai};
use crate::mission::{cle_camion, mission_bus, mission_jeu, nom_vehicule};
use serde_json::{json, Map, Value};
use std::time::Instant;

fn sans_trace(j: &Value) -> Value {
    match j {
        Value::Object(o) if vrai(o.get("path")) => { let mut c = o.clone(); c.shift_remove("path"); Value::Object(c) }
        _ => j.clone(),
    }
}
fn points(l: &[Option<Point>]) -> Value {
    Value::Array(l.iter().map(|p| p.map_or(Value::Null, |[x, z, c]| json!([nombre(x), nombre(z), nombre(c)]))).collect())
}
fn copier(depuis: &Map<String, Value>, vers: &mut Map<String, Value>, cles: &[&str]) {
    for k in cles { if let Some(v) = depuis.get(*k) { vers.insert((*k).into(), v.clone()); } }
}

impl Etat {
    /// `vehicleType(live, connected)`
    pub(crate) fn type_vehicule(&self, live: Option<&Value>, connecte: bool) -> Value {
        let enregistre = self.reglages.get("vehicleType").cloned().unwrap_or(Value::Null);
        let Some(l) = live.filter(|_| connecte) else { return enregistre };
        // Car reconnu dès qu'on monte à bord (modèle du véhicule), avec ou sans service en cours.
        if vrai(l.get("busJob")) || self.est_car_live(Some(l)) { return json!("car"); }
        json!(if enregistre == json!("car") { "car" } else { "camion" })
    }

    /// `isCoach(live)`
    pub(crate) fn est_car_live(&self, live: Option<&Value>) -> bool {
        live.is_some_and(|l| est_car(l.get("truck"), &self.cars_connus()))
    }

    /// `thresholds()` : (limite, pourcentage) tels qu'enregistrés dans les réglages (`None` = absent).
    pub(crate) fn seuils(&self, live: Option<&Value>, connecte: bool) -> (Option<Value>, Option<Value>) {
        let cle = if self.type_vehicule(live, connecte) == json!("car") { "limitCar" } else { "limitTruck" };
        (self.reglages.get(cle).cloned(), self.reglages.get("racePct").cloned())
    }

    pub fn snapshot(&self, t: Instant) -> Value {
        let connecte = self.connecte(t);
        let s = if connecte { self.live.as_ref() } else { None };
        let type_v = self.type_vehicule(s, connecte);
        let (limite, pct) = self.seuils(s, connecte);
        let mut seuils = Map::new();
        if let Some(l) = limite { seuils.insert("limit".into(), l); }
        if let Some(p) = &pct { seuils.insert("pct".into(), p.clone()); }
        let job = self.courante.as_ref().map(|c| {
            let dist = en_nombre(c.get("loaded")) + en_nombre(c.get("empty"));
            let over = if dist > 0.0 { en_nombre(c.get("over")) / dist * 100.0 } else { 0.0 };
            let mut j = c.clone();
            j.shift_remove("key");
            j.shift_remove("path");
            j.insert("distance".into(), nombre(dist));
            j.insert("overPct".into(), nombre(over));
            let course = pct.as_ref().is_some_and(|p| over > en_nombre(Some(p)));
            j.insert("mode".into(), json!(if course { "course" } else { "réel" }));
            Value::Object(j)
        });
        // Mission telle que le jeu la décrit ; « tracked » seulement si l'appli suit bien cette même mission.
        let mut mission = mission_jeu(s);
        if let (Some(Value::Object(m)), Some(_), Some(l)) = (mission.as_mut(), &job, s) {
            let cle = mission_bus(l.get("busJob")).and_then(|b| b.get("key").and_then(Value::as_str).map(String::from))
                .or_else(|| vrai(l.get("job")).then(|| cle_camion(l.get("job"))));
            let courante = self.courante.as_ref().and_then(|c| c.get("key")).and_then(Value::as_str);
            m.insert("tracked".into(), json!(cle.is_some() && courante == cle.as_deref()));
        }
        let echelle = s.and_then(|l| l.get("localScale")).filter(|v| en_nombre(Some(v)) > 0.0).map(|v| en_nombre(Some(v)));
        // Secondes de l'horloge du jeu estimées entre deux minutes (le jeu n'envoie que les minutes)
        let secondes = match (s, echelle, self.horloge_a) {
            (Some(l), Some(e), Some(a)) if !vrai(l.get("paused")) => Some((t.duration_since(a).as_millis() as f64 / 1000.0 * e).floor().min(59.0)),
            _ => None,
        };
        let coach = match s {
            Some(l) if type_v == json!("car") => {
                let km = self.odo_montee.zip(fini(l.get("odometer"))).map(|(m, o)| (o - m).max(0.0));
                decrire(l, job.as_ref(), secondes, km)
            }
            _ => Value::Null,
        };
        let aujourdhui = self.donnees.get("days").and_then(|d| d.get(self.aujourdhui())).filter(|j| vrai(Some(j))).cloned()
            .unwrap_or_else(|| json!({ "loaded": 0, "empty": 0 }));
        let jobs = self.donnees.get("jobs").and_then(Value::as_array).map(|l| l.iter().take(50).map(sans_trace).collect()).unwrap_or_default();
        json!({
            "connected": connecte, "socketError": self.erreur_socket,
            "live": s, "job": job, "mission": mission, "clockSeconds": secondes.map(nombre), "thresholds": seuils,
            "vehicleType": type_v, "coach": coach, "gforce": s.and(self.g).map(|[lat, lon, total]| json!({ "lat": nombre(lat), "lon": nombre(lon), "total": nombre(total) })),
            "session": { "loaded": nombre(self.session[0]), "empty": nombre(self.session[1]), "start": self.session_debut },
            "totals": self.donnees.get("totals"), "today": aujourdhui, "jobs": Value::Array(jobs),
            "lastEvent": self.dernier_evenement,
        })
    }

    /// Journal complet pour la Feuille de route : lecture seule, copie sans les tracés GPS.
    pub fn journal(&self) -> Value {
        let jobs: Vec<Value> = self.donnees.get("jobs").and_then(Value::as_array)
            .map(|l| l.iter().take(300).map(|j| match j { Value::Object(o) => { let mut c = o.clone(); c.shift_remove("path"); Value::Object(c) } _ => j.clone() }).collect())
            .unwrap_or_default();
        json!({ "days": self.donnees.get("days").cloned().unwrap_or_else(|| json!({})), "jobs": jobs })
    }

    /// `mapHistory` : tracé de la session et des 40 dernières missions, pour la carte.
    pub fn map_history(&self, t: Instant) -> Value {
        let current = self.courante.as_ref().map(|c| {
            let mut o = Map::new();
            o.insert("path".into(), points(&self.chemin));
            copier(c, &mut o, &["from", "to", "toId", "fromId", "game"]);
            Value::Object(o)
        });
        let jobs: Vec<Value> = self.donnees.get("jobs").and_then(Value::as_array).map(|l| l.iter()
            .filter(|j| j.get("path").and_then(Value::as_array).is_some_and(|p| p.len() > 1)).take(40)
            .map(|j| { let mut o = Map::new(); copier(j.as_object().unwrap(), &mut o, &["from", "to", "game", "status", "ended", "distance", "mode", "path"]); Value::Object(o) })
            .collect()).unwrap_or_default();
        let live = if self.connecte(t) { self.live.clone() } else { None };
        json!({ "game": self.jeu_trace, "trail": points(&self.trace), "current": current, "jobs": jobs, "live": live })
    }

    /// `telemetryCapabilities()` : diagnostic de ce que le plugin envoie vraiment (handler de main.js).
    pub fn capacites(&self, t: Instant) -> Value {
        let sn = self.snapshot(t);
        let l = sn.get("live").filter(|l| !l.is_null());
        let truck = lire(l, "truck").filter(|v| vrai(Some(v)));
        let bus = lire(l, "busJob").filter(|v| vrai(Some(v)));
        let mut o = Map::new();
        o.insert("connected".into(), sn["connected"].clone());
        match l { None => { o.insert("plugin".into(), Value::Null); } Some(l) => if let Some(p) = l.get("plugin") { o.insert("plugin".into(), p.clone()); } }
        o.insert("localScale".into(), json!(l.is_some_and(|l| en_nombre(l.get("localScale")) > 0.0)));
        o.insert("busJob".into(), json!(bus.is_some()));
        o.insert("busFields".into(), json!(if bus.is_some() { cles_valeur(bus) } else { Vec::new() }));
        o.insert("busFieldsDocumented".into(), json!(false));
        // Diagnostic car : ce que le jeu envoie vraiment (le SDK ne documente pas encore bus_job).
        o.insert("vehicleType".into(), sn["vehicleType"].clone());
        o.insert("coachVehicle".into(), json!(self.est_car_live(l)));
        o.insert("vehicleId".into(), lire(truck, "id").filter(|v| vrai(Some(v))).cloned().unwrap_or(Value::Null));
        o.insert("vehicleName".into(), json!(if truck.is_some() { nom_vehicule(truck) } else { String::new() }));
        o.insert("busJobFields".into(), liste_champs(lire(l, "busJob")));
        o.insert("truckFields".into(), liste_champs(truck));
        o.insert("otherConfigs".into(), json!(crate::js::cles_js(&self.configs)));
        o.insert("mandatoryBreak".into(), json!(l.is_some_and(|l| l.get("mandatoryBreak").is_some())));
        o.insert("coach".into(), sn["coach"].clone());
        Value::Object(o)
    }
}
