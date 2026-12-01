//! Suivi de la mission en cours : évènements du jeu, dépenses, feuille de route, fin de mission,
//! force G et tracé pour la carte (`onGameplay`, `recordExpense`, `finishJob`, `trackG`, `recordTrail`).
use crate::etat::{Etat, Evenement, Point};
use crate::js::{ajouter, arrondi, en_nombre, fini, hypot_js, lire, nombre, texte, vrai};
use crate::mission::{cle_jeu, nom_vehicule, sous_echantillon, JOB_PATH_MAX};
use serde_json::{json, Map, Value};
use std::time::Instant;

const TRAIL_STEP: f64 = 150.0;
const JOB_STEP: f64 = 400.0;
const TRAIL_JUMP: f64 = 3000.0;
const TRAIL_MAX: usize = 20_000;
// Force G : lissage (le plugin envoie ~10 valeurs/s) et seuils d'à-coup ressentis par les passagers
const G: f64 = 9.81;
const G_SMOOTH: f64 = 0.35;
const JOLT_ON: f64 = 0.3;
const JOLT_OFF: f64 = 0.18;

fn point_en_json(p: &Option<Point>) -> Value { p.map_or(Value::Null, |[x, z, c]| json!([nombre(x), nombre(z), nombre(c)])) }

impl Etat {
    /// `onGameplay` : évènement de jeu (livraison, annulation, amende, péage, ferry, train).
    pub(crate) fn sur_evenement(&mut self, e: &Value, t: Instant) {
        let mut ev = Map::new();
        if let Some(id) = e.get("id") { ev.insert("id".into(), id.clone()); }
        ev.insert("at".into(), json!(self.ms()));
        if let Some(d) = e.get("data") { ev.insert("data".into(), d.clone()); }
        self.dernier_evenement = Some(Value::Object(ev));
        let data = e.get("data");
        let attr = |k: &str| if vrai(data) { lire(data, k) } else { None };
        match e.get("id").and_then(Value::as_str).unwrap_or("") {
            "job.delivered" | "car_job.delivered" | "bus_job.completed" => self.finir("livrée", data, false, t),
            "job.cancelled" | "car_job.cancelled" | "bus_job.cancelled" => {
                self.depense("annulation", attr("cancel.penalty"), &[]);
                self.finir("annulée", data, false, t);
            }
            "player.fined" => {
                let montant = attr("fine.amount");
                if let Some(Value::Object(tot)) = self.donnees.get_mut("totals") {
                    ajouter(tot, "fines", 1.0);
                    ajouter(tot, "finesAmount", fini(montant).unwrap_or(0.0));
                }
                let infraction = attr("fine.offence").and_then(Value::as_str).map(|s| json!(s));
                // Position du camion au moment de l'amende (le jeu ne donne pas le pays) : l'appli en déduit la
                // ville la plus proche (Dépenses « rentabilité »)
                let pos = |k: &str| self.live.as_ref().and_then(|l| fini(l.get(k))).map(|n| json!((n * 10.0).round() / 10.0));
                let (x, z) = (pos("x"), pos("z"));
                self.depense("amende", montant, &[("offence", infraction), ("x", x), ("z", z)]);
                self.sale = true;
            }
            "player.tollgate.paid" => self.depense("péage", attr("pay.amount"), &[]),
            id @ ("player.use.ferry" | "player.use.train") => {
                // Trajet du ferry / train : noms de départ et d'arrivée donnés par le jeu (source.name, target.name)
                let nom = |k: &str| texte(lire(data, k)).map(Value::String);
                let genre = if id == "player.use.ferry" { "ferry" } else { "train" };
                self.depense(genre, lire(data, "pay.amount"), &[("from", nom("source.name")), ("to", nom("target.name"))]);
            }
            _ => {}
        }
        if let Some(ev) = self.dernier_evenement.clone() { self.emettre(Evenement::Jeu(ev)); }
    }

