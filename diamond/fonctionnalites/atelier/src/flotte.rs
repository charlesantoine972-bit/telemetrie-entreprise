//! Flotte du joueur (lecture seule, port de src/save-tools.js) : camions, cars, remorques, remorque attelée.
use crate::nombres::{arrondi, float_sii, max_js, nombre, number_ou_0};
use crate::outils::{actuel, joueur, modele, non_nul};
use crate::sii::{arr, contient, dec_str, est_nul, get, has, Sii, Unite};
use serde_json::{json, Map, Value};

const USURES: [&str; 4] = ["engine_wear", "transmission_wear", "cabin_wear", "chassis_wear"];

fn avec_modele(o: &mut Map<String, Value>, s: &Sii, v: &Unite) {
    let (code, brand, model) = modele(s, v);
    o.insert("code".into(), json!(code));
    o.insert("brand".into(), json!(brand));
    o.insert("model".into(), json!(model));
}

fn garage_de(s: &Sii, id: &str) -> Option<String> {
    s.de_type("garage").find(|g| {
        let b = s.corps(g);
        contient(&arr(b, "vehicles"), id) || contient(&arr(b, "trailers"), id)
    }).map(|g| g.id.strip_prefix("garage.").unwrap_or(g.id).to_string())
}

fn usure_max(corps: &str, cles: &[&str]) -> f64 {
    let mut w = 0.0;
    for k in cles { if let Some(v) = get(corps, k) { w = max_js(w, float_sii(Some(v))); } }
    for v in arr(corps, "wheels_wear") { w = max_js(w, float_sii(v)); }
    w
}

pub(crate) fn plaque(v: Option<&str>) -> (String, String) {
    let t = dec_str(Some(v.unwrap_or("")));
    let texte = t.split('|').next().unwrap_or("");
    // Balises « <…> » retirées (couleur de la plaque), comme `replace(/<[^>]*>/g, '')`
    let mut propre = String::new();
    let mut reste = texte;
    while let Some(i) = reste.find('<') {
        let Some(j) = reste[i..].find('>') else { break };
        propre.push_str(&reste[..i]);
        reste = &reste[i + j + 1..];
    }
    propre.push_str(reste);
    let pays = t.rfind('|').map_or(String::new(), |i| t[i + 1..].to_string());
    (propre.trim().to_string(), pays)
}

/// Flotte : `trucks` (camions) ou `buses` (cars du DLC Coaches).
pub fn vehicules(s: &Sii, cle: &str) -> Vec<Value> {
    let Some(p) = joueur(s) else { return vec![] };
    let cur = actuel(s).camion;
    arr(s.corps(&p), cle).into_iter().flatten().filter(|v| !est_nul(Some(v))).filter_map(|id| {
        let v = s.unite(Some(id))?;
        let b = s.corps(&v);
        let (pl, pays) = plaque(get(b, "license_plate"));
        let mut o = Map::new();
        o.insert("id".into(), json!(id));
        avec_modele(&mut o, s, &v);
        o.insert("plate".into(), json!(pl));
        o.insert("country".into(), json!(pays));
        o.insert("odometer".into(), nombre(arrondi(float_sii(get(b, "odometer")))));
        o.insert("fuel".into(), nombre(float_sii(get(b, "fuel_relative"))));
        o.insert("wear".into(), nombre(usure_max(b, &USURES)));
        o.insert("garage".into(), json!(garage_de(s, id)));
        o.insert("current".into(), json!(Some(id) == cur));
        Some(Value::Object(o))
    }).collect()
}

/// Remorque puis ses remorques esclaves (doubles, triples), sans boucle infinie.
pub fn chaine<'a>(s: &Sii<'a>, id: Option<&'a str>) -> Vec<Unite<'a>> {
    let mut out: Vec<Unite> = Vec::new();
    let mut id = id;
    while let Some(i) = non_nul(id) {
        if out.iter().any(|u| u.id == i) { break; }
        let Some(t) = s.unite(Some(i)) else { break };
        out.push(t);
        id = get(s.corps(&t), "slave_trailer");
    }
    out
}

fn definition<'a>(s: &Sii<'a>, t: &Unite) -> Option<Unite<'a>> { s.unite(get(s.corps(t), "trailer_definition")) }

