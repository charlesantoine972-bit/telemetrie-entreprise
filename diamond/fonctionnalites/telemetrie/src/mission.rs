//! Missions : celle que l'appli suit (camion, car, car_job) et celle que le jeu décrit en ce moment
//! (`gameMission`), comme `src/telemetry.js`. Aucun nom ni calcul inventé.
use crate::coach::lire_service;
use crate::js::{self, fini, gabarit, gabarit_ou_vide, lire, nombre, ou, ou_null, ou_null_f, texte, vrai};
use serde_json::{json, Map, Value};

pub const JOB_PATH_MAX: usize = 300;

/// `gameKey` : « ats » ou « ets2 ».
pub fn cle_jeu(g: Option<&Value>) -> &'static str {
    if g.and_then(Value::as_str) == Some("ats") { "ats" } else { "ets2" }
}

/// `${brand || ''} ${name || ''}`.trim()
pub fn nom_vehicule(truck: Option<&Value>) -> String {
    format!("{} {}", gabarit_ou_vide(lire(truck, "brand")), gabarit_ou_vide(lire(truck, "name"))).trim().to_string()
}

fn objet(paires: Vec<(&str, Value)>) -> Map<String, Value> {
    paires.into_iter().map(|(k, v)| (k.to_string(), v)).collect()
}
/// Comme `{ cle: valeur }` en JavaScript : une valeur `undefined` ne crée pas la clé.
fn mettre(o: &mut Map<String, Value>, cle: &str, v: Option<&Value>) {
    if let Some(v) = v { o.insert(cle.into(), v.clone()); }
}

/// Convoi exceptionnel : attribut « is.special.job » du SDK (transport spécial).
pub fn special(j: Option<&Value>) -> bool { lire(j, "is.special.job") == Some(&Value::Bool(true)) }

/// Clé d'une livraison camion : `${source.city}|${destination.city}|${cargo}|${income}`.
pub fn cle_camion(job: Option<&Value>) -> String {
    ["source.city", "destination.city", "cargo", "income"].map(|k| gabarit(lire(job, k))).join("|")
}

/// `busMission` : mission car suivie par l'appli.
pub fn mission_bus(attrs: Option<&Value>) -> Option<Map<String, Value>> {
    let b = lire_service(attrs)?;
    let texte_ou = |a: &Option<String>, b: &Option<String>| a.clone().or_else(|| b.clone()).unwrap_or_default();
    let revenu = if b.income != 0.0 { js::nombre_en_texte(b.income) } else { String::new() };
    let cle = match &b.id {
        Some(id) => format!("bus|{id}"),
        None => format!("bus|{}", [b.market.clone().unwrap_or_default(), texte_ou(&b.from_id, &b.from), texte_ou(&b.to_id, &b.to), revenu].join("|")),
    };
    Some(objet(vec![
        ("key", Value::String(cle)), ("missionType", json!("bus")), ("busMarket", json!(b.market.clone().unwrap_or_default())),
        ("stageCount", nombre(b.stage_count)), ("stageCurrent", nombre(b.stage_current)),
        ("from", ou_null(b.from)), ("to", ou_null(b.to)), ("nextStop", ou_null(b.next_stop)),
        ("fromId", ou_null(b.from_id)), ("toId", ou_null(b.to_id)),
        ("lineNumber", ou_null(b.line_number)), ("lineName", ou_null(b.line_name)),
        ("income", nombre(b.income)), ("planned", nombre(b.planned)),
    ]))
}

/// Livraison camion suivie par l'appli (configuration « job »).
pub fn mission_camion(job: Option<&Value>) -> Map<String, Value> {
    let mut o = objet(vec![("key", Value::String(cle_camion(job))), ("missionType", json!("truck"))]);
    for (cle, attr) in [("from", "source.city"), ("fromCompany", "source.company"), ("to", "destination.city"), ("toCompany", "destination.company"), ("cargo", "cargo")] {
        mettre(&mut o, cle, lire(job, attr));
    }
    o.insert("mass".into(), ou(lire(job, "cargo.mass"), json!(0)));
    o.insert("income".into(), ou(lire(job, "income"), json!(0)));
    o.insert("planned".into(), ou(lire(job, "planned_distance.km"), json!(0)));
    o.insert("units".into(), ou_null_f(fini(lire(job, "cargo.unit.count"))));
    o.insert("market".into(), ou_null(texte(lire(job, "job.market"))));
    o.insert("special".into(), Value::Bool(special(job)));
    o.insert("fromId".into(), ou(lire(job, "source.city.id"), Value::Null));
    o.insert("toId".into(), ou(lire(job, "destination.city.id"), Value::Null));
    o
}

