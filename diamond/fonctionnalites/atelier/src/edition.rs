//! Modification des sauvegardes (`atelier.apply`) : port de `applyToText` / `apply` (src/save-editor.js) et des
//! 22 outils de src/save-tools.js. Même texte écrit que la version classique (comparé dans les tests au résultat
//! du JS, voir essais/edition-attendue.json), avec trois corrections :
//! - S10 : chaque nombre est vérifié (nombre fini, dans des bornes) AVANT toute écriture ; sinon message clair ;
//! - S17 : les valeurs sont collées telles quelles (un « $ » reste un « $ ») ;
//! - écriture atomique de game.sii, info.sii et profile.sii, après une copie « Avant modification ».
//! Fonctions pures sur le texte : `appliquer_texte(texte, modifs)` → (nouveau texte, compte rendu).
use crate::analyse::controler_texte;
use crate::dechiffrer::lire_sii;
use crate::fichiers::ecrire_atomique;
use crate::flotte::chaine;
use crate::nombres::{float_sii, number_ou_0};
use crate::outils::{actuel, joueur, non_nul, pieces, villes};
use crate::sii::{arr, contient, enc_str, est_nul, get, has, set, verifier_nom, Sii, Unite};
use crate::{nom_sur, Atelier, Resultat, COMPETENCES_CAMION, COMPETENCES_CAR};
use regex::Regex;
use serde_json::{json, Map, Value};
use std::sync::OnceLock;

type R<T> = Result<T, String>;

/// Clés acceptées dans `edits` (mêmes noms que la version classique).
pub const CLES: [&str; 33] = [
    "profileName", "companyName", "money", "xp", "busXp", "skills", "coachSkills", "visitAllCities", "discoverBusStops",
    "repairAll", "refuelAll",
    "truckRepair", "trailerRepair", "truckFuel", "truckKm", "truckPlate", "trailerPlate", "playerTruck", "playerTrailer",
    "cargoMass", "trailerDefMass", "unlockTrailer", "garages", "unlockDealers", "unlockRecruitments", "teleport",
    "truckEngine", "truckTransmission", "removeBadge", "busRepair", "busFuel", "busKm", "busPlate",
];

// ---------------------------------------------------------------- nombres vérifiés (S10)

/// Nombre envoyé par l'interface : nombre JSON ou texte numérique ; refus de tout le reste (NaN, texte, vide).
fn nombre(v: &Value, libelle: &str, min: f64, max: f64) -> R<f64> {
    let n = match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) if !s.trim().is_empty() => s.trim().replace(',', ".").parse::<f64>().ok(),
        _ => None,
    };
    match n {
        Some(x) if x.is_finite() && x >= min && x <= max => Ok(x),
        Some(x) if x.is_finite() => Err(format!("{libelle} : valeur hors limites ({} à {}).", fr(min), fr(max))),
        _ => Err(format!("{libelle} : nombre invalide.")),
    }
}
fn entier(v: &Value, libelle: &str, min: f64, max: f64) -> R<i64> { Ok(arrondi_js(nombre(v, libelle, min, max)?) as i64) }
fn fr(n: f64) -> String { crate::nombres::fr(n) }
/// `Math.round` de JavaScript.
fn arrondi_js(x: f64) -> f64 { crate::nombres::arrondi(x) }
/// Écriture d'un décimal comme `fnum` du JS (3 décimales au plus).
fn fnum(n: f64) -> String { let r = arrondi_js(n * 1000.0) / 1000.0; if r == 0.0 { "0".into() } else { format!("{r}") } }
/// Vrai pour une valeur « demandée » : ni absente, ni null, ni false (comme le filtre de saveApply).
fn demande(v: Option<&Value>) -> Option<&Value> { v.filter(|x| !x.is_null() && **x != Value::Bool(false)) }
fn texte(v: &Value) -> String { match v { Value::String(s) => s.clone(), Value::Number(n) => n.to_string(), _ => String::new() } }

// ---------------------------------------------------------------- outils sur le texte

/// Remplacements de blocs entiers, appliqués du dernier au premier pour garder les positions valides.
struct Patch { debut: usize, fin: usize, corps: String }

/// Un seul passage sur le texte (un game.sii fait 10 à 30 Mo : recopier tout le texte à chaque bloc serait trop
/// lent avec des milliers de véhicules). Les blocs ne se chevauchent jamais.
fn patcher(texte: &str, mut ch: Vec<Patch>) -> String {
    ch.sort_by_key(|c| c.debut);
    let mut t = String::with_capacity(texte.len() + ch.iter().map(|c| c.corps.len()).sum::<usize>());
    let mut pos = 0;
    for c in ch {
        if c.debut < pos { continue; }   // chevauchement (impossible avec des blocs distincts) : ignoré
        t.push_str(&texte[pos..c.debut]);
        t.push_str(&c.corps);
        pos = c.fin;
    }
    t.push_str(&texte[pos..]);
    t
}
fn remplace(u: &Unite, corps: String) -> Patch { Patch { debut: u.debut, fin: u.fin, corps } }

/// `setArr` du JS : enlève les lignes ` cle[i]: …` (et leur retour à la ligne), puis remplace ` cle: <n>` par le
/// nouveau nombre suivi des éléments. Liste inchangée si la ligne ` cle: <n>` manque (comme le JS).
fn set_arr(corps: &str, cle: &str, liste: &[String]) -> String {
    let lignes: Vec<&str> = corps.split('\n').collect();
    let dernier = lignes.len() - 1;
    let element = |l: &str| l.strip_prefix(' ').and_then(|r| r.strip_prefix(cle)).and_then(|r| r.strip_prefix('['))
        .and_then(|r| r.split_once("]: ")).is_some_and(|(i, _)| !i.is_empty() && i.bytes().all(|b| b.is_ascii_digit()));
    let mut sans = String::with_capacity(corps.len());
    for (i, l) in lignes.iter().enumerate() {
        if element(l) { continue; }
        sans.push_str(l);
        if i < dernier { sans.push('\n'); }
    }
    let tete = format!(" {cle}: ");
    let mut pos = 0;
    for l in sans.split('\n') {
        if let Some(n) = l.strip_prefix(&tete) {
            if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) {
                let mut nouveau = format!(" {cle}: {}", liste.len());
                for (i, v) in liste.iter().enumerate() { nouveau.push_str(&format!("\n {cle}[{i}]: {v}")); }
                return format!("{}{}{}", &sans[..pos], nouveau, &sans[pos + l.len()..]);
            }
        }
        pos += l.len() + 1;
    }
    sans
}

