//! Cas de tests/telemetry.test.js portés tels quels (mêmes entrées, mêmes sorties attendues),
//! plus les évènements, les minuteries et les vues propres à Diamond.
use crate::etat::{Etat, Evenement};
use serde_json::{json, Map, Value};
use std::time::{Duration, Instant};

/// `createTelemetry()` : réglages de tests/telemetry.test.js, rien sur disque.
fn telemetrie() -> Etat {
    let mut e = Etat::nouveau(None);
    e.reglages = json!({ "vehicleType": "truck", "limitTruck": 100, "limitCar": 110, "racePct": 5 });
    e
}
fn etat(e: &mut Etat, s: Value) { e.sur_etat(s, Instant::now()); }
fn evenement(e: &mut Etat, id: &str, data: Value) { e.sur_evenement(&json!({ "id": id, "data": data }), Instant::now()); }
fn mission0(e: &Etat) -> &Value { &e.donnees["jobs"][0] }
fn types(v: &Value) -> Vec<&str> { v["expenseItems"].as_array().unwrap().iter().map(|i| i["type"].as_str().unwrap()).collect() }

#[test]
fn coordonnees_a_l_origine_acceptees() {
    let mut t = telemetrie();
    etat(&mut t, json!({ "speed": 0, "paused": false, "odometer": 1, "x": 0, "z": 0, "job": null, "trailerConnected": false, "fuel": 50, "game": "ets2" }));
    assert_eq!(t.trace, vec![Some([0.0, 0.0, 0.0])]);
}

#[test]
fn coordonnee_absente_ignoree_mais_pas_zero() {
    let mut t = telemetrie();
    etat(&mut t, json!({ "speed": 0, "paused": false, "odometer": 2, "z": 5, "job": null, "trailerConnected": false, "fuel": 50, "game": "ets2" }));
    assert!(t.trace.is_empty());
}

#[test]
fn carburant_et_depenses_de_la_mission() {
    let mut t = telemetrie();
    let mission = json!({ "source.city": "Paris", "source.company": "Tradeaux", "destination.city": "Lyon", "destination.company": "Stokes",
        "source.city.id": "paris", "destination.city.id": "lyon", "cargo": "Électronique", "cargo.mass": 18000, "income": 12000, "planned_distance.km": 450 });
    let truck = json!({ "brand": "Scania", "name": "S 650", "fuel.capacity": 900 });
    for (fuel, odo) in [(100, 1.0), (120, 1.1), (125, 1.2), (124, 1.3)] {
        etat(&mut t, json!({ "speed": 0, "paused": false, "odometer": odo, "x": 0, "z": 0, "job": mission, "trailerConnected": true, "fuel": fuel, "truck": truck, "game": "ets2" }));
    }
    evenement(&mut t, "player.tollgate.paid", json!({ "pay.amount": 200 }));
    evenement(&mut t, "player.use.ferry", json!({ "pay.amount": 450 }));
    evenement(&mut t, "player.fined", json!({ "fine.amount": 800 }));
    evenement(&mut t, "job.delivered", json!({ "revenue": 12000 }));
    let trip = mission0(&t);
    assert_eq!((&trip["from"], &trip["to"]), (&json!("Paris"), &json!("Lyon")));
    assert_eq!(trip["fuelAdded"], 25);
    assert_eq!(trip["fuelUsed"], 1);
    assert_eq!(trip["fuelStops"].as_array().unwrap().len(), 1);
    assert_eq!(trip["expenses"], 1450);
    assert_eq!(types(trip), ["péage", "ferry", "amende"]);
    let tot = &t.donnees["totals"];
    assert_eq!((&tot["fuelAdded"], &tot["fuelUsed"], &tot["expenses"]), (&json!(25), &json!(1), &json!(1450)));
    assert_eq!(tot["money"]["ets2"], json!({ "revenue": 12000, "expenses": 1450 }));
}