/// Mission « car_job » (ATS) transmise par le plugin dans un message « config ».
pub fn mission_car_job(c: Option<&Value>) -> Option<Map<String, Value>> {
    match c { Some(Value::Object(o)) if !o.is_empty() => {}, Some(Value::Array(a)) if !a.is_empty() => {}, _ => return None }
    let cle = format!("car_job|{}", ["source.city", "destination.city", "cargo", "income"].map(|k| gabarit_ou_vide(lire(c, k))).join("|"));
    let t = |k: &str| ou_null(texte(lire(c, k)));
    Some(objet(vec![
        ("key", Value::String(cle)), ("missionType", json!("car_job")),
        ("from", t("source.city")), ("fromCompany", t("source.company")), ("to", t("destination.city")), ("toCompany", t("destination.company")),
        ("cargo", t("cargo")), ("units", ou_null_f(fini(lire(c, "cargo.unit.count")))), ("income", ou_null_f(fini(lire(c, "income")))),
        ("planned", nombre(fini(lire(c, "planned_distance.km")).filter(|p| *p != 0.0).unwrap_or(0.0))),
        ("market", t("car_job.market")), ("fromId", t("source.city.id")), ("toId", t("destination.city.id")),
    ]))
}

/// `gameMission` : mission livrée par le jeu, telle quelle.
pub fn mission_jeu(s: Option<&Value>) -> Option<Value> {
    let s = s.filter(|s| vrai(Some(s)))?;
    let nav_km = fini(s.get("navDistance")).filter(|d| *d > 0.0).map(|d| d / 1000.0);
    let nav_min = fini(s.get("navTime")).filter(|d| *d > 0.0).map(|d| d / 60.0);
    if vrai(s.get("job")) {
        let j = s.get("job");
        let planned = fini(lire(j, "planned_distance.km"));
        let deadline = fini(lire(j, "delivery.time"));
        let attr = match lire(j, "cargo.loaded") { Some(Value::Bool(b)) => Some(*b), _ => lire(j, "is.cargo.loaded").and_then(Value::as_bool) };
        let loaded = attr.unwrap_or_else(|| vrai(s.get("trailerConnected")));
        let t = |k: &str| ou_null(texte(lire(j, k)));
        let n = |k: &str| ou_null_f(fini(lire(j, k)));
        let progress = match (planned, nav_km) { (Some(p), Some(k)) if p > 0.0 => Some((1.0 - k / p).clamp(0.0, 1.0)), _ => None };
        let time_left = deadline.zip(fini(s.get("gameTime"))).map(|(d, g)| d - g);
        return Some(json!({
            "type": "truck", "from": t("source.city"), "fromCompany": t("source.company"),
            "to": t("destination.city"), "toCompany": t("destination.company"),
            "cargo": t("cargo"), "mass": n("cargo.mass"), "units": n("cargo.unit.count"),
            "income": n("income"), "market": t("job.market"), "special": special(j),
            "planned": ou_null_f(planned), "remainingKm": ou_null_f(nav_km), "remainingMin": ou_null_f(nav_min),
            // Avancement d'après le jeu : distance prévue de la mission et distance GPS restante.
            "progress": ou_null_f(progress),
            "deadline": ou_null_f(deadline), "timeLeft": ou_null_f(time_left),
            "loaded": loaded, "cargoDamage": ou_null_f(fini(s.get("cargoDamage"))),
        }));
    }
    let b = lire_service(s.get("busJob"))?;
    let non_nul = |x: f64| if x != 0.0 { nombre(x) } else { Value::Null };
    Some(json!({
        "type": "bus", "from": ou_null(b.from), "to": ou_null(b.to), "nextStop": ou_null(b.next_stop),
        "lineNumber": ou_null(b.line_number), "lineName": ou_null(b.line_name),
        "stageCount": nombre(b.stage_count), "stageCurrent": nombre(b.stage_current), "income": non_nul(b.income),
        "planned": non_nul(b.planned), "remainingKm": ou_null_f(nav_km), "remainingMin": ou_null_f(nav_min),
        "passengers": ou_null_f(b.passengers), "capacity": ou_null_f(b.capacity),
    }))
}