/// Remplace la valeur de la ligne `[i]` d'une liste (première occurrence), comme `replace(/^ cle\[i\]: .*$/m, …)`.
fn set_element(corps: &str, cle: &str, i: usize, valeur: &str) -> String { set(corps, &format!("{cle}[{i}]"), valeur) }

fn rx(cell: &'static OnceLock<Regex>, motif: &str) -> &'static Regex { cell.get_or_init(|| Regex::new(motif).expect("motif valide")) }

/// Réparation d'un bloc : usures et dégâts de cargaison remis à 0.
fn reparer_corps(corps: &str) -> String {
    static USURE: OnceLock<Regex> = OnceLock::new();
    static ROUES: OnceLock<Regex> = OnceLock::new();
    static CARGO: OnceLock<Regex> = OnceLock::new();
    let a = rx(&USURE, r"(?m)^( (?:engine|transmission|cabin|chassis|trailer_body)_wear(?:_unfixable)?: )[^\n]*$");
    let b = rx(&ROUES, r"(?m)^( wheels_wear(?:_unfixable)?\[\d+\]: )[^\n]*$");
    let c = rx(&CARGO, r"(?m)^( cargo_damage: )[^\n]*$");
    let zero = |caps: &regex::Captures| format!("{}0", &caps[1]);
    let t = a.replace_all(corps, zero);
    let t = b.replace_all(&t, zero);
    c.replace_all(&t, zero).into_owned()
}

fn joueur_corps<'a>(s: &Sii<'a>) -> R<(Unite<'a>, &'a str)> {
    let p = joueur(s).ok_or("Bloc joueur introuvable.")?;
    Ok((p, s.corps(&p)))
}

/// Véhicule conduit s'il est dans la liste (`trucks` ou `buses`).
fn actuel_de<'a>(s: &Sii<'a>, cle: &str) -> Option<&'a str> {
    let id = actuel(s).camion?;
    let p = joueur(s)?;
    contient(&arr(s.corps(&p), cle), id).then_some(id)
}

fn genre(cle: &str) -> (&'static str, &'static str) {
    if cle == "buses" { ("Aucun car dans ta flotte.", "Tu ne conduis pas un de tes cars en ce moment.") }
    else { ("Aucun camion dans ta flotte.", "Tu ne conduis pas un de tes camions en ce moment.") }
}

fn ids_cibles<'a>(s: &Sii<'a>, tous: bool, cle: &str) -> R<Vec<Option<&'a str>>> {
    if tous { let (_, pb) = joueur_corps(s)?; Ok(arr(pb, cle)) } else { Ok(vec![actuel_de(s, cle)]) }
}

/// Enlève les doublons (un même bloc modifié deux fois abîmerait le texte).
fn uniques<'a>(l: Vec<Unite<'a>>) -> Vec<Unite<'a>> {
    let mut vus = std::collections::HashSet::new();
    l.into_iter().filter(|u| vus.insert(u.debut)).collect()
}

// ---------------------------------------------------------------- outils (src/save-tools.js)

fn reparer_vehicules(t: &str, tous: bool, cle: &str) -> R<(String, usize)> {
    let s = Sii::new(t);
    let l = uniques(ids_cibles(&s, tous, cle)?.into_iter().filter_map(|id| s.unite(non_nul(id))).collect());
    if l.is_empty() { let (aucun, pas) = genre(cle); return Err(if tous { aucun } else { pas }.into()); }
    let n = l.len();
    Ok((patcher(t, l.iter().map(|u| remplace(u, reparer_corps(s.corps(u)))).collect()), n))
}

fn reparer_remorques(t: &str, tous: bool) -> R<(String, usize)> {
    let s = Sii::new(t);
    let ids: Vec<Option<&str>> = if tous { arr(joueur_corps(&s)?.1, "trailers") } else { vec![actuel(&s).remorque] };
    let l = uniques(ids.into_iter().filter(|v| !est_nul(*v)).flat_map(|id| chaine(&s, id)).collect());
    if l.is_empty() { return Err(if tous { "Aucune remorque dans ta flotte." } else { "Aucune remorque attelée." }.into()); }
    let n = l.len();
    Ok((patcher(t, l.iter().map(|u| remplace(u, reparer_corps(s.corps(u)))).collect()), n))
}

fn carburant(t: &str, tous: bool, niveau: f64, cle: &str) -> R<(String, usize)> {
    let s = Sii::new(t);
    let l = uniques(ids_cibles(&s, tous, cle)?.into_iter().filter_map(|id| s.unite(non_nul(id))).filter(|u| has(s.corps(u), "fuel_relative")).collect());
    if l.is_empty() { let (aucun, pas) = genre(cle); return Err(if tous { aucun } else { pas }.into()); }
    let n = l.len();
    Ok((patcher(t, l.iter().map(|u| remplace(u, set(s.corps(u), "fuel_relative", &fnum(niveau)))).collect()), n))
}

fn kilometrage(t: &str, km: i64, cle: &str) -> R<String> {
    let s = Sii::new(t);
    let u = s.unite(actuel_de(&s, cle)).ok_or(genre(cle).1)?;
    let mut b = s.corps(&u).to_string();
    for k in ["odometer", "integrity_odometer", "trip_distance_km"] { if has(&b, k) { b = set(&b, k, &km.to_string()); } }
    if has(&b, "odometer_float_part") { b = set(&b, "odometer_float_part", "0"); }
    let mut ch = vec![remplace(&u, b)];
    // Journal de rentabilité du camion (même rang que le camion dans player.trucks) : distance cumulée
    if cle == "trucks" {
        let (_, pb) = joueur_corps(&s)?;
        let camions = arr(pb, "trucks");
        if let Some(i) = camions.iter().position(|v| *v == actuel(&s).camion && v.is_some()) {
            if let Some(log) = s.unite(arr(pb, "truck_profit_logs").get(i).copied().flatten()) {
                let mut lb = s.corps(&log).to_string();
                if has(&lb, "acc_distance_on_job") { lb = set(&lb, "acc_distance_on_job", &km.to_string()); }
                if has(&lb, "acc_distance_free") { lb = set(&lb, "acc_distance_free", "0"); }
                ch.push(remplace(&log, lb));
            }
        }
    }
    Ok(patcher(t, ch))
}

