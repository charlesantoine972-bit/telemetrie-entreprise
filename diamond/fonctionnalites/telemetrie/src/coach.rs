//! Autocar (DLC Coaches d'ETS2) : portage de `src/coach.js`. Reconnaissance du véhicule et lecture
//! tolérante de la mission bus_job (le SDK n'en documente pas les attributs : rien n'est inventé).
use crate::js::{self, chaine, cles_js, cles_valeur, element, lire, nombre, ou_null, ou_null_f, texte_en_nombre};
use crate::motifs::{self as m, Motif};
use serde_json::{json, Map, Value};

/// Mission de car lue dans bus_job (champs de `parseBusJob`).
#[derive(Debug, Clone, PartialEq)]
pub struct ServiceCar {
    pub id: Option<String>,
    pub market: Option<String>,
    pub stage_count: f64,
    pub stage_current: f64,
    pub from: Option<String>,
    pub to: Option<String>,
    pub next_stop: Option<String>,
    pub from_id: Option<String>,
    pub to_id: Option<String>,
    pub line_number: Option<String>,
    pub line_name: Option<String>,
    pub passengers: Option<f64>,
    pub capacity: Option<f64>,
    pub satisfaction: Option<f64>,
    pub schedule: Option<f64>,
    pub income: f64,
    pub planned: f64,
}

/// `at(value, index)` : valeur d'un attribut indexé ({"0": …, "1": …}) ou simple.
fn at(v: &Value, index: Option<f64>) -> Option<&Value> {
    match v {
        Value::Object(o) => index.and_then(|i| o.get(&js::nombre_en_texte(i))).filter(|x| !x.is_null()),
        Value::Null => None,
        _ => if index.is_none() || index == Some(0.0) { Some(v) } else { None },
    }
}

fn last_index(v: &Value) -> f64 {
    let cles = match v { Value::Object(_) | Value::Array(_) => cles_valeur(Some(v)), _ => return 0.0 };
    cles.iter().map(|k| texte_en_nombre(k)).filter(|n| n.is_finite() && n.fract() == 0.0).fold(None, |a: Option<f64>, n| Some(a.map_or(n, |a| a.max(n)))).unwrap_or(0.0)
}

/// `pick(attrs, motifs)` : premier attribut qui correspond, motif par motif, dans l'ordre du jeu.
pub fn pick<'a>(attrs: Option<&'a Value>, motifs: &[Motif]) -> Option<(&'a String, &'a Value)> {
    let o = attrs?.as_object()?;
    let noms = cles_js(o);
    motifs.iter().find_map(|p| noms.iter().find(|n| p.accepte(n)).map(|n| (*n, &o[n.as_str()])))
}

fn num(trouve: Option<(&String, &Value)>, index: Option<f64>) -> Option<f64> {
    let v = at(trouve?.1, index)?;
    let n = match v { Value::String(s) if !s.trim().is_empty() => texte_en_nombre(s), Value::Number(n) => n.as_f64()?, _ => return None };
    n.is_finite().then_some(n)
}

fn texte_a(trouve: Option<(&String, &Value)>, index: f64) -> Option<String> {
    trouve.and_then(|(_, v)| js::texte(at(v, Some(index))))
}

/// Le véhicule conduit est-il un car ? (modèle reconnu, ou déjà vu pendant un service car)
pub fn est_car(truck: Option<&Value>, connus: &[String]) -> bool {
    let Some(Value::Object(o)) = truck else { return false };
    if let Some(id) = js::texte(o.get("id")) { if connus.contains(&id) { return true; } }
    let libelle = ["id", "brand_id", "name"].iter().filter_map(|k| o.get(*k).and_then(Value::as_str)).collect::<Vec<_>>().join(" ");
    if m::mot_de_car(&libelle.replace('.', " ")) { return true; }
    o.keys().any(|k| m::cle_de_places(k))
}