#[test]
fn depenses_hors_mission_et_sauts_de_carburant_ignores() {
    let mut t = telemetrie();
    let truck = json!({ "brand": "Scania", "name": "S 650" });
    let etat_ats = |t: &mut Etat, fuel: u32, extra: Value| {
        let mut s = json!({ "speed": 0, "paused": false, "odometer": 1, "x": 0, "z": 0, "job": null, "trailerConnected": false, "fuel": fuel, "truck": truck, "game": "ats" });
        s.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        etat(t, s);
    };
    etat_ats(&mut t, 100, json!({}));
    etat_ats(&mut t, 400, json!({ "paused": true }));  // chargement d'une sauvegarde
    etat_ats(&mut t, 500, json!({ "speed": 20 }));     // téléportation / saut en roulant
    etat_ats(&mut t, 520, json!({}));                  // vrai plein, à l'arrêt
    evenement(&mut t, "player.tollgate.paid", json!({ "pay.amount": 30 }));
    assert_eq!(t.donnees["totals"]["fuelAdded"], 20);
    assert_eq!(t.donnees["totals"]["expenses"], 30);
    assert_eq!(t.donnees["totals"]["money"]["ats"], json!({ "revenue": 0, "expenses": 30 }));
}

fn route_bus(etape: u32) -> Value {
    json!({ "bus_job_id": "route-42", "bus_job.market": "company_job", "bus.stages.count": 2, "bus.stages.current": etape, "income": 7200,
        "planned_distance.km": 510, "source_stop.name": { "0": "Bratislava", "1": "Košice" }, "source_stop.id": { "0": "bratislava", "1": "kosice" },
        "destination_stop.name": { "0": "Košice", "1": "Ostrava" }, "destination_stop.id": { "0": "kosice", "1": "ostrava" } })
}

#[test]
fn mission_car_depart_arrivee_et_arret_suivant() {
    let mut t = telemetrie();
    let etat_bus = |t: &mut Etat, route: Value| etat(t, json!({ "speed": 0, "paused": false, "odometer": 1, "x": 0, "z": 0, "job": null, "busJob": route,
        "trailerConnected": false, "fuel": 80, "truck": { "brand": "Volvo", "name": "9700" }, "game": "ets2" }));
    etat_bus(&mut t, route_bus(0));
    t.dernier_paquet = Some(Instant::now());
    let m = t.snapshot(Instant::now())["job"].clone();
    assert_eq!((m["missionType"].as_str(), m["from"].as_str(), m["to"].as_str(), m["nextStop"].as_str()), (Some("bus"), Some("Bratislava"), Some("Ostrava"), Some("Košice")));
    etat_bus(&mut t, route_bus(1));
    let m = t.snapshot(Instant::now())["job"].clone();
    assert_eq!((m["from"].as_str(), m["to"].as_str(), m["nextStop"].as_str()), (Some("Bratislava"), Some("Ostrava"), Some("Ostrava")));
    assert_eq!(m["stageCurrent"], 1);
    etat_bus(&mut t, Value::Null);
    assert!(t.fin_en_attente.is_some());
    evenement(&mut t, "bus_job.completed", json!({ "revenue": 7200 }));
    assert!(t.courante.is_none());
    assert!(t.fin_en_attente.is_none());
    assert_eq!((mission0(&t)["from"].as_str(), mission0(&t)["to"].as_str()), (Some("Bratislava"), Some("Ostrava")));
    assert_eq!(mission0(&t)["revenue"], 7200);
}

#[test]
fn plein_ignore_au_changement_de_vehicule() {
    let mut t = telemetrie();
    let mission = json!({ "source.city": "Paris", "destination.city": "Lyon", "cargo": "Colis", "income": 1000 });
    for (fuel, nom) in [(50, "FH"), (300, "FH16"), (305, "FH16")] {
        etat(&mut t, json!({ "speed": 0, "paused": false, "odometer": 1, "x": 0, "z": 0, "job": mission, "trailerConnected": true, "fuel": fuel, "truck": { "brand": "Volvo", "name": nom }, "game": "ets2" }));
    }
    assert_eq!(t.courante.as_ref().unwrap()["fuelAdded"], 5);
}