fn restreinte(s: &Sii, def: Option<Unite>) -> bool {
    def.is_some_and(|d| number_ou_0(get(s.corps(&d), "country_validity")) > 0.0)
}

pub fn remorques(s: &Sii) -> Vec<Value> {
    let Some(p) = joueur(s) else { return vec![] };
    let cur = actuel(s).remorque;
    arr(s.corps(&p), "trailers").into_iter().flatten().filter(|v| !est_nul(Some(v))).filter_map(|id| {
        let t = s.unite(Some(id))?;
        let b = s.corps(&t);
        let ch = chaine(s, Some(id));
        let (pl, pays) = plaque(get(b, "license_plate"));
        let usure = ch.iter().map(|c| usure_max(s.corps(c), &["trailer_body_wear", "chassis_wear"])).fold(f64::NEG_INFINITY, max_js);
        let mut o = Map::new();
        o.insert("id".into(), json!(id));
        avec_modele(&mut o, s, &t);
        o.insert("plate".into(), json!(pl));
        o.insert("country".into(), json!(pays));
        o.insert("cargoMass".into(), nombre(arrondi(float_sii(get(b, "cargo_mass")))));
        o.insert("parts".into(), json!(ch.len()));
        o.insert("wear".into(), nombre(usure));
        o.insert("restricted".into(), json!(restreinte(s, definition(s, &t))));
        o.insert("garage".into(), json!(garage_de(s, id)));
        o.insert("current".into(), json!(Some(id) == cur));
        Some(Value::Object(o))
    }).collect()
}

/// Remorque attelée (même une remorque de mission qui n'est pas au joueur).
pub(crate) fn attelee(s: &Sii) -> Value {
    let Some(id) = actuel(s).remorque else { return Value::Null };
    let ch = chaine(s, Some(id));
    let Some(tete) = ch.first() else { return Value::Null };
    let def = definition(s, tete);
    let masse = |k: &str| def.filter(|d| has(s.corps(d), k)).map_or(Value::Null, |d| nombre(arrondi(float_sii(get(s.corps(&d), k)))));
    let owned = joueur(s).is_some_and(|p| contient(&arr(s.corps(&p), "trailers"), id));
    let mut o = Map::new();
    o.insert("id".into(), json!(id));
    o.insert("parts".into(), json!(ch.len()));
    avec_modele(&mut o, s, tete);
    o.insert("cargoMass".into(), Value::Array(ch.iter().map(|c| nombre(arrondi(float_sii(get(s.corps(c), "cargo_mass"))))).collect()));
    o.insert("bodyMass".into(), masse("body_mass"));
    o.insert("chassisMass".into(), masse("chassis_mass"));
    o.insert("restricted".into(), json!(restreinte(s, def)));
    o.insert("plate".into(), json!(plaque(get(s.corps(tete), "license_plate")).0));
    o.insert("owned".into(), json!(owned));
    Value::Object(o)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::essais::SAVE;
    use crate::outils::{actuel, pieces};

    #[test]
    fn cars_et_car_conduit() {
        let s = Sii::new(SAVE);
        let b = vehicules(&s, "buses");
        assert_eq!(b.len(), 1);
        assert_eq!(b[0]["brand"], "Iveco");
        assert_eq!(b[0]["current"], false);
        assert_eq!(b[0]["country"], "hungary");
        let sur_car = SAVE.replace(" vehicle: _nameless.400", " vehicle: _nameless.960");
        let s2 = Sii::new(&sur_car);
        assert_eq!(vehicules(&s2, "buses")[0]["current"], true);
        assert_eq!(pieces(&s2), Value::Null);
    }

    #[test]
    fn plaque_avec_couleur_et_ancien_format() {
        assert_eq!(plaque(Some("\"<color value=ff3d8aff>TCH 01|france\"")), ("TCH 01".into(), "france".into()));
        assert_eq!(plaque(Some("\"a<b\"")), ("a<b".into(), String::new()));
        let ancien = SAVE.replace(" assigned_vehicles: _nameless.900\n", " my_truck: _nameless.500\n");
        let s = Sii::new(&ancien);
        assert_eq!(actuel(&s).camion, Some("_nameless.500"));
        assert_eq!(attelee(&s), Value::Null);
    }
}
