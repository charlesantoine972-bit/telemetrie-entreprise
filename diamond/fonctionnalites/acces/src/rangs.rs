//! Rangs et permissions (préparation, sans serveur). Port de `src/acces/rangs.js`.
//!
//! Deux familles de rangs, même modèle :
//!   - rangs de l'APPLI (scope 'app') : Fondateur, Administrateur, Testeur… ;
//!   - rangs d'une VTC (scope 'vtc') : ceux de l'entreprise du joueur, traduits en permissions dans l'appli.
//!
//! Règles :
//!   - un rang a un niveau (0 à 100). On ne peut donner, modifier ou supprimer qu'un rang de niveau STRICTEMENT
//!     inférieur au sien ;
//!   - le rang Fondateur (niveau 100) est fixe : il ne se crée pas, ne se modifie pas, ne se retire pas ;
//!   - un rang ne peut pas donner une permission que son créateur n'a pas.
//!
//! Un rang est un objet JSON `{id, name, color, level, system, perms, scope?}` (même forme que le JS).
use crate::{js_nombre, js_texte};
use serde_json::{json, Value};
use std::cmp::Ordering;
use unicode_normalization::UnicodeNormalization;

pub const PERMISSIONS: [(&str, &str); 8] = [
    ("acces.cles", "Créer et distribuer des clés d’activation"),
    ("acces.rangs", "Créer, modifier et supprimer des rangs"),
    ("acces.membres", "Donner un rang aux membres"),
    ("beta.acces", "Accès aux versions bêta"),
    ("outils.experimentaux", "Outils expérimentaux (Truck & Coach Tools, Truck & Road Trip Tools)"),
    ("vtc.gerer", "Gérer la VTC (membres, recrutement)"),
    ("vtc.convois", "Organiser des convois et des événements"),
    ("vtc.missions", "Créer des missions partagées"),
];
pub const FONDATEUR: &str = "fondateur";

pub fn perm_existe(p: &str) -> bool {
    PERMISSIONS.iter().any(|(id, _)| *id == p)
}

/// Les quatre rangs de base (fixes).
pub fn rangs_systeme() -> Vec<Value> {
    vec![
        json!({ "id": FONDATEUR, "name": "Fondateur", "color": "#f59e0b", "level": 100, "system": true, "perms": ["*"] }),
        json!({ "id": "admin", "name": "Administrateur", "color": "#ef4444", "level": 80, "system": true,
                "perms": ["acces.cles", "acces.membres", "beta.acces", "outils.experimentaux", "vtc.gerer", "vtc.convois", "vtc.missions"] }),
        json!({ "id": "testeur", "name": "Testeur", "color": "#22c55e", "level": 20, "system": true, "perms": ["beta.acces", "outils.experimentaux"] }),
        json!({ "id": "membre", "name": "Membre", "color": "#94a3b8", "level": 0, "system": true, "perms": [] }),
    ]
}

pub(crate) fn niveau(r: &Value) -> f64 {
    js_nombre(&r["level"])
}

/// `permsOf` : `*` = toutes les permissions ; sinon seulement les permissions connues.
pub fn perms_de(rang: &Value) -> Vec<String> {
    let liste = rang["perms"].as_array().cloned().unwrap_or_default();
    if liste.iter().any(|p| p == "*") {
        return PERMISSIONS.iter().map(|(id, _)| id.to_string()).collect();
    }
    liste.iter().filter_map(Value::as_str).filter(|p| perm_existe(p)).map(str::to_string).collect()
}

pub fn a_perm(rang: &Value, perm: &str) -> bool {
    perms_de(rang).iter().any(|p| p == perm)
}

/// `canAssign` : peut-on donner ce rang à quelqu'un ?
pub fn peut_attribuer(acteur: &Value, cible: &Value) -> bool {
    acteur.is_object() && cible.is_object() && cible["id"] != FONDATEUR
        && a_perm(acteur, "acces.membres") && niveau(acteur) > niveau(cible)
}

/// `canEditRank` : peut-on modifier ou supprimer ce rang ? (rangs de base : fixes)
pub fn peut_modifier_rang(acteur: &Value, cible: &Value) -> bool {
    acteur.is_object() && cible.is_object() && cible["id"] != FONDATEUR && cible["system"] != true
        && a_perm(acteur, "acces.rangs") && niveau(acteur) > niveau(cible)
}