#[test]
fn mode_vehicule_suit_le_profil_de_carriere() {
    let mut t = telemetrie();
    let n = Instant::now();
    let voir = |t: &mut Etat, reglage: &str, live: Value| {
        t.reglages = json!({ "vehicleType": reglage, "limitTruck": 100, "limitCar": 110, "racePct": 5 });
        t.live = Some(live);
        t.dernier_paquet = Some(n);
        let s = t.snapshot(n);
        (s["vehicleType"].as_str().unwrap().to_string(), s["thresholds"]["limit"].as_u64().unwrap())
    };
    assert_eq!(voir(&mut t, "car", json!({ "busJob": null })), ("car".into(), 110));
    assert_eq!(voir(&mut t, "car", json!({ "busJob": null, "job": { "delivery.time": 100 } })), ("car".into(), 110));
    assert_eq!(voir(&mut t, "camion", json!({ "job": { "delivery.time": 100 } })), ("camion".into(), 100));
    assert_eq!(voir(&mut t, "camion", json!({ "busJob": { "route": "received" }, "job": { "delivery.time": 100 } })), ("car".into(), 110));
    t.dernier_paquet = None;
    let s = t.snapshot(n);
    assert_eq!(s["connected"], false);
    assert_eq!(s["vehicleType"], "camion");
}

#[test]
fn arrets_desservis_et_lieu_d_abandon_du_car() {
    let mut t = telemetrie();
    let route = |etape: u32| json!({ "bus_job_id": "line-7", "bus.stages.count": 3, "bus.stages.current": etape, "income": 900,
        "source_stop.name": { "0": "Lille", "1": "Arras", "2": "Amiens" }, "destination_stop.name": { "0": "Arras", "1": "Amiens", "2": "Rouen" } });
    let mut odo = 1.0;
    let mut avancer = |t: &mut Etat, r: Value, km: f64| { odo += km; etat(t, json!({ "speed": 10, "paused": false, "odometer": odo, "x": 0, "z": 0,
        "job": null, "busJob": r, "trailerConnected": false, "fuel": 80, "truck": { "brand": "Setra", "name": "S 516" }, "game": "ets2" })); };
    avancer(&mut t, route(0), 0.0);
    for _ in 0..100 { avancer(&mut t, route(0), 0.4); } // 40 km jusqu'à Arras
    avancer(&mut t, route(1), 0.0);
    for _ in 0..50 { avancer(&mut t, route(1), 0.4); }  // 20 km de plus
    evenement(&mut t, "bus_job.cancelled", json!({ "cancel.penalty": 300 }));
    let j = mission0(&t);
    assert_eq!((&j["missionType"], &j["abandoned"], &j["revenue"], &j["expenses"]), (&json!("bus"), &json!(true), &json!(0), &json!(300)));
    let arrets: Vec<(&str, &str)> = j["stops"].as_array().unwrap().iter().map(|s| (s["kind"].as_str().unwrap(), s["name"].as_str().unwrap())).collect();
    assert_eq!(arrets, [("départ", "Lille"), ("arrêt", "Arras"), ("abandon", "Amiens")]);
    assert!((j["stops"][1]["km"].as_f64().unwrap() - 40.0).abs() < 0.5);
    assert!((j["stops"][2]["km"].as_f64().unwrap() - 60.0).abs() < 0.5);
}

#[test]
fn livraison_camion_de_a_a_b() {
    let mut t = telemetrie();
    let mission = json!({ "source.city": "Lille", "source.company": "Tradeaux", "destination.city": "Lyon", "destination.company": "Fle", "cargo": "Colis", "income": 5000 });
    etat(&mut t, json!({ "speed": 0, "paused": false, "odometer": 1, "x": 0, "z": 0, "job": mission, "trailerConnected": true, "fuel": 50, "truck": { "brand": "Volvo", "name": "FH" }, "game": "ets2" }));
    evenement(&mut t, "job.delivered", json!({ "revenue": 5200 }));
    let j = mission0(&t);
    assert_eq!(j["abandoned"], false);
    assert_eq!(j["stops"].as_array().unwrap().iter().map(|s| [s["kind"].clone(), s["name"].clone(), s["company"].clone()]).collect::<Vec<_>>(),
        [[json!("départ"), json!("Lille"), json!("Tradeaux")], [json!("arrivée"), json!("Lyon"), json!("Fle")]]);
}