/// Lecture d'une configuration bus_job. `None` s'il n'y a pas de service car.
pub fn lire_service(attrs: Option<&Value>) -> Option<ServiceCar> {
    let o = attrs?.as_object()?;
    if o.is_empty() { return None; }
    let a = attrs;
    let dest = pick(a, m::NOM_ARRIVEE);
    let src = pick(a, m::NOM_DEPART);
    let count = num(pick(a, m::NB_ETAPES), None).or_else(|| dest.map(|d| last_index(d.1) + 1.0));
    let vrai_n = |x: Option<f64>| x.is_some_and(|f| f != 0.0 && !f.is_nan());
    if !vrai_n(count) && dest.is_none() { return None; }
    let nb = if vrai_n(count) { count.unwrap() } else { 1.0 };
    let last = (nb - 1.0).max(0.0);
    let current = num(pick(a, m::ETAPE), None).unwrap_or(0.0).min(last).max(0.0);
    let ligne_no = pick(a, m::LIGNE_NUMERO);
    let ligne_nom = pick(a, m::LIGNE_NOM);
    let a_bord = pick(a, m::A_BORD);
    let capacite = pick(a, m::CAPACITE);
    let heure = pick(a, m::HEURE_ARRET);
    let fin = pick(a, m::FIN_SERVICE);
    let satisfaction = pick(a, m::SATISFACTION);
    let texte_ligne = |t: Option<(&String, &Value)>| t.and_then(|(_, v)| js::texte(Some(&Value::String(at(v, Some(0.0)).map_or(String::new(), chaine)))));
    let id_arret = |nom: &'static str, i: f64| texte_a(o.get_key_value(nom), i);
    let non_nul = |x: Option<f64>| x.filter(|f| *f != 0.0).unwrap_or(0.0);
    Some(ServiceCar {
        id: js::texte(o.get("bus_job_id")).or_else(|| js::texte(o.get("bus_job.id"))),
        market: js::texte(o.get("bus_job.market")),
        stage_count: nb,
        stage_current: current,
        from: texte_a(src, 0.0),
        to: texte_a(dest, last),
        next_stop: texte_a(dest, current),
        from_id: id_arret("source_stop.id", 0.0),
        to_id: id_arret("destination_stop.id", last),
        line_number: texte_ligne(ligne_no),
        line_name: texte_ligne(ligne_nom),
        passengers: num(a_bord, Some(current)).or_else(|| num(a_bord, None)),
        capacity: num(capacite, None),
        satisfaction: num(satisfaction, Some(current)).or_else(|| num(satisfaction, None)),
        schedule: num(heure, Some(current)).or_else(|| num(heure, None)).or_else(|| num(fin, None)),
        income: non_nul(num(pick(a, m::REVENU), None)),
        planned: non_nul(num(pick(a, m::DISTANCE_PREVUE), None)),
    })
}

fn temperature(sources: [Option<&Value>; 3], motifs: &[Motif]) -> Option<f64> {
    sources.into_iter().find_map(|s| if js::vrai(s) { num(pick(s, motifs), None) } else { None })
}

/// Données prêtes à afficher pour le bandeau car (`describeCoach`).
pub fn decrire(live: &Value, job: Option<&Value>, clock_seconds: Option<f64>, boarded_km: Option<f64>) -> Value {
    let bus = lire_service(live.get("busJob"));
    let vide = json!({});
    let truck = if js::vrai(live.get("truck")) { &live["truck"] } else { &vide };
    let cap_vehicule = num(pick(Some(truck), m::CAPACITE_VEHICULE), None);
    let reservoir = num(pick(Some(truck), m::RESERVOIR), None);
    let (heure, nav) = (js::fini(live.get("gameTime")), js::fini(live.get("navTime")));
    let eta = match (heure, nav) {
        (Some(h), Some(n)) if n > 0.0 || js::en_nombre(live.get("navDistance")) > 0.0 => Some(h + n / 60.0),
        _ => None,
    };
    let b = bus.as_ref();
    let null_si_pas_de_bus = |f: &dyn Fn(&ServiceCar) -> Value| b.map_or(Value::Null, f);
    let sources = [live.get("busJob"), Some(live), Some(truck)];
    json!({
        "inService": b.is_some(),
        "lineNumber": null_si_pas_de_bus(&|b| ou_null(b.line_number.clone())),
        "lineName": null_si_pas_de_bus(&|b| ou_null(b.line_name.clone().or_else(|| b.to.clone()))),
        "nextStop": null_si_pas_de_bus(&|b| ou_null(b.next_stop.clone())),
        "stage": null_si_pas_de_bus(&|b| json!({ "current": nombre(b.stage_current + 1.0), "count": nombre(b.stage_count) })),
        // Avance (+) ou retard (−) prévu à l'arrivée, en minutes de jeu.
        "scheduleMarginMinutes": match (b.and_then(|b| b.schedule), eta) { (Some(s), Some(e)) => nombre(js::arrondi(s - e)), _ => Value::Null },
        "passengers": null_si_pas_de_bus(&|b| ou_null_f(b.passengers)),
        "capacity": ou_null_f(b.and_then(|b| b.capacity).or(cap_vehicule)),
        // 0..1 ou 0..100 selon le jeu : ramené en pourcentage
        "satisfactionPct": ou_null_f(b.and_then(|b| b.satisfaction).map(|s| (if s <= 1.0 { s * 100.0 } else { s }).clamp(0.0, 100.0))),
        "outsideTemp": ou_null_f(temperature(sources, m::TEMP_EXTERIEURE)),
        "cabinTemp": ou_null_f(temperature(sources, m::TEMP_CABINE)),
        "fuelPct": match (js::fini(live.get("fuel")), reservoir) { (Some(f), Some(c)) if c > 0.0 => nombre((f / c * 100.0).clamp(0.0, 100.0)), _ => Value::Null },
        "distanceKm": ou_null_f(js::fini(lire(job, "distance")).or(boarded_km)),
        "clockSeconds": ou_null_f(clock_seconds),
        "mandatoryBreak": ou_null_f(js::fini(live.get("mandatoryBreak"))),
    })
}

