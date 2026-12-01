//! Préférences lues par le cœur Rust (`preferences-locales.json`) : mises à jour, sauvegarde automatique,
//! journal, raccourcis en jeu. Chaque valeur envoyée par l'interface est vérifiée ; une clé inconnue
//! ou une valeur hors liste est refusée (rien n'est enregistré). Écriture atomique.
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

pub const FICHIER: &str = "preferences-locales.json";

/// Valeurs par défaut (celles que montraient les pages « Bientôt disponible »).
pub fn defauts() -> Value {
    json!({
        "majRecherche": true, "majTelechargement": false, "majFermeture": false,
        "sauvegardeAuto": "jour", "sauvegardeGarder": 7,
        "journal": true, "journalNiveau": "normal", "journalJours": 7,
        "raccourcisJeu": false,
        "toucheHud": { "ctrl": true, "alt": true, "shift": false, "code": "KeyH" },
        "toucheBandeau": { "ctrl": true, "alt": true, "shift": false, "code": "KeyB" },
    })
}

/// Touche d'un raccourci : lettre, chiffre ou F1–F12, avec Ctrl ou Alt (une touche seule gênerait le jeu).
pub fn touche_valide(v: &Value) -> bool {
    let Some(o) = v.as_object() else { return false };
    if o.keys().any(|k| !["ctrl", "alt", "shift", "code"].contains(&k.as_str())) { return false; }
    let b = |k: &str| o.get(k).map_or(Some(false), Value::as_bool);
    let (Some(ctrl), Some(alt), Some(_)) = (b("ctrl"), b("alt"), b("shift")) else { return false };
    let code = o.get("code").and_then(Value::as_str).unwrap_or("");
    (ctrl || alt) && code_valide(code)
}

pub fn code_valide(code: &str) -> bool {
    let lettre = code.strip_prefix("Key").is_some_and(|r| r.len() == 1 && r.bytes().all(|c| c.is_ascii_uppercase()));
    let chiffre = code.strip_prefix("Digit").is_some_and(|r| r.len() == 1 && r.bytes().all(|c| c.is_ascii_digit()));
    let f = code.strip_prefix('F').and_then(|r| r.parse::<u8>().ok()).is_some_and(|n| (1..=12).contains(&n) && code.len() <= 3);
    lettre || chiffre || f
}

fn verifier(cle: &str, v: &Value) -> Result<Value, String> {
    let bool_ = || v.as_bool().map(Value::Bool).ok_or_else(|| format!("« {cle} » doit valoir vrai ou faux."));
    let parmi = |liste: &[&str]| v.as_str().filter(|s| liste.contains(s)).map(|s| json!(s)).ok_or_else(|| format!("Valeur refusée pour « {cle} »."));
    let nombre = |liste: &[i64]| v.as_i64().filter(|n| liste.contains(n)).map(|n| json!(n)).ok_or_else(|| format!("Valeur refusée pour « {cle} »."));
    match cle {
        "majRecherche" | "majTelechargement" | "majFermeture" | "journal" | "raccourcisJeu" => bool_(),
        "sauvegardeAuto" => parmi(&["jour", "semaine", "jamais"]),
        "sauvegardeGarder" => nombre(&[3, 7, 14, 30]),
        "journalNiveau" => parmi(&["erreurs", "normal", "detaille"]),
        "journalJours" => nombre(&[7, 30, 90]),
        "toucheHud" | "toucheBandeau" => if touche_valide(v) {
            let o = v.as_object().map(|o| o.clone()).unwrap_or_default();
            let b = |k: &str| o.get(k).and_then(Value::as_bool).unwrap_or(false);
            Ok(json!({ "ctrl": b("ctrl"), "alt": b("alt"), "shift": b("shift"), "code": o["code"] }))
        } else { Err("Raccourci refusé : il faut Ctrl ou Alt, avec une lettre, un chiffre ou F1 à F12.".into()) },
        _ => Err(format!("Préférence inconnue : {}.", cle.chars().take(40).collect::<String>())),
    }
}

/// Les préférences en mémoire et leur fichier.
pub struct Preferences { fichier: PathBuf, valeurs: Value }