    /// `moneyFor` : argent par jeu (ETS2 en €, ATS en $) ; les deux devises ne sont jamais mélangées.
    fn argent_pour(&mut self, jeu: Option<&str>) -> Option<&mut Map<String, Value>> {
        let courant = self.courante.as_ref().and_then(|c| c.get("game")).filter(|g| vrai(Some(g))).map(crate::js::chaine);
        let g = jeu.map(String::from).or(courant).unwrap_or_else(|| cle_jeu(self.live.as_ref().and_then(|l| l.get("game"))).to_string());
        let Some(Value::Object(tot)) = self.donnees.get_mut("totals") else { return None };
        let argent = tot.entry("money").or_insert_with(|| json!({}));
        if !argent.is_object() { *argent = json!({}); }
        let par_jeu = argent.as_object_mut()?.entry(g).or_insert_with(|| json!({ "revenue": 0, "expenses": 0 }));
        if !vrai(Some(par_jeu)) { *par_jeu = json!({ "revenue": 0, "expenses": 0 }); }
        par_jeu.as_object_mut()
    }

    /// `recordExpense` : dépense reçue du jeu. Hors mission, elle compte dans les totaux seulement.
    pub(crate) fn depense(&mut self, genre: &str, montant: Option<&Value>, extra: &[(&str, Option<Value>)]) {
        let Some(m) = fini(montant).filter(|m| *m > 0.0) else { return };
        if let Some(Value::Object(tot)) = self.donnees.get_mut("totals") {
            let avant = if vrai(tot.get("expenses")) { en_nombre(tot.get("expenses")) } else { 0.0 };
            tot.insert("expenses".into(), nombre(avant + m));
        }
        if let Some(a) = self.argent_pour(None) { ajouter(a, "expenses", m); }
        self.sale = true;
        let at = self.ms();
        if let Some(c) = self.courante.as_mut() {
            ajouter(c, "expenses", m);
            let mut item = Map::new();
            item.insert("type".into(), json!(genre));
            item.insert("amount".into(), nombre(m));
            item.insert("at".into(), json!(at));
            for (k, v) in extra { if let Some(v) = v { item.insert((*k).into(), v.clone()); } }
            if let Some(Value::Array(l)) = c.get_mut("expenseItems") { l.push(Value::Object(item)); }
        }
    }

    /// `markStop` : point de passage dans la feuille de route de la mission en cours.
    pub(crate) fn marquer_arret(&mut self, genre: &str, nom: Option<&Value>, societe: Option<&Value>) {
        let at = self.ms();
        let Some(c) = self.courante.as_mut() else { return };
        let km = en_nombre(c.get("loaded")) + en_nombre(c.get("empty"));
        let ou_null = |v: Option<&Value>| crate::js::ou(v, Value::Null);
        let arret = json!({ "kind": genre, "name": ou_null(nom), "company": ou_null(societe), "at": at, "km": nombre(km) });
        match c.get_mut("stops") {
            Some(Value::Array(l)) => l.push(arret),
            _ => { c.insert("stops".into(), json!([arret])); }
        }
        self.sale = true;
    }