/// Plaque : texte (12 caractères au plus), couleur facultative (#rrggbb → AABBGGRR), pays d'origine conservé.
fn valeur_plaque(ancienne: Option<&str>, plaque: &str, couleur: Option<&str>) -> R<String> {
    let plaque = plaque.trim();
    if plaque.is_empty() { return Err("La plaque ne peut pas être vide.".into()); }
    if plaque.encode_utf16().count() > 12 { return Err("Plaque : 12 caractères maximum.".into()); }
    if plaque.chars().any(|c| "<>|\"\\".contains(c)) { return Err("Plaque : les caractères < > | \" et \\ sont interdits.".into()); }
    let pays = crate::flotte::plaque(ancienne).1;
    let mut t = plaque.to_string();
    if let Some(c) = couleur {
        let h = c.strip_prefix('#').unwrap_or(c);
        if h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit()) {
            t = format!("<color value=ff{}{}{}>{plaque}", &h[4..6], &h[2..4], &h[0..2]);
        }
    }
    Ok(enc_str(&if pays.is_empty() { t } else { format!("{t}|{pays}") }))
}

fn plaque(t: &str, genre_v: &str, p: &Value) -> R<String> {
    let s = Sii::new(t);
    let (id, absent) = match genre_v {
        "trailer" => (actuel(&s).remorque, "Aucune remorque attelée."),
        "bus" => (actuel_de(&s, "buses"), genre("buses").1),
        _ => (actuel_de(&s, "trucks"), genre("trucks").1),
    };
    let u = s.unite(id).filter(|u| has(s.corps(u), "license_plate")).ok_or(absent)?;
    let b = s.corps(&u);
    let v = valeur_plaque(get(b, "license_plate"), &texte(&p["text"]), p["color"].as_str())?;
    Ok(patcher(t, vec![remplace(&u, set(b, "license_plate", &v))]))
}

/// Changer de camion sans passer par le garage : le chauffeur du joueur prend la place de celui du nouveau camion.
fn changer_camion(t: &str, nouveau: &str) -> R<(String, String)> {
    let s = Sii::new(t);
    let (p, pb) = joueur_corps(&s)?;
    if !contient(&arr(pb, "trucks"), nouveau) || s.unite(Some(nouveau)).is_none() { return Err("Ce camion n'est pas dans ta flotte.".into()); }
    let cur = actuel(&s).camion;
    if cur == Some(nouveau) { return Err("C'est déjà ton camion.".into()); }
    let garages: Vec<Unite> = s.de_type("garage").collect();
    let ou = |id: &str| garages.iter().find_map(|g| arr(s.corps(g), "vehicles").iter().position(|v| *v == Some(id)).map(|i| (*g, i)));
    let a = cur.and_then(ou);
    let b = ou(nouveau).ok_or("Garage du nouveau camion introuvable.")?;
    let mut ch = Vec::new();
    if let Some(a) = a {
        let pilote = |g: &Unite, i: usize| arr(s.corps(g), "drivers").get(i).copied().flatten().unwrap_or("null").to_string();
        let (d_a, d_b) = (pilote(&a.0, a.1), pilote(&b.0, b.1));
        if a.0.debut == b.0.debut {
            let corps = set_element(&set_element(s.corps(&a.0), "drivers", a.1, &d_b), "drivers", b.1, &d_a);
            ch.push(remplace(&a.0, corps));
        } else {
            ch.push(remplace(&a.0, set_element(s.corps(&a.0), "drivers", a.1, &d_b)));
            ch.push(remplace(&b.0, set_element(s.corps(&b.0), "drivers", b.1, &d_a)));
        }
    }
    let ville = b.0.id.strip_prefix("garage.").unwrap_or(b.0.id).to_string();
    let mut nb = pb.to_string();
    if has(&nb, "hq_city") { nb = set(&nb, "hq_city", &ville); }
    for k in ["my_truck", "assigned_truck"] { if has(&nb, k) && !est_nul(get(&nb, k)) { nb = set(&nb, k, nouveau); } }
    ch.push(remplace(&p, nb));
    if let Some(cur) = cur {
        for pv in s.de_type("player_vehicles") { if get(s.corps(&pv), "vehicle") == Some(cur) { ch.push(remplace(&pv, set(s.corps(&pv), "vehicle", nouveau))); } }
    }
    Ok((patcher(t, ch), ville))
}

fn changer_remorque(t: &str, nouvelle: &str) -> R<String> {
    let s = Sii::new(t);
    let (p, pb) = joueur_corps(&s)?;
    if !contient(&arr(pb, "trailers"), nouvelle) || s.unite(Some(nouvelle)).is_none() { return Err("Cette remorque n'est pas dans ta flotte.".into()); }
    let camion = actuel(&s).camion;
    let mut ch = Vec::new();
    let mut n = 0;
    if let Some(c) = camion {
        for pv in s.de_type("player_vehicles") {
            let b = s.corps(&pv);
            if get(b, "vehicle") == Some(c) && has(b, "trailer") { ch.push(remplace(&pv, set(b, "trailer", nouvelle))); n += 1; }
        }
    }
    let mut nb = pb.to_string();
    for k in ["my_trailer", "assigned_trailer"] { if has(&nb, k) { nb = set(&nb, k, nouvelle); n += 1; } }
    if nb != pb { ch.push(remplace(&p, nb)); }
    if n == 0 { return Err("Impossible de trouver l'attelage du joueur dans cette sauvegarde.".into()); }
    Ok(patcher(t, ch))
}

/// Accessoires d'un véhicule : (id, bloc, chemin).
fn accessoires<'a>(s: &Sii<'a>, v: &Unite) -> Vec<(&'a str, Unite<'a>, String)> {
    arr(s.corps(v), "accessories").into_iter().flatten().filter_map(|id| {
        let a = s.unite(Some(id))?;
        Some((id, a, get(s.corps(&a), "data_path").unwrap_or("").replace('"', "")))
    }).collect()
}

