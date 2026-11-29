//! Bilan d'une sauvegarde (lecture seule) : finances, flotte, état, cohérence, avec alertes.
//! Port de `SaveEditor.bilan` et `SaveEditor.summary` (src/save-editor.js). Lu par l'Atelier et l'espace Entreprise.
use crate::analyse::controler_texte;
use crate::nombres::{arrondi, float_sii, fr, max_js, nombre, number, number_ou_0};
use crate::outils::{actuel, apercu};
use crate::sii::{arr, est_nul, get, refs, Sii};
use crate::{COMPETENCES_CAMION, COMPETENCES_CAR};
use serde_json::{json, Map, Value};

fn alerte(alertes: &mut Vec<Value>, niveau: &str, texte: String, page: Option<&str>) {
    alertes.push(json!({ "level": niveau, "text": texte, "page": page }));
}

/// Nombre d'un prêt : décimal (`Number`) ou « &hex » ; absent ou illisible → NaN (null en JSON).
fn valeur_pret(corps: &str, cle: &str) -> f64 {
    match get(corps, cle) {
        None => f64::NAN,
        Some(v) if v.starts_with('&') => float_sii(Some(v)),
        Some(v) => number(v),
    }
}

pub fn bilan(s: &Sii) -> Value {
    let (eco, banque, joueur) = (s.corps_de("economy"), s.corps_de("bank"), s.corps_de("player"));
    let corps = |id: &str| s.unite(Some(id)).map(|u| s.corps(&u));
    let mut alertes = Vec::new();

    // Finances
    let argent = number_ou_0(get(banque, "money_account"));
    let decouvert = get(banque, "overdraft") == Some("true");
    let mut prets = Vec::new();
    let mut prets_absents = Vec::new();
    for id in refs(banque, "loans") {
        match corps(id) {
            None => prets_absents.push(id),
            Some(b) => prets.push(["amount", "original_amount", "duration", "interest_rate"].map(|k| valeur_pret(b, k))),
        }
    }
    let dette: f64 = prets.iter().map(|p| if p[0].is_nan() { 0.0 } else { p[0] }).sum();
    let nb_prets = prets.len() + prets_absents.len();
    if argent < 0.0 || decouvert {
        alerte(&mut alertes, "bad", format!("Compte à découvert ({} €). Tu peux corriger l'argent juste en dessous.", fr(argent)), None);
    }
    if nb_prets > 0 {
        alerte(&mut alertes, "info", format!("{nb_prets} prêt(s) en cours, {} € restant à rembourser.", fr(dette)), None);
    }

    // Flotte
    let (camions, remorques, chauffeurs) = (refs(joueur, "trucks"), refs(joueur, "trailers"), refs(joueur, "drivers"));
    let garages = s.de_type("garage").filter(|g| number(get(s.corps(g), "status").unwrap_or("")) > 0.0).count();
    let mon_camion = actuel(s).camion
        .or_else(|| get(joueur, "my_truck").filter(|v| !v.is_empty()))
        .or_else(|| get(joueur, "assigned_truck").filter(|v| !v.is_empty()));

    // État des véhicules du joueur
    let (mut uses, mut pire) = (0, 0.0f64);
    for id in &camions {
        let Some(b) = corps(id) else { continue };
        let w = ["engine_wear", "transmission_wear", "cabin_wear", "chassis_wear"].iter().fold(0.0, |m, k| max_js(m, float_sii(get(b, k))));
        pire = max_js(pire, w);
        if w >= 0.5 { uses += 1; }
    }
    if uses > 0 {
        alerte(&mut alertes, "warn", format!("{uses} camion(s) très usé(s) (jusqu'à {} %).", arrondi(pire * 100.0)), Some("at-camion"));
    }
    let carburant = if est_nul(mon_camion) { None } else { mon_camion.and_then(corps).map(|b| float_sii(get(b, "fuel_relative"))) };
    if let Some(f) = carburant.filter(|f| *f < 0.1) {
        alerte(&mut alertes, "warn", format!("Ton camion est presque à sec ({} % de carburant).", arrondi(f * 100.0)), Some("at-camion"));
    }
    let abimees = s.de_type("trailer").filter(|t| float_sii(get(s.corps(t), "cargo_damage")) > 0.2).count();
    if abimees > 0 {
        alerte(&mut alertes, "warn", format!("{abimees} remorque(s) avec une cargaison abîmée à plus de 20 %."), Some("at-remorque"));
    }

    // Cohérence : références vers des blocs qui n'existent pas (signe de sauvegarde abîmée)
    let casses = camions.iter().chain(&remorques).chain(&chauffeurs).chain(&prets_absents).filter(|id| !s.existe(id)).count()
        + usize::from(!est_nul(mon_camion) && !mon_camion.is_some_and(|m| s.existe(m)));
    if casses > 0 {
        alerte(&mut alertes, "bad", format!("{casses} référence(s) vers des éléments introuvables (camion, remorque, chauffeur ou prêt) : sauvegarde probablement abîmée."), None);
    }
    let structure = controler_texte(s.texte, &["economy", "bank", "player"]).problemes;
    if !structure.is_empty() { alerte(&mut alertes, "bad", format!("Structure du fichier : {}", structure.join(" ")), None); }
    if est_nul(mon_camion) && !camions.is_empty() { alerte(&mut alertes, "info", "Aucun camion attribué à ton chauffeur.".into(), None); }

    let niveau = if alertes.iter().any(|a| a["level"] == "bad") { "bad" } else if alertes.iter().any(|a| a["level"] == "warn") { "warn" } else { "ok" };
    let liste_prets: Vec<Value> = prets.iter().map(|p| json!({
        "amount": nombre(p[0]), "original": nombre(p[1]), "months": nombre(p[2]), "rate": nombre(p[3]) })).collect();
    json!({
        "level": niveau, "alerts": alertes,
        "money": nombre(argent), "overdraft": decouvert, "loans": liste_prets, "debt": nombre(dette),
        "trucks": camions.len(), "trailers": remorques.len(), "drivers": chauffeurs.len(), "garages": garages,
        "worstWear": nombre(pire), "fuel": carburant.map_or(Value::Null, nombre),
        "gameDays": nombre((number_ou_0(get(eco, "game_time")) / 1440.0).floor()),
    })
}