    /// `finishJob` : fin de la mission en cours, enregistrée en tête de l'historique (300 au plus).
    pub(crate) fn finir(&mut self, statut: &str, info: Option<&Value>, silencieux: bool, t: Instant) {
        if self.courante.is_none() { return; }
        let abandon = statut == "annulée" || statut == "interrompue";
        let c = self.courante.as_ref().unwrap();
        let (to, to_company) = (c.get("to").cloned(), c.get("toCompany").cloned());
        if !abandon { self.marquer_arret("arrivée", to.as_ref(), to_company.as_ref()); }
        else {
            let car = c.get("missionType") == Some(&json!("bus"));
            let lieu = if car { c.get("nextStop").cloned() } else { to };
            self.marquer_arret("abandon", lieu.as_ref(), None);
        }
        self.fin_en_attente = None;
        let mut j = self.courante.take().unwrap();
        let chemin = std::mem::take(&mut self.chemin);
        // Évite de recompter la même mission si le jeu la renvoie juste après la livraison
        self.cle_terminee = j.get("key").and_then(Value::as_str).map(String::from);
        let dist = en_nombre(j.get("loaded")) + en_nombre(j.get("empty"));
        let over_pct = if dist > 0.0 { en_nombre(j.get("over")) / dist * 100.0 } else { 0.0 };
        let pct = self.seuils(self.live.as_ref(), self.connecte(t)).1;
        let course = pct.is_some_and(|p| over_pct > en_nombre(Some(&p)));
        let info_vraie = vrai(info);
        let champ = |k: &str| if info_vraie { lire(info, k).filter(|v| !v.is_null()) } else { None };
        if let Some(Value::Object(tot)) = self.donnees.get_mut("totals") {
            ajouter(tot, if course { "race" } else { "real" }, dist);
            if statut == "annulée" { ajouter(tot, "cancelled", 1.0); }
        }
        if statut == "livrée" {
            let rev = [if info_vraie { lire(info, "revenue") } else { None }, j.get("income")].into_iter().find(|v| vrai(*v)).flatten();
            let rev = rev.map_or(0.0, |v| en_nombre(Some(v)));
            if let Some(Value::Object(tot)) = self.donnees.get_mut("totals") { ajouter(tot, "deliveries", 1.0); ajouter(tot, "revenue", rev); }
            let jeu = j.get("game").filter(|g| vrai(Some(g))).map(crate::js::chaine);
            if let Some(a) = self.argent_pour(jeu.as_deref()) { ajouter(a, "revenue", rev); }
        }
        j.shift_remove("key");
        let chemin = sous_echantillon(&chemin, JOB_PATH_MAX);
        j.insert("path".into(), Value::Array(chemin.iter().map(point_en_json).collect()));
        j.insert("status".into(), json!(statut));
        j.insert("ended".into(), json!(self.ms()));
        j.insert("distance".into(), nombre(dist));
        j.insert("overPct".into(), nombre(over_pct));
        j.insert("mode".into(), json!(if course { "course" } else { "réel" }));
        let revenu = champ("revenue").cloned().unwrap_or_else(|| if statut == "livrée" { j.get("income").cloned().unwrap_or(Value::Null) } else { json!(0) });
        // `undefined` en JavaScript : la clé n'est pas écrite.
        let absent = statut == "livrée" && champ("revenue").is_none() && !j.contains_key("income");
        if absent { j.shift_remove("revenue"); } else { j.insert("revenue".into(), revenu); }
        let degats = match champ("cargo.damage") {
            Some(v) => Some(v.clone()),
            None => match &self.live { Some(l) => l.get("cargoDamage").cloned(), None => Some(json!(0)) },
        };
        match degats { Some(v) => { j.insert("damage".into(), v); } None => { j.shift_remove("damage"); } }
        j.insert("gameDistance".into(), champ("distance.km").cloned().unwrap_or(Value::Null));
        for k in ["fuelUsed", "fuelAdded", "fuelStops", "expenses", "expenseItems"] {
            let v = j.get(k).cloned();
            match v { Some(v) => { j.insert(k.into(), v); } None => { j.shift_remove(k); } }
        }
        j.insert("abandoned".into(), json!(abandon));
        let arrets = j.get("stops").cloned().unwrap_or_else(|| json!([]));
        j.insert("stops".into(), arrets);
        let entree = Value::Object(j);
        if let Some(Value::Array(l)) = self.donnees.get_mut("jobs") { l.insert(0, entree.clone()); l.truncate(300); }
        self.sale = true;
        self.sauver();
        if !silencieux { self.emettre(Evenement::Mission(entree)); }
    }

    /// `trackG` : force G horizontale lissée, pic et à-coups par mission.
    pub(crate) fn force_g(&mut self, s: &Value) {
        let a: Option<Vec<f64>> = s.get("accel").and_then(Value::as_array).filter(|a| a.len() == 3).and_then(|a| a.iter().map(|v| fini(Some(v))).collect());
        let Some(a) = a else { self.g = None; return };
        if vrai(s.get("paused")) { return; }
        let (lat, lon) = (a[0] / G, -a[2] / G); // z pointe vers l'arrière du véhicule
        let (plat, plon) = self.g.map_or((lat, lon), |p| (p[0], p[1]));
        let (slat, slon) = (plat + (lat - plat) * G_SMOOTH, plon + (lon - plon) * G_SMOOTH);
        let total = hypot_js(slat, slon);
        self.g = Some([slat, slon, total]);
        let arme = self.jolt_arme;
        let Some(j) = self.courante.as_mut() else { return };
        if en_nombre(s.get("speed")).abs() < 0.5 { return; } // à l'arrêt : secousses de stationnement ignorées
        let avant = en_nombre(j.get("gMax"));
        j.insert("gMax".into(), nombre(if avant.is_nan() || avant == 0.0 { 0f64.max(total) } else { crate::js::max_js(avant, total) }));
        if arme && total >= JOLT_ON {
            let n = en_nombre(j.get("jolts"));
            j.insert("jolts".into(), nombre(if n.is_nan() || n == 0.0 { 1.0 } else { n + 1.0 }));
            self.jolt_arme = false;
            self.sale = true;
        } else if !arme && total < JOLT_OFF { self.jolt_arme = true; }
    }