fn changer_piece(t: &str, genre_p: &str, chemin: &str) -> R<String> {
    let s = Sii::new(t);
    let info = pieces(&s);
    if info.is_null() { return Err("Aucun camion attribué à ton chauffeur.".into()); }
    let liste = &info[if genre_p == "engine" { "engines" } else { "transmissions" }];
    if !liste.as_array().is_some_and(|l| l.iter().any(|x| x == chemin)) { return Err("Pièce non disponible pour ce modèle.".into()); }
    let cur = s.unite(actuel_de(&s, "trucks")).ok_or("Aucun camion attribué à ton chauffeur.")?;
    let (_, acc, _) = accessoires(&s, &cur).into_iter().find(|(_, _, p)| p.contains(&format!("/{genre_p}/"))).ok_or("Pièce actuelle introuvable.")?;
    Ok(patcher(t, vec![remplace(&acc, set(s.corps(&acc), "data_path", &format!("\"{chemin}\"")))]))
}

fn retirer_badge(t: &str) -> R<String> {
    let s = Sii::new(t);
    let cur = s.unite(actuel_de(&s, "trucks")).ok_or("Aucun camion attribué à ton chauffeur.")?;
    let badges: Vec<_> = accessoires(&s, &cur).into_iter().filter(|(_, _, p)| p.split('/').any(|x| x == "badge")).collect();
    if badges.is_empty() { return Err("Ce camion n'a pas de badge.".into()); }
    let garder: Vec<String> = arr(s.corps(&cur), "accessories").into_iter().flatten().filter(|id| !badges.iter().any(|b| b.0 == *id)).map(String::from).collect();
    let mut ch = vec![remplace(&cur, set_arr(s.corps(&cur), "accessories", &garder))];
    for (_, u, _) in &badges {
        let mut fin = (u.fin + 2).min(t.len());
        if t.as_bytes().get(fin) == Some(&b'\n') { fin += 1; }
        ch.push(Patch { debut: u.debut, fin, corps: String::new() });
    }
    Ok(patcher(t, ch))
}

fn masse_cargaison(t: &str, masse: i64, esclaves: bool, partout: bool) -> R<(String, usize)> {
    let s = Sii::new(t);
    let l: Vec<Unite> = if partout {
        let l: Vec<Unite> = s.de_type("trailer").filter(|u| { let b = s.corps(u); has(b, "cargo_mass") && float_sii(get(b, "cargo_mass")) > 0.0 }).collect();
        if l.is_empty() { return Err("Aucune remorque chargée dans la sauvegarde.".into()); }
        l
    } else {
        let ch = chaine(&s, actuel(&s).remorque);
        if ch.is_empty() { return Err("Aucune remorque attelée.".into()); }
        let l: Vec<Unite> = ch.into_iter().take(if esclaves { usize::MAX } else { 1 }).filter(|u| has(s.corps(u), "cargo_mass")).collect();
        if l.is_empty() { return Err("Cette remorque n'a pas de cargaison.".into()); }
        l
    };
    let n = l.len();
    Ok((patcher(t, l.iter().map(|u| remplace(u, set(s.corps(u), "cargo_mass", &masse.to_string()))).collect()), n))
}

fn masse_a_vide(t: &str, caisse: Option<i64>, chassis: Option<i64>) -> R<String> {
    let s = Sii::new(t);
    let ch = chaine(&s, actuel(&s).remorque);
    let tete = ch.first().ok_or("Aucune remorque attelée.")?;
    let def = s.unite(get(s.corps(tete), "trailer_definition")).ok_or("Définition de la remorque introuvable.")?;
    let mut b = s.corps(&def).to_string();
    for (k, v) in [("body_mass", caisse), ("chassis_mass", chassis)] { if let Some(v) = v { if has(&b, k) { b = set(&b, k, &v.to_string()); } } }
    Ok(patcher(t, vec![remplace(&def, b)]))
}

fn autoriser_remorque(t: &str) -> R<String> {
    let s = Sii::new(t);
    let ch = chaine(&s, actuel(&s).remorque);
    if ch.is_empty() { return Err("Aucune remorque attelée.".into()); }
    let mut faits = std::collections::HashSet::new();
    let mut l = Vec::new();
    for r in &ch {
        let Some(def) = s.unite(get(s.corps(r), "trailer_definition")) else { continue };
        if !faits.insert(def.debut) { continue; }
        let mut b = s.corps(&def).to_string();
        if has(&b, "country_validity") { b = set_arr(&b, "country_validity", &[]); }
        if has(&b, "source_name") { b = set(&b, "source_name", "null"); }
        l.push(remplace(&def, b));
    }
    if l.is_empty() { return Err("Définition de la remorque introuvable.".into()); }
    Ok(patcher(t, l))
}

/// Garages : statut 6 = petit (1 place), 2 = moyen (3), 3 = grand (5). Seuls les garages vides sont achetés ou
/// agrandis ; un garage n'est jamais réduit.
fn acheter_garages(t: &str, statut: i64) -> R<(String, usize)> {
    let places = match statut { 6 => 1, 2 => 3, 3 => 5, _ => return Err("Taille de garage inconnue.".into()) };
    let rang = |s: i64| match s { 0 | 1 => Some(0), 6 => Some(1), 2 => Some(2), 3 => Some(3), _ => None };
    let s = Sii::new(t);
    let occupe = |b: &str, k: &str| arr(b, k).iter().any(|v| !est_nul(*v));
    let nuls = vec!["null".to_string(); places];
    let l: Vec<Patch> = s.de_type("garage").filter_map(|g| {
        let b = s.corps(&g);
        let cur = number_ou_0(get(b, "status")) as i64;
        if rang(cur).is_some_and(|r| r >= rang(statut).unwrap_or(0)) { return None; }
        if occupe(b, "vehicles") || occupe(b, "drivers") || occupe(b, "trailers") { return None; }
        let nb = set_arr(&set_arr(&set(b, "status", &statut.to_string()), "vehicles", &nuls), "drivers", &nuls);
        Some(remplace(&g, nb))
    }).collect();
    let n = l.len();
    Ok((patcher(t, l), n))
}