/// Liste lisible des champs reçus, pour le diagnostic (noms + valeurs, tronqués) : `fieldList`.
pub fn liste_champs(attrs: Option<&Value>) -> Value {
    let Some(v @ (Value::Object(_) | Value::Array(_))) = attrs else { return json!([]) };
    let mut noms = cles_valeur(Some(v));
    noms.sort_by(|a, b| js::comparer_utf16(a, b));
    Value::Array(noms.into_iter().map(|nom| {
        let x = element(v, &nom).unwrap_or(&Value::Null);
        let vu = match x {
            Value::Object(_) | Value::Array(_) => {
                let cles = cles_valeur(Some(x));
                let debut: Vec<String> = cles.iter().take(6).map(|i| format!("{i}: {}", chaine(element(x, i).unwrap_or(&Value::Null)))).collect();
                debut.join(" · ") + if cles.len() > 6 { " …" } else { "" }
            }
            _ => chaine(x),
        };
        let vu = if js::longueur_utf16(&vu) > 120 { js::debut_utf16(&vu, 117) + "…" } else { vu };
        let mut o = Map::new();
        o.insert("name".into(), Value::String(nom));
        o.insert("value".into(), Value::String(vu));
        Value::Object(o)
    }).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn route(etape: u32) -> Value {
        json!({ "bus_job_id": "route-42", "bus_job.market": "company_job", "bus.stages.count": 2, "bus.stages.current": etape,
            "income": 7200, "planned_distance.km": 510,
            "source_stop.name": { "0": "Bratislava", "1": "Košice" }, "source_stop.id": { "0": "bratislava", "1": "kosice" },
            "destination_stop.name": { "0": "Košice", "1": "Ostrava" }, "destination_stop.id": { "0": "kosice", "1": "ostrava" } })
    }

    #[test]
    fn lecture_d_un_service() {
        let b = lire_service(Some(&route(1))).unwrap();
        assert_eq!((b.from.as_deref(), b.to.as_deref(), b.next_stop.as_deref()), (Some("Bratislava"), Some("Ostrava"), Some("Ostrava")));
        assert_eq!((b.stage_count, b.stage_current, b.income, b.planned), (2.0, 1.0, 7200.0, 510.0));
        assert_eq!(b.to_id.as_deref(), Some("ostrava"));
        assert_eq!(b.id.as_deref(), Some("route-42"));
        assert!(lire_service(Some(&json!({}))).is_none());
        assert!(lire_service(Some(&json!({ "route": "received" }))).is_none());
        // Nombre d'étapes déduit des arrêts, étape lue en texte et bornée
        let c = lire_service(Some(&json!({ "destination_stop.name": { "0": "A", "1": "B", "2": "C" }, "stops.current": " 7 " }))).unwrap();
        assert_eq!((c.stage_count, c.stage_current, c.next_stop.as_deref()), (3.0, 2.0, Some("C")));
    }

    #[test]
    fn reconnaissance_du_car() {
        assert!(est_car(Some(&json!({ "brand": "Volvo", "name": "9700" })), &[]));
        assert!(est_car(Some(&json!({ "id": "vehicle.setra.s516" })), &[]));
        assert!(!est_car(Some(&json!({ "id": "vehicle.scania.s_2016", "brand": "Scania", "name": "S" })), &[]));
        assert!(est_car(Some(&json!({ "id": " mod.x " })), &["mod.x".into()]), "id connu (sans espaces)");
        assert!(est_car(Some(&json!({ "passengers.max": 50 })), &[]));
    }

    #[test]
    fn bandeau_car() {
        let live = json!({ "busJob": route(0), "gameTime": 600, "navTime": 3000, "fuel": 200,
            "truck": { "fuel.capacity": 400, "seats": 49 }, "air.temperature": "12" });
        let d = decrire(&live, None, Some(30.0), Some(4.5));
        assert_eq!(d["inService"], true);
        assert_eq!(d["lineName"], "Ostrava");
        assert_eq!(d["nextStop"], "Košice");
        assert_eq!(d["stage"], json!({ "current": 1, "count": 2 }));
        assert_eq!(d["capacity"], 49);
        assert_eq!(d["fuelPct"], 50);
        assert_eq!(d["outsideTemp"], 12);
        assert_eq!(d["distanceKm"], 4.5);
        assert_eq!(d["clockSeconds"], 30);
        assert!(d["scheduleMarginMinutes"].is_null());
        let sans = decrire(&json!({ "truck": {} }), Some(&json!({ "distance": 12 })), None, Some(1.0));
        assert_eq!(sans["inService"], false);
        assert!(sans["stage"].is_null() && sans["lineNumber"].is_null());
        assert_eq!(sans["distanceKm"], 12);
    }

    #[test]
    fn liste_des_champs() {
        let long = "x".repeat(130);
        let l = liste_champs(Some(&json!({ "b": { "0": "A", "1": null }, "a": long, "c": [1, 2, 3, 4, 5, 6, 7] })));
        assert_eq!(l[0]["name"], "a");
        assert_eq!(l[0]["value"].as_str().unwrap().chars().count(), 118);
        assert_eq!(l[1]["value"], "0: A · 1: null");
        assert_eq!(l[2]["value"], "0: 1 · 1: 2 · 2: 3 · 3: 4 · 4: 5 · 5: 6 …");
        assert_eq!(liste_champs(None), json!([]));
    }
}