    /// Les niveaux reçus du jeu donnent le volume, mais pas le prix du plein.
    pub(crate) fn carburant(&mut self, s: &Value, kmh: f64, now: u64) {
        let fuel = fini(s.get("fuel")).filter(|f| *f >= 0.0);
        let camion = if vrai(s.get("truck")) { nom_vehicule(s.get("truck")) } else { String::new() };
        let jeu = cle_jeu(s.get("game"));
        if let (Some(f), Some(avant)) = (fuel, self.dernier_carburant) {
            if self.dernier_camion.as_deref() == Some(camion.as_str()) && self.dernier_jeu_carburant == Some(jeu) {
                let delta = f - avant;
                if delta < 0.0 && -delta < 5.0 {
                    if let Some(Value::Object(tot)) = self.donnees.get_mut("totals") { ajouter(tot, "fuelUsed", -delta); }
                    if let Some(c) = self.courante.as_mut() { ajouter(c, "fuelUsed", -delta); }
                    self.sale = true;
                } else if delta > 0.05 && !vrai(s.get("paused")) && kmh < 5.0 {
                    if let Some(Value::Object(tot)) = self.donnees.get_mut("totals") { ajouter(tot, "fuelAdded", delta); }
                    if let Some(c) = self.courante.as_mut() {
                        ajouter(c, "fuelAdded", delta);
                        if let Some(Value::Array(arrets)) = c.get_mut("fuelStops") {
                            match arrets.last_mut().and_then(Value::as_object_mut) {
                                Some(a) if (now as f64) - en_nombre(a.get("at")) < 120_000.0 => { ajouter(a, "liters", delta); a.insert("at".into(), json!(now)); }
                                _ => arrets.push(json!({ "at": now, "liters": nombre(delta) })),
                            }
                        }
                    }
                    self.sale = true;
                }
            }
        }
        self.dernier_carburant = fuel;
        self.dernier_camion = Some(camion);
        self.dernier_jeu_carburant = Some(jeu);
    }

    /// `recordTrail` : tracé pour la carte (position monde x / z, en mètres).
    pub(crate) fn tracer(&mut self, s: &Value) {
        let (Some(x), Some(z)) = (fini(s.get("x")), fini(s.get("z"))) else { return };
        if vrai(s.get("paused")) { return; }
        let g = cle_jeu(s.get("game"));
        if self.jeu_trace != Some(g) { self.trace.clear(); self.jeu_trace = Some(g); }
        let charge = if (vrai(s.get("job")) && vrai(s.get("trailerConnected"))) || vrai(s.get("busJob")) { 1.0 } else { 0.0 };
        let ajout = |liste: &mut Vec<Option<Point>>, pas: f64| {
            let p = [arrondi(x), arrondi(z), charge];
            let Some(Some(fin)) = liste.last().copied() else { liste.push(Some(p)); return }; // vide, ou juste après une coupure
            let d = hypot_js(x - fin[0], z - fin[1]);
            if d > TRAIL_JUMP { liste.push(None); liste.push(Some(p)); } // saut : on coupe le trait
            else if d >= pas || fin[2] != charge { liste.push(Some(p)); }
        };
        ajout(&mut self.trace, TRAIL_STEP);
        if self.trace.len() > TRAIL_MAX { let n = self.trace.len() - TRAIL_MAX; self.trace.drain(..n); }
        let meme_jeu = self.courante.as_ref().is_some_and(|c| c.get("game") == Some(&json!(g)));
        if meme_jeu { ajout(&mut self.chemin, JOB_STEP); }
    }
}
