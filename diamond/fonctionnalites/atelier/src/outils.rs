//! Partie lecture des « Truck Tools » (src/save-tools.js) : véhicule conduit, garages, villes, pièces du
//! camion, et résumé `tools` de `atelier.summary` (lu aussi par l'espace Entreprise). Flotte : flotte.rs.
use crate::flotte::{attelee, remorques, vehicules};
use crate::nombres::number_ou_0;
use crate::sii::{arr, contient, est_nul, get, Sii, Unite};
use serde_json::{json, Map, Value};
use std::collections::BTreeSet;

/// Camion et remorque du joueur (format récent `player_vehicles`, sinon `my_truck` / `assigned_truck`).
pub struct Actuel<'a> { pub camion: Option<&'a str>, pub remorque: Option<&'a str> }

pub(crate) fn non_nul(v: Option<&str>) -> Option<&str> { v.filter(|x| !est_nul(Some(x))) }

pub fn joueur<'a>(s: &Sii<'a>) -> Option<Unite<'a>> { s.premiere("player") }

pub fn actuel<'a>(s: &Sii<'a>) -> Actuel<'a> {
    let Some(p) = joueur(s) else { return Actuel { camion: None, remorque: None } };
    let pb = s.corps(&p);
    if let Some(pv) = s.unite(non_nul(get(pb, "assigned_vehicles"))) {
        let b = s.corps(&pv);
        return Actuel { camion: non_nul(get(b, "vehicle")), remorque: non_nul(get(b, "trailer")) };
    }
    let premier = |a, b| non_nul(get(pb, a)).or(non_nul(get(pb, b)));
    Actuel { camion: premier("my_truck", "assigned_truck"), remorque: premier("my_trailer", "assigned_trailer") }
}

/// Véhicule conduit s'il fait partie de la liste demandée (`trucks` ou `buses`).
fn actuel_de<'a>(s: &Sii<'a>, cle: &str) -> Option<&'a str> {
    let id = actuel(s).camion?;
    let p = joueur(s)?;
    contient(&arr(s.corps(&p), cle), id).then_some(id)
}

/// « scania.s_2016 » → « Scania », « S 2016 » (première lettre de chaque mot en majuscule).
fn joli(t: &str) -> String {
    let mut out = String::new();
    let mut avant_mot = false;
    for c in t.replace('_', " ").chars() {
        let mot = c.is_ascii_alphanumeric() || c == '_';
        if mot && !avant_mot { out.extend(c.to_uppercase()); } else { out.push(c); }
        avant_mot = mot;
    }
    out
}

fn chemin(s: &Sii, u: &Unite) -> String { get(s.corps(u), "data_path").unwrap_or("").replace('"', "") }

/// Modèle d'après le chemin `/def/vehicle/<truck|bus|trailer…>/<code>/data.sii` d'un accessoire.
pub(crate) fn modele(s: &Sii, v: &Unite) -> (String, String, String) {
    for acc in arr(s.corps(v), "accessories") {
        let Some(a) = s.unite(acc) else { continue };
        let dp = chemin(s, &a);
        let Some(r) = dp.strip_suffix("/data.sii") else { continue };
        let Some((avant, code)) = r.rsplit_once('/') else { continue };
        if code.is_empty() || !["truck", "bus", "trailer_owned", "trailer"].iter().any(|g| avant.ends_with(&format!("/def/vehicle/{g}"))) { continue; }
        let mut morceaux = code.split('.');
        let brand = morceaux.next().unwrap_or("");
        let reste = morceaux.collect::<Vec<_>>().join(" ");
        let m = if reste.is_empty() { brand } else { reste.as_str() };
        return (code.to_string(), joli(brand), joli(m));
    }
    (String::new(), String::new(), String::new())
}

/// Garages : 0 = non acheté, 6 = petit (1 place), 2 = moyen (3), 3 = grand (5).
fn garages(s: &Sii) -> Value {
    let (mut total, mut owned, mut tiny, mut small, mut large) = (0, 0, 0, 0, 0);
    for g in s.de_type("garage") {
        total += 1;
        let st = number_ou_0(get(s.corps(&g), "status"));
        if st > 1.0 { owned += 1; }
        if st == 6.0 { tiny += 1; } else if st == 2.0 { small += 1; } else if st == 3.0 { large += 1; }
    }
    json!({ "total": total, "owned": owned, "tiny": tiny, "small": small, "large": large })
}

/// Villes connues : entreprises et garages de l'économie, plus les blocs `garage`.
pub fn villes(s: &Sii) -> Vec<String> {
    let Some(eco) = s.premiere("economy") else { return vec![] };
    let b = s.corps(&eco);
    let mut v = BTreeSet::new();
    for c in arr(b, "companies").into_iter().flatten() {
        let p: Vec<&str> = c.split('.').collect();
        if p.len() >= 4 { v.insert(p[p.len() - 1].to_string()); }
    }
    for g in arr(b, "garages").into_iter().flatten() {
        let p: Vec<&str> = g.split('.').collect();
        if p.len() >= 2 { v.insert(p[p.len() - 1].to_string()); }
    }
    for g in s.de_type("garage") { v.insert(g.id.strip_prefix("garage.").unwrap_or(g.id).to_string()); }
    v.into_iter().filter(|x| !x.is_empty()).collect()
}