fn sans_accents(s: &str) -> String {
    s.nfd().filter(|c| !('\u{300}'..='\u{36f}').contains(c)).collect()
}

/// Identifiant tiré du nom : « Chef d'équipe » → `chef-d-equipe` (32 caractères maximum).
pub fn slug(nom: &str) -> String {
    let mut s = String::new();
    for c in sans_accents(nom).to_lowercase().chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            s.push(c);
        } else if !s.ends_with('-') {
            s.push('-');
        }
    }
    // Comme le JS : on retire les tirets de bord, PUIS on coupe à 32 (un tiret final peut alors rester).
    let s = s.strip_prefix('-').unwrap_or(&s);
    let s: String = s.strip_suffix('-').unwrap_or(s).chars().take(32).collect();
    if s.is_empty() { "rang".into() } else { s }
}

fn fmt_niveau(x: f64) -> String {
    if x.fract() == 0.0 && x.is_finite() { format!("{}", x as i64) } else { format!("{x}") }
}

/// `validateRank` : vérifie un rang créé ou modifié par `acteur`. Mêmes vérifications, même ordre, mêmes messages.
pub fn valider_rang(saisie: &Value, acteur: &Value, existants: &[Value]) -> Result<Value, String> {
    let nom = js_texte(&saisie["name"]).split_whitespace().collect::<Vec<_>>().join(" ");
    let longueur = nom.encode_utf16().count();
    if !(2..=24).contains(&longueur) {
        return Err("Le nom du rang fait de 2 à 24 caractères.".into());
    }
    let couleur = js_texte(&saisie["color"]).trim().to_string();
    if !(couleur.len() == 7 && couleur.starts_with('#') && couleur[1..].bytes().all(|b| b.is_ascii_hexdigit())) {
        return Err("Choisis une couleur.".into());
    }
    let niv = js_nombre(&saisie["level"]);
    if niv.fract() != 0.0 || !(1.0..=99.0).contains(&niv) {
        return Err("Le niveau va de 1 à 99.".into());
    }
    if !acteur.is_object() || !a_perm(acteur, "acces.rangs") {
        return Err("Ton rang ne permet pas de gérer les rangs.".into());
    }
    if niv >= niveau(acteur) {
        return Err(format!("Le niveau doit être plus bas que le tien ({}).", fmt_niveau(niveau(acteur))));
    }
    let miennes = perms_de(acteur);
    let mut perms: Vec<String> = vec![];
    for p in saisie["perms"].as_array().into_iter().flatten().filter_map(Value::as_str) {
        if perm_existe(p) && !perms.iter().any(|x| x == p) {
            perms.push(p.to_string());
        }
    }
    if perms.iter().any(|p| !miennes.contains(p)) {
        return Err("Tu ne peux pas donner une permission que tu n’as pas.".into());
    }
    let id_saisi = saisie["id"].as_str().filter(|s| !s.is_empty());
    let id = id_saisi.map(str::to_string).unwrap_or_else(|| slug(&nom));
    let nom_min = nom.to_lowercase();
    let conflit = existants.iter().any(|r| {
        r["id"].as_str() != id_saisi && (r["id"] == id.as_str() || js_texte(&r["name"]).to_lowercase() == nom_min)
    });
    if conflit {
        return Err("Un rang porte déjà ce nom.".into());
    }
    if let Some(prec) = id_saisi.and_then(|i| existants.iter().find(|r| r["id"] == i)) {
        if !peut_modifier_rang(acteur, prec) {
            return Err("Tu ne peux pas modifier ce rang.".into());
        }
    }
    let portee = if saisie["scope"] == "vtc" { "vtc" } else { "app" };
    Ok(json!({ "id": id, "name": nom, "color": couleur.to_lowercase(), "level": niv as i64, "system": false, "perms": perms, "scope": portee }))
}