#[test]
fn force_g_lissage_pic_et_a_coups() {
    let mut t = telemetrie();
    let c: Map<String, Value> = json!({ "key": "bus|x", "missionType": "bus", "loaded": 0, "empty": 0 }).as_object().unwrap().clone();
    t.courante = Some(c);
    let tic = |t: &mut Etat, ax: f64, az: f64, v: f64| t.force_g(&json!({ "accel": [ax, 0, az], "speed": v, "paused": false }));
    for _ in 0..12 { tic(&mut t, 4.9, 0.0, 20.0); } // virage franc (~0,5 G)
    let lat = t.g.unwrap()[0];
    assert!(lat > 0.45 && lat <= 0.5);
    for _ in 0..12 { tic(&mut t, 0.0, 0.0, 20.0); } // retour au calme
    for _ in 0..12 { tic(&mut t, 0.0, 3.9, 20.0); } // freinage (~0,4 G, z vers l'arrière)
    assert!(t.g.unwrap()[1] < -0.35);
    let c = t.courante.as_ref().unwrap();
    assert_eq!(c["jolts"], 2);
    assert!(c["gMax"].as_f64().unwrap() >= 0.45);
    for _ in 0..12 { tic(&mut t, 0.0, 0.0, 0.0); }
    for _ in 0..12 { tic(&mut t, 6.0, 0.0, 0.0); } // à l'arrêt : ignoré
    assert_eq!(t.courante.as_ref().unwrap()["jolts"], 2);
    t.force_g(&json!({ "speed": 0, "paused": false })); // ancien plugin : pas d'accélération
    assert!(t.g.is_none());
}

#[test]
fn livraison_du_jeu_prime_sur_un_ancien_service_car() {
    let mut t = telemetrie();
    let n = Instant::now();
    t.dernier_paquet = Some(n);
    t.sur_etat(json!({ "speed": 20, "paused": false, "odometer": 1000, "x": 0, "z": 0, "fuel": 400, "game": "ets2", "trailerConnected": true,
        "navDistance": 520000, "navTime": 25000, "gameTime": 3000, "cargoDamage": 0.01, "truck": { "id": "vehicle.scania.s_2016", "brand": "Scania", "name": "S" },
        "busJob": { "destination_stop.name": { "0": "Farah" }, "source_stop.name": { "0": "Paris" }, "bus.stages.count": 1 },
        "job": { "source.city": "Paris", "source.company": "Tradeaux", "destination.city": "Prague", "destination.company": "Posped",
            "cargo": "Pommes", "cargo.mass": 20000, "income": 9800, "planned_distance.km": 1040, "delivery.time": 4200, "is.cargo.loaded": true } }), n);
    let sn = t.snapshot(n);
    assert_eq!((&sn["mission"]["type"], &sn["mission"]["from"], &sn["mission"]["to"], &sn["mission"]["toCompany"]), (&json!("truck"), &json!("Paris"), &json!("Prague"), &json!("Posped")));
    assert_eq!((sn["mission"]["progress"].as_f64().unwrap() * 100.0).round(), 50.0); // 520 km restants sur 1 040 prévus
    assert_eq!(sn["mission"]["timeLeft"], 1200);
    assert!(sn["live"]["busJob"].is_null());
    assert_eq!(sn["mission"]["tracked"], true);
    assert_eq!(sn["job"]["to"], "Prague");
}