fn debloquer_liste(t: &str, cle: &str) -> R<String> {
    let s = Sii::new(t);
    let eco = s.premiere("economy").filter(|e| has(s.corps(e), cle)).ok_or_else(|| format!("Liste « {cle} » introuvable dans la sauvegarde."))?;
    let b = s.corps(&eco);
    let mut tout: Vec<String> = Vec::new();
    for v in arr(b, cle).into_iter().filter(|v| !est_nul(*v)).flatten().map(String::from).chain(villes(&s)) {
        if !tout.contains(&v) { tout.push(v); }
    }
    Ok(patcher(t, vec![remplace(&eco, set_arr(b, cle, &tout))]))
}

/// Nombre écrit comme `String(n)` en JavaScript (entiers sans « .0 »).
fn js(n: &Value) -> String {
    match n.as_f64() { Some(x) if x == x.trunc() && x.abs() < 1e21 => format!("{}", x as i64), Some(x) => format!("{x}"), None => "0".into() }
}

fn teleporter(t: &str, cam: &Value) -> R<String> {
    let s = Sii::new(t);
    let camion = actuel(&s).camion.ok_or("Aucun camion attribué à ton chauffeur.")?;
    let r = |i: usize| js(&cam["rot"][i]);
    let place = format!("({}, {}, {}) ({}; {}, {}, {})", js(&cam["x"]), js(&cam["y"]), js(&cam["z"]), r(0), r(1), r(2), r(3));
    let mut l = Vec::new();
    for pv in s.de_type("player_vehicles") {
        let b = s.corps(&pv);
        if get(b, "vehicle") != Some(camion) || !has(b, "stored_vehicle_placement") { continue; }
        let mut nb = set(b, "stored_vehicle_placement", &place);
        let n = arr(&nb, "stored_trailer_placements").len();
        if n > 0 {
            nb = set_arr(&nb, "stored_trailer_placements", &vec![place.clone(); n]);
            if has(&nb, "stored_trailer_attached") { nb = set(&nb, "stored_trailer_attached", "true"); }
        }
        l.push(remplace(&pv, nb));
    }
    if l.is_empty() { return Err("Position du camion introuvable dans cette sauvegarde (format trop ancien).".into()); }
    Ok(patcher(t, l))
}

// ---------------------------------------------------------------- lot complet (applyToText + applyTools)

fn cible(v: &Value) -> bool { v.as_str() != Some("current") }   // true = tous

/// Modifications du bloc economy, de la banque, arrêts de bus, réparation et plein de tout (save-editor.js).
fn economie(texte: &str, e: &Map<String, Value>, rapport: &mut Vec<String>) -> R<String> {
    let s = Sii::new(texte);
    let eco = s.premiere("economy").ok_or("Bloc « economy » introuvable : sauvegarde illisible.")?;
    let mut b = s.corps(&eco).to_string();
    if let Some(v) = demande(e.get("xp")) { b = set(&b, "experience_points", &entier(v, "XP camion", 0.0, 2e9)?.to_string()); rapport.push("XP camion".into()); }
    if let Some(v) = demande(e.get("busXp")) {
        let n = entier(v, "XP car", 0.0, 2e9)?;
        if has(&b, "bus_experience_points") { b = set(&b, "bus_experience_points", &n.to_string()); rapport.push("XP car".into()); }
    }
    if let Some(sk) = demande(e.get("skills")) {
        for (k, lib, max) in COMPETENCES_CAMION {
            if let Some(v) = sk.get(k).filter(|v| !v.is_null()) { b = set(&b, k, &entier(v, lib, 0.0, max as f64)?.to_string()); }
        }
        rapport.push("compétences camion".into());
    }
    if let Some(sk) = demande(e.get("coachSkills")) {
        if has(&b, "long_duty") {
            for (k, lib, max) in COMPETENCES_CAR {
                if let Some(v) = sk.get(k).filter(|v| !v.is_null()) { let n = entier(v, lib, 0.0, max as f64)?; if has(&b, k) { b = set(&b, k, &n.to_string()); } }
            }
            rapport.push("compétences car".into());
        }
    }
    if demande(e.get("visitAllCities")).is_some() {
        let toutes = villes(&s);
        let cur = arr(&b, "visited_cities");
        let cnt = arr(&b, "visited_cities_count");
        let mut paires: Vec<(String, String)> = Vec::new();
        for (i, c) in cur.iter().enumerate() {
            let Some(c) = c else { continue };   // trou dans la liste : ignoré, comme Array.map en JS
            let c = c.to_string();
            let n = cnt.get(i).copied().flatten().unwrap_or("1").to_string();
            if let Some(p) = paires.iter_mut().find(|p| p.0 == c) { p.1 = n; } else { paires.push((c, n)); }
        }
        for c in toutes { if !paires.iter().any(|p| p.0 == c) { paires.push((c, "1".into())); } }
        b = set_arr(&b, "visited_cities", &paires.iter().map(|p| p.0.clone()).collect::<Vec<_>>());
        b = set_arr(&b, "visited_cities_count", &paires.iter().map(|p| p.1.clone()).collect::<Vec<_>>());
        rapport.push("villes visitées".into());
    }
    let mut t = patcher(texte, vec![remplace(&eco, b)]);
    if let Some(v) = demande(e.get("money")) {
        let n = entier(v, "Argent", 0.0, 2e9)?;
        let s = Sii::new(&t);
        let bank = s.premiere("bank").ok_or("Bloc « bank » introuvable : sauvegarde illisible.")?;
        t = patcher(&t, vec![remplace(&bank, set(s.corps(&bank), "money_account", &n.to_string()))]);
        rapport.push("argent".into());
    }
    if demande(e.get("discoverBusStops")).is_some() {
        static ARRETS: OnceLock<Regex> = OnceLock::new();
        let r = rx(&ARRETS, r"(?m)^(bus_stop : [^\n]*\{\n discovered: )false$");
        t = r.replace_all(&t, |c: &regex::Captures| format!("{}true", &c[1])).into_owned();
        rapport.push("arrêts de bus".into());
    }
    let (rep, plein) = (demande(e.get("repairAll")).is_some(), demande(e.get("refuelAll")).is_some());
    if rep || plein {
        for typ in ["vehicle", "trailer"] {
            let s = Sii::new(&t);
            let l: Vec<Patch> = s.de_type(typ).map(|u| {
                let mut c = s.corps(&u).to_string();
                if rep { c = reparer_corps(&c); }
                if plein && typ == "vehicle" { c = set(&c, "fuel_relative", "1"); }
                remplace(&u, c)
            }).collect();
            t = patcher(&t, l);
        }
        if rep { rapport.push("réparation".into()); }
        if plein { rapport.push("plein de carburant".into()); }
    }
    Ok(t)
}