fn accessoires(s: &Sii, v: &Unite) -> Vec<String> {
    arr(s.corps(v), "accessories").into_iter().filter_map(|id| s.unite(id).map(|a| chemin(s, &a))).collect()
}

fn nom_piece(p: &str) -> String {
    let d = p.rsplit('/').next().unwrap_or("");
    d.strip_suffix(".sii").unwrap_or(d).replace('_', " ").to_uppercase()
}

/// Moteurs et boîtes disponibles : ceux déjà montés sur un camion du même modèle de la flotte.
pub(crate) fn pieces(s: &Sii) -> Value {
    let Some(cur) = s.unite(actuel_de(s, "trucks")) else { return Value::Null };
    let model = modele(s, &cur).0;
    if model.is_empty() { return Value::Null; }
    let choisir = |v: &Unite, genre: &str| accessoires(s, v).into_iter().find(|p| p.contains(&format!("/{genre}/")));
    let (mut moteurs, mut boites) = (BTreeSet::new(), BTreeSet::new());
    if let Some(p) = joueur(s) {
        for id in arr(s.corps(&p), "trucks") {
            let Some(v) = s.unite(id) else { continue };
            if modele(s, &v).0 != model { continue; }
            if let Some(e) = choisir(&v, "engine") { moteurs.insert(e); }
            if let Some(g) = choisir(&v, "transmission") { boites.insert(g); }
        }
    }
    let badge = accessoires(s, &cur).iter().any(|p| p.split('/').any(|x| x == "badge"));
    let names: Map<String, Value> = moteurs.iter().chain(boites.iter()).map(|p| (p.clone(), json!(nom_piece(p)))).collect();
    json!({ "model": model, "engine": choisir(&cur, "engine"), "transmission": choisir(&cur, "transmission"),
        "engines": moteurs, "transmissions": boites, "badge": badge, "names": names })
}

/// Résumé des outils pour l'interface (`Tools.overview`).
pub fn apercu(s: &Sii) -> Value {
    let eco = s.premiere("economy").map(|e| s.corps(&e));
    json!({
        "trucks": vehicules(s, "trucks"), "buses": vehicules(s, "buses"), "trailers": remorques(s), "attached": attelee(s),
        "garages": garages(s), "cities": villes(s).len(), "parts": pieces(s),
        "dealers": eco.map_or(0, |b| arr(b, "unlocked_dealers").len()),
        "recruitments": eco.map_or(0, |b| arr(b, "unlocked_recruitments").len()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    pub const SAVE: &str = include_str!("../essais/sauvegarde.sii");

    #[test]
    fn lecture_camion_remorque_flotte() {
        let s = Sii::new(SAVE);
        let o = apercu(&s);
        let t = o["trucks"].as_array().unwrap();
        assert_eq!(t.len(), 3);
        let cur = t.iter().find(|x| x["current"] == true).unwrap();
        assert_eq!(cur["id"], "_nameless.400");
        assert_eq!(cur["brand"], "Scania");
        assert_eq!(cur["model"], "S 2016");
        assert_eq!(cur["plate"], "AB 123 CD");
        assert_eq!(cur["country"], "france");
        assert_eq!(cur["garage"], "paris");
        assert!((cur["wear"].as_f64().unwrap() - 0.5).abs() < 1e-6);
        assert_eq!(cur["odometer"], 120000);
        assert_eq!(o["attached"]["parts"], 2);
        assert_eq!(o["attached"]["cargoMass"], json!([20000, 15000]));
        assert_eq!(o["attached"]["restricted"], true);
        assert_eq!(o["attached"]["owned"], false);
        assert_eq!(o["attached"]["bodyMass"], 6000);
        assert_eq!(o["garages"], json!({ "total": 3, "owned": 2, "tiny": 1, "small": 1, "large": 0 }));
        assert_eq!(o["cities"], 3);
        assert_eq!(o["dealers"], 1);
        assert_eq!(o["recruitments"], 0);
        let r = o["trailers"].as_array().unwrap();
        assert_eq!(r.len(), 1);
        assert_eq!(r[0]["restricted"], false);
        assert_eq!(r[0]["wear"], 0.4);
    }

    #[test]
    fn pieces_du_meme_modele() {
        let s = Sii::new(SAVE);
        let p = pieces(&s);
        assert_eq!(p["model"], "scania.s_2016");
        assert_eq!(p["badge"], true);
        assert_eq!(p["engines"].as_array().unwrap().len(), 2);
        assert_eq!(p["transmissions"].as_array().unwrap().len(), 2);
        assert_eq!(p["engine"], "/def/vehicle/truck/scania.s_2016/engine/dc13_500.sii");
        assert_eq!(p["names"]["/def/vehicle/truck/scania.s_2016/engine/dc16_770.sii"], "DC16 770");
    }

    #[test]
    fn sans_joueur_ni_economie() {
        let s = Sii::new("SiiNunit\n{\n}\n");
        let o = apercu(&s);
        assert_eq!(o["trucks"], json!([]));
        assert_eq!(o["parts"], Value::Null);
        assert_eq!(o["cities"], 0);
    }
}