#[test]
fn details_des_depenses_beta_6() {
    let mut t = telemetrie();
    let job = json!({ "source.city": "Calais", "destination.city": "Douvres", "cargo": "Acier", "cargo.mass": 22000, "income": 5000, "is.special.job": true, "cargo.unit.count": 4 });
    etat(&mut t, json!({ "speed": 10, "paused": false, "odometer": 100, "x": 1, "z": 1, "fuel": 300, "game": "eut2", "trailerConnected": true, "job": job }));
    evenement(&mut t, "player.tollgate.paid", json!({ "pay.amount": 120 }));
    evenement(&mut t, "player.use.ferry", json!({ "pay.amount": 900, "source.name": "Calais", "target.name": "Dover" }));
    evenement(&mut t, "player.fined", json!({ "fine.amount": 450, "fine.offence": "speeding" }));
    evenement(&mut t, "player.use.train", json!({ "pay.amount": 0 })); // gratuit : rien n'est noté
    evenement(&mut t, "job.delivered", json!({ "revenue": 5200, "cargo.damage": 0.02 }));
    let e = mission0(&t);
    assert_eq!((&e["status"], &e["revenue"], &e["special"], &e["units"]), (&json!("livrée"), &json!(5200), &json!(true), &json!(4)));
    assert_eq!(e["expenses"], 1470);
    assert_eq!(types(e), ["péage", "ferry", "amende"]);
    assert_eq!((&e["expenseItems"][1]["from"], &e["expenseItems"][1]["to"]), (&json!("Calais"), &json!("Dover")));
    assert_eq!(e["expenseItems"][2]["offence"], "speeding");
    assert_eq!((&e["expenseItems"][2]["x"], &e["expenseItems"][2]["z"]), (&json!(1.0), &json!(1.0)), "position de l'amende (ville la plus proche)");
    assert!(e["expenseItems"][0].get("offence").is_none() && e["expenseItems"][0].get("x").is_none(), "aucun champ vide ajouté");
    assert_eq!(e["damage"], 0.02);
}

#[test]
fn car_job_ats() {
    let mut t = telemetrie();
    let etat_ats = |t: &mut Etat, odo: u32| etat(t, json!({ "speed": 10, "paused": false, "odometer": odo, "x": 1, "z": 1, "fuel": 100, "game": "ats", "trailerConnected": false, "job": null }));
    t.car_job = Some(json!({ "source.city": "Reno", "destination.city": "Elko", "cargo": "Pick-up", "income": 3000, "car_job.market": "quick_job" }));
    etat_ats(&mut t, 10);
    let c = t.courante.as_ref().unwrap();
    assert_eq!((&c["missionType"], &c["from"]), (&json!("car_job"), &json!("Reno")));
    evenement(&mut t, "car_job.delivered", json!({ "revenue": 2800, "vehicle.damage": 0.01 }));
    assert_eq!((&mission0(&t)["revenue"], &mission0(&t)["game"]), (&json!(2800), &json!("ats")));
    etat_ats(&mut t, 11);
    t.car_job = Some(json!({ "source.city": "Elko", "destination.city": "Reno", "cargo": "Berline", "income": 2000 }));
    etat_ats(&mut t, 12);
    evenement(&mut t, "car_job.cancelled", json!({ "cancel.penalty": 700 }));
    assert_eq!((&mission0(&t)["status"], &mission0(&t)["expenses"]), (&json!("annulée"), &json!(700)));
}

// ---- Propre à Diamond : évènements, minuteries, vues ----

#[test]
fn evenements_coach_vehicle_et_not_coach_vehicle() {
    let mut t = telemetrie();
    let car = json!({ "id": "mod.monbus", "brand": "X", "name": "Y" });
    for _ in 0..3 { etat(&mut t, json!({ "busJob": { "destination_stop.name": { "0": "A" } }, "truck": car })); }
    assert_eq!(t.prendre_evenements(), vec![Evenement::Car("mod.monbus".into())], "pas de doublon à la suite");
    t.reglages["coachVehicles"] = json!(["mod.monbus"]);
    etat(&mut t, json!({ "busJob": { "destination_stop.name": { "0": "A" } }, "truck": car }));
    assert!(t.prendre_evenements().is_empty(), "déjà connu");
    etat(&mut t, json!({ "job": { "cargo": "Bois" }, "trailerConnected": true, "truck": car }));
    let ev = t.prendre_evenements();
    assert_eq!(ev[0], Evenement::PasCar("mod.monbus".into()));
    assert_eq!(ev[0].nom(), "notCoachVehicle");
    // Un modèle reconnu par son nom n'est pas mémorisé
    etat(&mut t, json!({ "busJob": { "destination_stop.name": { "0": "A" } }, "truck": { "id": "vehicle.setra.s516" } }));
    assert!(!t.prendre_evenements().iter().any(|e| matches!(e, Evenement::Car(_))));
}