/// Les 22 outils, dans l'ordre de la version classique (`applyTools`).
fn outils(mut t: String, e: &Map<String, Value>, rapport: &mut Vec<String>) -> R<String> {
    let g = |k: &str| demande(e.get(k));
    if let Some(v) = g("playerTruck") { let (n, ville) = changer_camion(&t, &texte(v))?; t = n; rapport.push(format!("camion changé (QG : {ville})")); }
    if let Some(v) = g("playerTrailer") { t = changer_remorque(&t, &texte(v))?; rapport.push("remorque changée".into()); }
    if let Some(v) = g("truckRepair") { let (n, c) = reparer_vehicules(&t, cible(v), "trucks")?; t = n; rapport.push(format!("réparation de {c} camion(s)")); }
    if let Some(v) = g("trailerRepair") { let (n, c) = reparer_remorques(&t, cible(v))?; t = n; rapport.push(format!("réparation de {c} remorque(s)")); }
    if let Some(v) = g("truckFuel") {
        let niveau = nombre(&v["level"], "Niveau de carburant", 0.0, 10.0)?;
        let (n, c) = carburant(&t, cible(&v["target"]), niveau, "trucks")?; t = n; rapport.push(format!("carburant de {c} camion(s)"));
    }
    if let Some(v) = g("truckKm") { t = kilometrage(&t, entier(v, "Kilométrage", 0.0, 9_999_999.0)?, "trucks")?; rapport.push("kilométrage".into()); }
    if let Some(v) = g("truckPlate") { t = plaque(&t, "truck", v)?; rapport.push("plaque du camion".into()); }
    if let Some(v) = g("trailerPlate") { t = plaque(&t, "trailer", v)?; rapport.push("plaque de la remorque".into()); }
    if let Some(v) = g("busRepair") { let (n, c) = reparer_vehicules(&t, cible(v), "buses")?; t = n; rapport.push(format!("réparation de {c} car(s)")); }
    if let Some(v) = g("busFuel") {
        let niveau = nombre(&v["level"], "Niveau de carburant", 0.0, 10.0)?;
        let (n, c) = carburant(&t, cible(&v["target"]), niveau, "buses")?; t = n; rapport.push(format!("carburant de {c} car(s)"));
    }
    if let Some(v) = g("busKm") { t = kilometrage(&t, entier(v, "Kilométrage", 0.0, 9_999_999.0)?, "buses")?; rapport.push("kilométrage du car".into()); }
    if let Some(v) = g("busPlate") { t = plaque(&t, "bus", v)?; rapport.push("plaque du car".into()); }
    if let Some(v) = g("truckEngine") { t = changer_piece(&t, "engine", &texte(v))?; rapport.push("moteur".into()); }
    if let Some(v) = g("truckTransmission") { t = changer_piece(&t, "transmission", &texte(v))?; rapport.push("boîte de vitesses".into()); }
    if g("removeBadge").is_some() { t = retirer_badge(&t)?; rapport.push("badge retiré".into()); }
    if let Some(v) = g("cargoMass") {
        let m = entier(&v["mass"], "Poids", 0.0, 200_000.0)?;
        let (n, c) = masse_cargaison(&t, m, v["slaves"] != Value::Bool(false), v["everywhere"].as_bool().unwrap_or(false))?;
        t = n; rapport.push(format!("poids de la cargaison ({c} remorque(s))"));
    }
    if let Some(v) = g("trailerDefMass") {
        let lire = |k: &str| -> R<Option<i64>> { let x = &v[k]; if x.is_null() || x == "" { Ok(None) } else { entier(x, "Poids à vide", 0.0, 100_000.0).map(Some) } };
        t = masse_a_vide(&t, lire("body")?, lire("chassis")?)?; rapport.push("poids à vide de la remorque".into());
    }
    if g("unlockTrailer").is_some() { t = autoriser_remorque(&t)?; rapport.push("remorque autorisée partout".into()); }
    if let Some(v) = g("garages") { let (n, c) = acheter_garages(&t, entier(v, "Taille de garage", 0.0, 10.0)?)?; t = n; rapport.push(format!("{c} garage(s) acheté(s) ou agrandi(s)")); }
    if g("unlockDealers").is_some() { t = debloquer_liste(&t, "unlocked_dealers")?; rapport.push("concessionnaires débloqués".into()); }
    if g("unlockRecruitments").is_some() { t = debloquer_liste(&t, "unlocked_recruitments")?; rapport.push("agences de recrutement débloquées".into()); }
    if let Some(cam) = g("teleport") { t = teleporter(&t, cam)?; rapport.push("téléportation".into()); }
    Ok(t)
}

/// Texte complet modifié et compte rendu. `e` ne contient que des clés de `CLES` (voir `apply`).
pub fn appliquer_texte(texte: &str, e: &Map<String, Value>) -> R<(String, Vec<String>)> {
    let mut rapport = Vec::new();
    let t = economie(texte, e, &mut rapport)?;
    let t = outils(t, e, &mut rapport)?;
    Ok((t, rapport))
}