impl Preferences {
    /// Lit le fichier ; une valeur absente ou abîmée reprend sa valeur par défaut (jamais d'erreur).
    pub fn charger(dossier: &Path) -> Self {
        let fichier = dossier.join(FICHIER);
        let lu: Map<String, Value> = std::fs::read(&fichier).ok()
            .and_then(|o| serde_json::from_slice(&o).ok()).unwrap_or_default();
        let mut valeurs = defauts();
        for (k, v) in lu { if let Ok(propre) = verifier(&k, &v) { valeurs[k.as_str()] = propre; } }
        Preferences { fichier, valeurs }
    }

    pub fn valeurs(&self) -> &Value { &self.valeurs }

    /// Applique un changement (objet de clés connues), l'enregistre, renvoie les préférences complètes.
    pub fn modifier(&mut self, patch: &Value) -> Result<Value, String> {
        let p = patch.as_object().ok_or("Préférences invalides.")?;
        let mut nouveau = self.valeurs.clone();
        for (k, v) in p { nouveau[k.as_str()] = verifier(k, v)?; }
        if nouveau["toucheHud"] == nouveau["toucheBandeau"] { return Err("Les deux raccourcis en jeu doivent être différents.".into()); }
        let texte = serde_json::to_string_pretty(&nouveau).map_err(|_| "Préférences invalides.".to_string())?;
        tch_parametres::stockage::ecrire_atomique(&self.fichier, &texte).map_err(|e| format!("Préférences non enregistrées : {e}."))?;
        self.valeurs = nouveau;
        Ok(self.valeurs.clone())
    }

    pub fn oui(&self, cle: &str) -> bool { self.valeurs[cle] == true }
    pub fn texte(&self, cle: &str) -> String { self.valeurs[cle].as_str().unwrap_or("").to_string() }
    pub fn nombre(&self, cle: &str) -> i64 { self.valeurs[cle].as_i64().unwrap_or(0) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::essais::dossier;

    #[test]
    fn defauts_puis_modification_enregistree() {
        let d = dossier("prefs");
        let mut p = Preferences::charger(&d);
        assert!(p.oui("majRecherche"));
        assert_eq!(p.texte("sauvegardeAuto"), "jour");
        let r = p.modifier(&json!({ "majTelechargement": true, "sauvegardeGarder": 14, "journalNiveau": "detaille" })).unwrap();
        assert_eq!(r["sauvegardeGarder"], 14);
        let relu = Preferences::charger(&d);
        assert!(relu.oui("majTelechargement"));
        assert_eq!(relu.texte("journalNiveau"), "detaille");
        assert!(!d.join(format!("{FICHIER}.tmp")).exists());
    }

    #[test]
    fn valeurs_refusees_rien_n_est_enregistre() {
        let d = dossier("prefs-refus");
        let mut p = Preferences::charger(&d);
        for mauvais in [json!({ "inconnue": 1 }), json!({ "majRecherche": "oui" }), json!({ "sauvegardeGarder": 8 }),
            json!({ "journalJours": 1000 }), json!({ "sauvegardeAuto": "../x" }), json!([1]),
            json!({ "toucheHud": { "ctrl": false, "alt": false, "shift": true, "code": "KeyH" } }),
            json!({ "toucheHud": { "ctrl": true, "code": "Escape" } }),
            json!({ "toucheHud": { "ctrl": true, "code": "KeyB", "alt": true } })] {
            assert!(p.modifier(&mauvais).is_err(), "{mauvais}");
        }
        assert!(!d.join(FICHIER).exists());
    }

    #[test]
    fn fichier_abime_ou_valeur_bizarre() {
        let d = dossier("prefs-abime");
        std::fs::write(d.join(FICHIER), r#"{"majRecherche": false, "journalJours": 5, "x": 1}"#).unwrap();
        let p = Preferences::charger(&d);
        assert!(!p.oui("majRecherche"));
        assert_eq!(p.nombre("journalJours"), 7, "valeur hors liste : défaut");
        std::fs::write(d.join(FICHIER), "{ abîmé").unwrap();
        assert!(Preferences::charger(&d).oui("majRecherche"));
    }

    #[test]
    fn touches() {
        assert!(code_valide("KeyH") && code_valide("Digit7") && code_valide("F12") && code_valide("F1"));
        assert!(!code_valide("F13") && !code_valide("Keyh") && !code_valide("Escape") && !code_valide("F012"));
        assert!(touche_valide(&json!({ "alt": true, "code": "F5" })));
    }
}