/// Garde au plus `max` points (les coupures `None` sont conservées) : `downsample`.
pub fn sous_echantillon<T: Clone>(pts: &[Option<T>], max: usize) -> Vec<Option<T>> {
    if pts.len() <= max { return pts.to_vec(); }
    let pas = pts.len() as f64 / max as f64;
    let (mut out, mut dernier): (Vec<Option<T>>, Option<usize>) = (Vec::new(), None);
    let mut i = 0.0;
    while i < pts.len() as f64 {
        let k = i.floor() as usize;
        match &pts[k] {
            None => if !matches!(out.last(), Some(None)) { out.push(None); dernier = None; },
            Some(p) => { out.push(Some(p.clone())); dernier = Some(k); }
        }
        i += pas;
    }
    let n = pts.len() - 1;
    if pts[n].is_some() && dernier != Some(n) { out.push(pts[n].clone()); }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    // Bêta 6 : `truckState` de tests/telemetry.test.js
    fn etat_camion(job: Value) -> Value {
        json!({ "speed": 10, "paused": false, "odometer": 100, "x": 1, "z": 1, "fuel": 300, "game": "eut2", "trailerConnected": true, "job": job })
    }

    #[test]
    fn sans_livraison_dans_le_jeu_rien_n_est_affiche() {
        assert_eq!(mission_jeu(Some(&json!({ "job": null, "busJob": null }))), None);
        let m = mission_jeu(Some(&json!({ "job": { "destination.city": "Prague" } }))).unwrap();
        assert!(m["from"].is_null());
        assert!(m["progress"].is_null());
        assert_eq!(m["to"], "Prague");
    }

    #[test]
    fn convoi_exceptionnel_et_chargement_du_sdk() {
        let m = mission_jeu(Some(&etat_camion(json!({ "source.city": "Paris", "destination.city": "Lyon", "cargo": "Transformateur", "is.special.job": true, "cargo.loaded": false })))).unwrap();
        assert_eq!(m["special"], true);
        assert_eq!(m["loaded"], false, "la valeur du jeu prime sur la remorque attelée");
        let n = mission_jeu(Some(&etat_camion(json!({ "source.city": "Paris", "destination.city": "Lyon", "cargo": "Pommes" })))).unwrap();
        assert_eq!(n["special"], false, "attribut absent : pas de convoi exceptionnel");
        assert_eq!(n["loaded"], true);
    }

    #[test]
    fn car_job_vide_ou_absent() {
        assert_eq!(mission_car_job(None), None);
        assert_eq!(mission_car_job(Some(&json!({}))), None);
        let c = mission_car_job(Some(&json!({ "source.city": "Reno", "destination.city": "Elko", "cargo": "Pick-up", "income": 3000, "car_job.market": "quick_job" }))).unwrap();
        assert_eq!(c["key"], "car_job|Reno|Elko|Pick-up|3000");
        assert_eq!(c["market"], "quick_job");
        assert_eq!(c["planned"], 0);
        assert!(c["units"].is_null());
    }

    #[test]
    fn cles_des_missions() {
        assert_eq!(cle_camion(Some(&json!({ "source.city": "Paris", "cargo": "Colis", "income": 1000 }))), "Paris|undefined|Colis|1000");
        let b = mission_bus(Some(&json!({ "destination_stop.name": { "0": "A" }, "source_stop.name": { "0": "B" }, "income": 12 }))).unwrap();
        assert_eq!(b["key"], "bus||B|A|12");
        let m = mission_camion(Some(&json!({ "source.city": "Paris", "cargo.mass": 0 })));
        assert_eq!(m["mass"], 0);
        assert!(!m.contains_key("to"), "clé absente du jeu : absente de la mission");
        assert!(m["fromId"].is_null());
    }

    #[test]
    fn sous_echantillonnage() {
        let pts: Vec<Option<u32>> = (0..10).map(Some).collect();
        assert_eq!(sous_echantillon(&pts, 20), pts);
        assert_eq!(sous_echantillon(&pts, 4), vec![Some(0), Some(2), Some(5), Some(7), Some(9)]);
        let avec_coupure = vec![Some(1), None, None, Some(2), Some(3), None];
        assert_eq!(sous_echantillon(&avec_coupure, 5), vec![Some(1), None, Some(2), Some(3)]);
        let fin = vec![Some(1), Some(2), Some(3), Some(4)];
        assert_eq!(sous_echantillon(&fin, 3), vec![Some(1), Some(2), Some(3), Some(4)], "le dernier point est toujours gardé");
    }
}