#[test]
fn fin_differee_quand_la_mission_disparait() {
    let mut t = telemetrie();
    let n = Instant::now();
    t.sur_etat(json!({ "odometer": 1, "job": { "source.city": "A", "destination.city": "B" }, "trailerConnected": true }), n);
    t.sur_etat(json!({ "odometer": 1, "job": null }), n);
    t.tic(n + Duration::from_millis(1900));
    assert!(t.courante.is_some(), "pas avant 2 s");
    t.tic(n + Duration::from_millis(2000));
    assert!(t.courante.is_none());
    assert_eq!(mission0(&t)["status"], "terminée");
    assert!(matches!(t.prendre_evenements().last(), Some(Evenement::Mission(_))));
    // La même mission renvoyée juste après n'est pas recomptée ; une nouvelle l'est.
    t.sur_etat(json!({ "odometer": 1, "job": { "source.city": "A", "destination.city": "B" } }), n);
    assert!(t.courante.is_none());
    t.sur_etat(json!({ "odometer": 1, "job": null }), n);
    t.sur_etat(json!({ "odometer": 1, "job": { "source.city": "A", "destination.city": "B" } }), n);
    assert!(t.courante.is_some(), "disparue puis revenue : nouvelle mission");
}

#[test]
fn vues_journal_carte_capacites_et_messages() {
    let mut t = telemetrie();
    let n = Instant::now();
    t.recevoir(br#"{"type":"config","id":"truck","data":{"brand":"Volvo"}}"#, n);
    t.recevoir(br#"{"type":"config","id":"car_job","data":null}"#, n);
    for (i, x) in [0, 200, 9000].iter().enumerate() {
        let m = json!({ "type": "state", "plugin": "sim", "speed": 20, "odometer": 10.0 + i as f64 * 0.2, "x": x, "z": 0, "localScale": 19, "gameTime": 600,
            "trailerConnected": true, "mandatoryBreak": 120, "job": { "source.city": "Paris", "destination.city": "Lyon" },
            "truck": { "id": "vehicle.volvo.fh", "brand": "Volvo", "name": "FH", "z": 1, "a": 2 }, "game": "ets2" });
        t.recevoir(m.to_string().as_bytes(), n);
    }
    let carte = t.map_history(n);
    assert_eq!(carte["game"], "ets2");
    assert_eq!(carte["trail"], json!([[0, 0, 1], [200, 0, 1], null, [9000, 0, 1]]));
    assert_eq!(carte["current"]["path"], json!([[0, 0, 1], null, [9000, 0, 1]]));
    let cap = t.capacites(n);
    assert_eq!((&cap["connected"], &cap["plugin"], &cap["localScale"], &cap["busJob"]), (&json!(true), &json!("sim"), &json!(true), &json!(false)));
    assert_eq!((&cap["vehicleId"], &cap["vehicleName"], &cap["coachVehicle"]), (&json!("vehicle.volvo.fh"), &json!("Volvo FH"), &json!(false)));
    assert_eq!(cap["otherConfigs"], json!(["truck", "car_job"]));
    assert_eq!(cap["truckFields"][0], json!({ "name": "a", "value": "2" }));
    assert_eq!(cap["mandatoryBreak"], true);
    assert!(cap["coach"].is_null());
    t.recevoir(br#"{"type":"gameplay","id":"job.delivered","data":{"revenue":100}}"#, n);
    let j = t.journal();
    assert!(j["jobs"][0].get("path").is_none(), "journal sans tracé GPS");
    assert_eq!(t.map_history(n)["jobs"][0]["path"].as_array().unwrap().len(), 3);
    let sn = t.snapshot(n);
    assert!(sn["jobs"][0].get("path").is_none());
    assert_eq!(sn["lastEvent"]["id"], "job.delivered");
    assert_eq!(sn["clockSeconds"], 0);
    assert!((sn["session"]["loaded"].as_f64().unwrap() - 0.4).abs() < 1e-9);
    assert_eq!(sn["today"], j["days"][t.aujourdhui()]);
    t.recevoir(br#"{"type":"shutdown"}"#, n);
    assert!(t.snapshot(n)["live"].is_null());
}