impl Atelier {
    /// `atelier.apply(id, slot, edits)` : modifie une sauvegarde. Le jeu doit être fermé ; une copie
    /// « Avant modification (Truck Tools) » du profil est faite juste avant ; rien n'est écrit si une valeur
    /// est refusée ou si le résultat n'est plus une sauvegarde valide. `data` = `{report, backupName}`.
    pub fn apply(&self, id: &str, slot: &str, edits: &Value) -> Resultat {
        let p = self.resoudre(id)?;
        if !nom_sur(slot, |c| c.is_ascii_alphanumeric() || c == '_' || c == '-') || slot == "multiplayer_backup" { return Err("Sauvegarde non modifiable.".into()); }
        self.exiger_ferme(p.jeu, "avant de modifier une sauvegarde.")?;
        let mut e = Map::new();
        if let Some(o) = edits.as_object() { for k in CLES { if let Some(v) = demande(o.get(k)) { e.insert(k.into(), v.clone()); } } }
        // Téléportation : l'interface envoie le numéro de la position ; on relit cams.txt ici
        if let Some(v) = e.get("teleport").cloned() {
            let cams = self.cams(p.jeu.code)?;
            let i = v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok()));
            let cam = i.and_then(|i| cams["positions"].get(i as usize).cloned())
                .ok_or("Position introuvable : enregistre-la en jeu avec Alt+F12 (mode développeur activé).")?;
            e.insert("teleport".into(), cam);
        }
        if e.is_empty() { return Err("Aucune modification demandée.".into()); }
        let dossier = p.dir.join("save").join(slot);
        let fichier = dossier.join("game.sii");
        if !fichier.is_file() { return Err("Sauvegarde introuvable.".into()); }
        // Tout est préparé et vérifié en mémoire avant la copie et avant d'écrire quoi que ce soit.
        let avant = lire_sii(&fichier)?;
        let (texte, mut rapport) = appliquer_texte(&avant, &e)?;
        if !texte.starts_with("SiiNunit") || !texte.trim_end().ends_with('}') { return Err("Résultat invalide, rien n'a été écrit.".into()); }
        if controler_texte(&avant, &[]).problemes.is_empty() && !controler_texte(&texte, &["economy", "bank", "player"]).problemes.is_empty() {
            return Err("Résultat invalide, rien n'a été écrit.".into());
        }
        let s = Sii::new(&texte);
        let (eco, bank) = (s.corps_de("economy"), s.corps_de("bank"));
        let xp = number_ou_0(get(eco, "experience_points"));
        let bus = number_ou_0(get(eco, "bus_experience_points"));
        let info = lire_sii(&dossier.join("info.sii")).ok().map(|mut i| {
            i = set(&i, "info_players_experience", &js(&json!(xp + bus)));
            if let Some(m) = get(bank, "money_account") { i = set(&i, "info_money_account", m); }
            if let Some(v) = get(eco, "visited_cities") { i = set(&i, "info_visited_cities", v); }
            i
        });
        let mut profil = lire_sii(&p.dir.join("profile.sii")).ok().map(|t| set(&t, "cached_experience", &js(&json!(xp))));
        let noms = [("profileName", "profile_name", "Le nom du profil", "nom du profil"), ("companyName", "company_name", "Le nom de l'entreprise", "nom de l'entreprise")];
        for (cle, champ, libelle, mot) in noms {
            let Some(v) = e.get(cle) else { continue };
            let nom = verifier_nom(&texte_de(v), libelle)?;
            let t = profil.as_mut().ok_or("Fichier du profil illisible, rien n'a été écrit.")?;
            *t = set(t, champ, &enc_str(&nom));
            rapport.push(mot.into());
        }
        let copie = self.creer_copie(&p, "Avant modification (Truck Tools)")?;
        let ecrire = |f: &std::path::Path, t: &str| ecrire_atomique(f, t.as_bytes()).map_err(|_| format!("Écriture impossible ({}). La copie « {copie} » permet de revenir en arrière.", f.file_name().map(|n| n.to_string_lossy()).unwrap_or_default()));
        ecrire(&fichier, &texte)?;
        if let Some(i) = &info { ecrire(&dossier.join("info.sii"), i)?; }
        if let Some(t) = &profil { ecrire(&p.dir.join("profile.sii"), t)?; }
        Ok(json!({ "report": rapport, "backupName": copie }))
    }
}