/// Villes de l'économie (entreprises et garages) : `SaveEditor.cities`, utilisé pour `totalCities`.
fn villes_economie(eco: &str) -> usize {
    let mut v = std::collections::BTreeSet::new();
    for c in arr(eco, "companies").into_iter().flatten() { let p: Vec<_> = c.split('.').collect(); if p.len() >= 4 { v.insert(p[p.len() - 1]); } }
    for g in arr(eco, "garages").into_iter().flatten() { let p: Vec<_> = g.split('.').collect(); if p.len() >= 2 { v.insert(p[p.len() - 1]); } }
    v.len()
}

fn moyenne(v: &[f64]) -> f64 { if v.is_empty() { 0.0 } else { v.iter().sum::<f64>() / v.len() as f64 } }

/// Résumé d'un game.sii pour l'interface (sans les noms du profil, ajoutés par l'appelant).
pub fn resume(texte: &str) -> Result<Map<String, Value>, String> {
    let s = Sii::new(texte);
    for bloc in ["economy", "bank", "player"] {
        if s.premiere(bloc).is_none() { return Err(format!("Sauvegarde illisible : bloc « {bloc} » absent.")); }
    }
    let (eco, banque, joueur) = (s.corps_de("economy"), s.corps_de("bank"), s.corps_de("player"));
    let arrets: Vec<_> = s.de_type("bus_stop").collect();
    let decouverts = arrets.iter().filter(|a| s.corps(a).split('\n').any(|l| l.strip_suffix('\r').unwrap_or(l) == " discovered: true")).count();
    let mut usures = Vec::new();
    for t in ["vehicle", "trailer"] {
        for u in s.de_type(t) {
            for k in ["engine_wear", "transmission_wear", "cabin_wear", "chassis_wear", "trailer_body_wear"] {
                if let Some(v) = get(s.corps(&u), k) { usures.push(float_sii(Some(v))); }
            }
        }
    }
    let carburants: Vec<f64> = s.de_type("vehicle").map(|v| float_sii(get(s.corps(&v), "fuel_relative"))).collect();
    let n = |b: &str, k: &str| nombre(number_ou_0(get(b, k)));
    let competences = |liste: &[(&str, &str, u32)]| -> Map<String, Value> { liste.iter().map(|c| (c.0.to_string(), n(eco, c.0))).collect() };
    let mut r = Map::new();
    r.insert("bilan".into(), bilan(&s));
    r.insert("tools".into(), apercu(&s));
    r.insert("money".into(), n(banque, "money_account"));
    r.insert("xp".into(), n(eco, "experience_points"));
    r.insert("busXp".into(), get(eco, "bus_experience_points").map_or(Value::Null, |v| nombre(number(v))));
    r.insert("skills".into(), Value::Object(competences(&COMPETENCES_CAMION)));
    r.insert("coachSkills".into(), if get(eco, "long_duty").is_none() { Value::Null } else { Value::Object(competences(&COMPETENCES_CAR)) });
    r.insert("visitedCities".into(), n(eco, "visited_cities"));
    r.insert("totalCities".into(), json!(villes_economie(eco)));
    r.insert("dealers".into(), n(eco, "unlocked_dealers"));
    r.insert("recruitments".into(), n(eco, "unlocked_recruitments"));
    r.insert("hqCity".into(), json!(get(joueur, "hq_city")));
    r.insert("busStops".into(), json!(arrets.len()));
    r.insert("busStopsDiscovered".into(), json!(decouverts));
    r.insert("buses".into(), n(joueur, "buses"));
    r.insert("vehicles".into(), json!(carburants.len()));
    r.insert("trailers".into(), json!(s.de_type("trailer").count()));
    r.insert("wearAvg".into(), nombre(moyenne(&usures)));
    r.insert("fuelAvg".into(), nombre(moyenne(&carburants)));
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    const SAVE: &str = include_str!("../essais/sauvegarde.sii");

    #[test]
    fn bilan_de_la_fausse_sauvegarde() {
        let b = bilan(&Sii::new(SAVE));
        assert_eq!(b["money"], 5000);
        assert_eq!(b["trucks"], 3);
        assert_eq!(b["drivers"], 2);
        assert_eq!(b["garages"], 2);
        assert_eq!(b["gameDays"], 10);
        assert_eq!(b["worstWear"], 0.9);
        assert_eq!(b["fuel"], 0.3);
        assert_eq!(b["level"], "bad");
        let textes: Vec<&str> = b["alerts"].as_array().unwrap().iter().map(|a| a["text"].as_str().unwrap()).collect();
        assert_eq!(textes, vec!["1 camion(s) très usé(s) (jusqu'à 90 %).", "1 remorque(s) avec une cargaison abîmée à plus de 20 %.",
            "2 référence(s) vers des éléments introuvables (camion, remorque, chauffeur ou prêt) : sauvegarde probablement abîmée."]);
        assert_eq!(b["alerts"][0]["page"], "at-camion");
        assert_eq!(b["alerts"][2]["page"], Value::Null);
    }

    #[test]
    fn decouvert_prets_et_carburant() {
        let t = SAVE.replace(" money_account: 5000", " money_account: -12500")
            .replace(" loans: 0", " loans: 2\n loans[0]: _nameless.990\n loans[1]: _nameless.991")
            .replace(" fuel_relative: 0.3", " fuel_relative: 0.05")
            .replace("garage : garage.lyon {", "bank_loan : _nameless.990 {\n amount: 1500.5\n original_amount: 3000\n interest_rate: &3dcccccd\n}\ngarage : garage.lyon {");
        let b = bilan(&Sii::new(&t));
        let textes: Vec<&str> = b["alerts"].as_array().unwrap().iter().map(|a| a["text"].as_str().unwrap()).collect();
        assert_eq!(textes[0], "Compte à découvert (-12\u{202F}500 €). Tu peux corriger l'argent juste en dessous.");
        assert_eq!(textes[1], "2 prêt(s) en cours, 1\u{202F}500,5 € restant à rembourser.");
        assert!(textes.contains(&"Ton camion est presque à sec (5 % de carburant)."));
        assert!(textes.contains(&"3 référence(s) vers des éléments introuvables (camion, remorque, chauffeur ou prêt) : sauvegarde probablement abîmée."));
        assert_eq!(b["loans"].as_array().unwrap().len(), 1);
        assert_eq!(b["loans"][0]["months"], Value::Null);
        assert!((b["loans"][0]["rate"].as_f64().unwrap() - 0.1).abs() < 1e-6);
        assert_eq!(b["debt"], 1500.5);
    }

    #[test]
    fn resume_complet() {
        let r = resume(SAVE).unwrap();
        assert_eq!(r["money"], 5000);
        assert_eq!(r["xp"], 1000);
        assert_eq!(r["busXp"], Value::Null);
        assert_eq!(r["coachSkills"], Value::Null);
        assert_eq!(r["skills"]["adr"], 0);
        assert_eq!(r["visitedCities"], 1);
        assert_eq!(r["totalCities"], 3);
        assert_eq!(r["dealers"], 1);
        assert_eq!(r["hqCity"], "paris");
        assert_eq!(r["buses"], 1);
        assert_eq!(r["vehicles"], 4);
        assert_eq!(r["trailers"], 3);
        assert_eq!(r["busStops"], 0);
        assert!((r["fuelAvg"].as_f64().unwrap() - 0.4).abs() < 1e-9);
        assert_eq!(r["tools"]["trucks"].as_array().unwrap().len(), 3);
        assert!(resume("SiiNunit\n{\n}\n").unwrap_err().contains("economy"));
    }
}
