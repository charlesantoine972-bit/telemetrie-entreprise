//! Accès : rangs, permissions, clés d'activation et VTC TruckersMP. Bibliothèque sans Tauri.
//! Port de `src/acces/*` (rangs.js, cles.js, fournisseur.js, vtc.js).
//!
//! Aperçu local, AUCUNE protection réelle (S14) : tout est dans `acces-apercu.json`, modifiable à la main.
//!
//! Contrat (voir CONTRAT-NOYAU.md) :
//! - `acces.info()` → [`info`] (sans enveloppe `ok`) ;
//! - les autres `acces.*` → méthodes de [`ApercuLocal`] et [`vtc::vtc`], qui renvoient `Result<Value, String>` ;
//!   l'appelant enveloppe : `Ok(v)` → `{ok: true, value: v}`, `Err(e)` → `{ok: false, error: e}`.
use serde_json::{json, Value};
use std::fs;
use std::io::Write;
use std::path::Path;

pub mod cles;
pub mod fournisseur;
pub mod http;
pub mod rangs;
pub mod vtc;

pub use fournisseur::ApercuLocal;

/// `acces.info()` : `{permissions: [[id, libellé], …]}`.
pub fn info() -> Value {
    let liste: Vec<Value> = rangs::PERMISSIONS.iter().map(|(id, nom)| json!([id, nom])).collect();
    json!({ "permissions": liste })
}

/// Écrit `fichier.tmp`, le force sur le disque, puis le renomme : jamais de fichier à moitié écrit.
pub(crate) fn ecrire_atomique(f: &Path, texte: &str) -> Result<(), String> {
    let echec = |e: std::io::Error| format!("Impossible d’enregistrer l’aperçu des accès : {e}");
    if let Some(parent) = f.parent() {
        fs::create_dir_all(parent).map_err(echec)?;
    }
    let tmp = f.with_extension("json.tmp");
    let resultat = (|| {
        let mut fd = fs::File::create(&tmp)?;
        fd.write_all(texte.as_bytes())?;
        fd.sync_all()?;
        drop(fd);
        fs::rename(&tmp, f)
    })();
    if resultat.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    resultat.map_err(echec)
}

/// Valeur « vraie » au sens de JavaScript (les saisies de l'interface sont lues comme dans le JS).
pub(crate) fn js_vrai(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|x| x != 0.0 && !x.is_nan()),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

/// `String(v || '')` de JavaScript, pour les champs texte.
pub(crate) fn js_texte(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(true) => "true".into(),
        _ => String::new(),
    }
}

/// `Number(v)` de JavaScript (NaN si ce n'est pas un nombre).
pub(crate) fn js_nombre(v: &Value) -> f64 {
    match v {
        Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        Value::String(s) if s.trim().is_empty() => 0.0,
        Value::String(s) => s.trim().parse().unwrap_or(f64::NAN),
        Value::Bool(b) => *b as u8 as f64,
        Value::Null => 0.0,
        _ => f64::NAN,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn info_sans_enveloppe() {
        let i = info();
        assert!(i.get("ok").is_none());
        assert_eq!(i["permissions"].as_array().unwrap().len(), 8);
        assert_eq!(i["permissions"][0], json!(["acces.cles", "Créer et distribuer des clés d’activation"]));
    }

    #[test]
    fn conversions_js() {
        assert_eq!(js_nombre(&json!("5")), 5.0);
        assert_eq!(js_nombre(&json!(null)), 0.0);
        assert!(js_nombre(&json!([1, 2])).is_nan());
        assert!(!js_vrai(&json!(0)) && js_vrai(&json!([])));
    }
}