fn texte_de(v: &Value) -> String { v.as_str().map(String::from).unwrap_or_else(|| texte(v)) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::essais::{atelier, faux_profil, SAVE};
    use std::fs;

    const ATTENDU: &str = include_str!("../essais/edition-attendue.json");

    fn lot(v: Value) -> Map<String, Value> { v.as_object().unwrap().clone() }

    /// Même texte et même compte rendu que la version classique (tools/edition-reference.cjs).
    #[test]
    fn identique_au_js() {
        let r: Value = serde_json::from_str(ATTENDU).unwrap();
        let cas = r["cas"].as_array().unwrap();
        assert!(cas.len() >= 15);
        for c in cas {
            let nom = c["nom"].as_str().unwrap();
            if nom == "dollar-dans-la-plaque" { continue; }   // défaut S17 du JS : voir le test suivant
            let base = r["bases"][c["base"].as_str().unwrap()].as_str().unwrap();
            let (t, rapport) = appliquer_texte(base, &lot(c["edits"].clone())).unwrap_or_else(|e| panic!("{nom} : {e}"));
            let attendu = c["text"].as_str().unwrap();
            if t != attendu {
                let i = t.bytes().zip(attendu.bytes()).position(|(a, b)| a != b).unwrap_or(t.len().min(attendu.len()));
                panic!("{nom} : texte différent vers l'octet {i}\nRust : {:?}\nJS   : {:?}", &t[i.saturating_sub(80)..(i + 80).min(t.len())], &attendu[i.saturating_sub(80)..(i + 80).min(attendu.len())]);
            }
            assert_eq!(json!(rapport), c["report"], "{nom}");
        }
    }

    /// Même comparaison sur une vraie sauvegarde (fichier produit par tools/edition-reference.cjs --sauvegarde).
    #[test]
    #[ignore]
    fn vraie_sauvegarde() {
        let f = std::env::var("TCH_EDITION_ATTENDUE").expect("TCH_EDITION_ATTENDUE = fichier attendu");
        let r: Value = serde_json::from_str(&fs::read_to_string(f).unwrap()).unwrap();
        let base = r["bases"]["save"].as_str().unwrap();
        for c in r["cas"].as_array().unwrap() {
            let nom = c["nom"].as_str().unwrap();
            if nom == "dollar-dans-la-plaque" { continue; }
            let res = appliquer_texte(base, &lot(c["edits"].clone()));
            if c.get("error").is_some() { assert!(res.is_err(), "{nom} : le JS refuse, le Rust accepte"); continue; }
            let (t, rapport) = res.unwrap_or_else(|e| panic!("{nom} : {e}"));
            assert!(t == c["text"].as_str().unwrap(), "{nom} : texte différent du JS");
            assert_eq!(json!(rapport), c["report"], "{nom}");
            println!("{nom} : identique");
        }
    }

    /// Gros fichier (≈ 20 Mo, 20 000 véhicules) : tout réparer reste rapide.
    #[test]
    fn gros_fichier() {
        let bloc = "vehicle : _nameless.v{i} {\n engine_wear: &3e800000\n fuel_relative: 0.2\n}\n";
        let mut t = SAVE.trim_end().strip_suffix('}').unwrap().to_string();
        for i in 0..20_000 { t.push_str(&bloc.replace("{i}", &i.to_string())); }
        t.push_str("}\n");
        let gros = t;
        let debut = std::time::Instant::now();
        let (r, _) = appliquer_texte(&gros, &lot(json!({ "repairAll": true, "refuelAll": true }))).unwrap();
        assert!(debut.elapsed().as_secs_f64() < 5.0, "{:?}", debut.elapsed());
        assert_eq!(r.matches(" engine_wear: 0\n").count(), 20_000 + SAVE.matches(" engine_wear: ").count());
    }

    /// S17 : un « $ » reste un « $ » (le JS écrivait « A license_plate: … »).
    #[test]
    fn dollar_ecrit_tel_quel() {
        let (t, _) = appliquer_texte(SAVE, &lot(json!({ "truckPlate": { "text": "A$&1" } }))).unwrap();
        assert!(t.contains(" license_plate: \"A$&1|france\"\n"), "{t}");
    }

    /// S10 : nombres refusés avant toute écriture.
    #[test]
    fn nombres_verifies() {
        let err = |e: Value| appliquer_texte(SAVE, &lot(e)).unwrap_err();
        assert_eq!(err(json!({ "money": "abc" })), "Argent : nombre invalide.");
        assert_eq!(err(json!({ "money": "" })), "Argent : nombre invalide.");
        assert!(err(json!({ "money": -5 })).starts_with("Argent : valeur hors limites"));
        assert!(err(json!({ "xp": 1e12 })).starts_with("XP camion : valeur hors limites"));
        assert!(err(json!({ "skills": { "adr": 64 } })).starts_with("ADR (matières dangereuses) : valeur hors limites"));
        assert!(err(json!({ "truckKm": 1e8 })).starts_with("Kilométrage : valeur hors limites"));
        assert_eq!(err(json!({ "truckFuel": { "target": "all", "level": "plein" } })), "Niveau de carburant : nombre invalide.");
        assert!(err(json!({ "cargoMass": { "mass": 300000 } })).starts_with("Poids : valeur hors limites"));
        assert_eq!(err(json!({ "garages": 5 })), "Taille de garage inconnue.");
        assert_eq!(err(json!({ "truckPlate": { "text": "A<B" } })), "Plaque : les caractères < > | \" et \\ sont interdits.");
        // Texte numérique accepté (champ de formulaire), virgule décimale comprise
        let (t, _) = appliquer_texte(SAVE, &lot(json!({ "money": "2500", "truckFuel": { "target": "all", "level": "0,5" } }))).unwrap();
        assert!(t.contains(" money_account: 2500\n") && t.contains(" fuel_relative: 0.5\n"));
    }

    #[test]
    fn modifier_une_sauvegarde() {
        let (a, docs, copies) = atelier(&[]);
        let id = faux_profil(&docs, "ets2", "profiles", "Lucas");
        let dir = docs.join("Euro Truck Simulator 2/profiles").join(id.rsplit('/').next().unwrap());
        fs::write(dir.join("save/autosave/info.sii"), "SiiNunit\n{\nsave_container : _nameless.2 {\n info_players_experience: 0\n info_money_account: 0\n info_visited_cities: 0\n}\n}\n").unwrap();
        let r = a.apply(&id, "autosave", &json!({ "money": 777, "xp": 4000, "profileName": "Jo$&co", "teleport": null, "repairAll": false })).unwrap();
        assert_eq!(r["report"], json!(["XP camion", "argent", "nom du profil"]));
        let game = fs::read_to_string(dir.join("save/autosave/game.sii")).unwrap();
        assert!(game.contains(" money_account: 777\n") && game.contains(" experience_points: 4000\n"));
        let info = fs::read_to_string(dir.join("save/autosave/info.sii")).unwrap();
        assert!(info.contains(" info_players_experience: 4000\n") && info.contains(" info_money_account: 777\n"), "{info}");
        let profil = fs::read_to_string(dir.join("profile.sii")).unwrap();
        assert!(profil.contains(" profile_name: \"Jo$&co\"\n") && profil.contains(" cached_experience: 4000\n"), "{profil}");
        // Copie « Avant modification » : l'ancien game.sii y est intact
        let nom = r["backupName"].as_str().unwrap();
        let copie = copies.join("ets2/profiles").join(id.rsplit('/').next().unwrap()).join(nom);
        assert_eq!(fs::read_to_string(copie.join("save/autosave/game.sii")).unwrap(), SAVE);
        // Refus : valeur invalide (rien d'écrit, aucune copie), jeu ouvert, sauvegarde interdite, rien demandé
        let avant = fs::read_dir(copies.join("ets2/profiles")).unwrap().count();
        assert_eq!(a.apply(&id, "autosave", &json!({ "money": "beaucoup" })).unwrap_err(), "Argent : nombre invalide.");
        assert_eq!(fs::read_to_string(dir.join("save/autosave/game.sii")).unwrap(), game);
        assert_eq!(fs::read_dir(copies.join("ets2/profiles")).unwrap().count(), avant);
        assert_eq!(a.apply(&id, "multiplayer_backup", &json!({ "money": 1 })).unwrap_err(), "Sauvegarde non modifiable.");
        assert_eq!(a.apply(&id, "../x", &json!({ "money": 1 })).unwrap_err(), "Sauvegarde non modifiable.");
        assert_eq!(a.apply(&id, "autosave", &json!({ "inconnu": 1, "money": null })).unwrap_err(), "Aucune modification demandée.");
        assert!(a.apply(&id, "autosave", &json!({ "teleport": 0 })).unwrap_err().starts_with("Position introuvable"));
        let (b, docs2, _) = atelier(&["eurotrucks2.exe"]);
        let id2 = faux_profil(&docs2, "ets2", "profiles", "Lea");
        assert_eq!(b.apply(&id2, "autosave", &json!({ "money": 1 })).unwrap_err(), "Ferme Euro Truck Simulator 2 avant de modifier une sauvegarde.");
    }
}