/// `sortRanks` : du plus haut niveau au plus bas, puis par nom (ordre alphabétique sans tenir compte des accents).
pub fn trier_rangs(mut rangs: Vec<Value>) -> Vec<Value> {
    let cle = |r: &Value| sans_accents(&js_texte(&r["name"])).to_lowercase();
    rangs.sort_by(|a, b| {
        niveau(b).partial_cmp(&niveau(a)).unwrap_or(Ordering::Equal).then_with(|| cle(a).cmp(&cle(b)))
    });
    rangs
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fondateur() -> Value { rangs_systeme()[0].clone() }
    fn admin() -> Value { rangs_systeme()[1].clone() }

    #[test]
    fn permissions_et_droits() {
        assert_eq!(perms_de(&fondateur()).len(), 8);
        assert!(!a_perm(&admin(), "acces.rangs"));
        assert_eq!(perms_de(&json!({"perms": ["beta.acces", "inconnue"]})), vec!["beta.acces"]);
        let chef = json!({"id": "chef", "level": 50, "system": false, "perms": []});
        assert!(peut_modifier_rang(&fondateur(), &chef));
        assert!(!peut_modifier_rang(&admin(), &chef)); // pas acces.rangs
        assert!(!peut_modifier_rang(&fondateur(), &admin())); // rang de base
        assert!(peut_attribuer(&admin(), &rangs_systeme()[2]));
        assert!(!peut_attribuer(&admin(), &fondateur()));
    }

    #[test]
    fn slug_comme_le_js() {
        assert_eq!(slug("Chef d'équipe"), "chef-d-equipe");
        assert_eq!(slug("  Été 2026 !"), "ete-2026");
        assert_eq!(slug("!!!"), "rang");
        assert_eq!(slug(&"a".repeat(40)), "a".repeat(32));
    }

    #[test]
    fn validation_d_un_rang() {
        let f = fondateur();
        let ex = rangs_systeme();
        let ok = valider_rang(&json!({"name": "  Chef   convoi ", "color": "#AABBCC", "level": 50, "perms": ["vtc.convois", "vtc.convois", "x"], "scope": "vtc"}), &f, &ex).unwrap();
        assert_eq!(ok, json!({"id": "chef-convoi", "name": "Chef convoi", "color": "#aabbcc", "level": 50, "system": false, "perms": ["vtc.convois"], "scope": "vtc"}));
        let e = |s: Value, a: &Value| valider_rang(&s, a, &ex).unwrap_err();
        assert_eq!(e(json!({"name": "A"}), &f), "Le nom du rang fait de 2 à 24 caractères.");
        assert_eq!(e(json!({"name": "Chef", "color": "rouge"}), &f), "Choisis une couleur.");
        assert_eq!(e(json!({"name": "Chef", "color": "#ffffff", "level": 100}), &f), "Le niveau va de 1 à 99.");
        assert_eq!(e(json!({"name": "Chef", "color": "#ffffff", "level": 2.5}), &f), "Le niveau va de 1 à 99.");
        assert_eq!(e(json!({"name": "Chef", "color": "#ffffff", "level": 5}), &admin()), "Ton rang ne permet pas de gérer les rangs.");
        let gerant = json!({"id": "g", "level": 30, "perms": ["acces.rangs"]});
        assert_eq!(e(json!({"name": "Chef", "color": "#ffffff", "level": 30}), &gerant), "Le niveau doit être plus bas que le tien (30).");
        assert_eq!(e(json!({"name": "Chef", "color": "#ffffff", "level": 5, "perms": ["beta.acces"]}), &gerant), "Tu ne peux pas donner une permission que tu n’as pas.");
        assert_eq!(e(json!({"name": "testeur", "color": "#ffffff", "level": 5}), &f), "Un rang porte déjà ce nom.");
        assert_eq!(e(json!({"id": "admin", "name": "Admin 2", "color": "#ffffff", "level": 5}), &f), "Tu ne peux pas modifier ce rang.");
        assert_eq!(e(Value::Null, &f), "Le nom du rang fait de 2 à 24 caractères.");
    }

    #[test]
    fn tri() {
        let r = trier_rangs(vec![json!({"name": "Zoé", "level": 5}), json!({"name": "Élise", "level": 5}), json!({"name": "a", "level": 9})]);
        let noms: Vec<&str> = r.iter().map(|x| x["name"].as_str().unwrap()).collect();
        assert_eq!(noms, ["a", "Élise", "Zoé"]);
    }
}
