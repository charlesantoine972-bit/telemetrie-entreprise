//! Steam : actualités officielles, profil public et clé Steam Web API chiffrée.
//! Bibliothèque sans Tauri ; le dossier de données est fourni par l'appelant.
//! Port de `src/steam-news.js`, `src/steam.js` et de la gestion de `integrations.json` dans `main.js`.
//!
//! Contrat (voir CONTRAT-NOYAU.md) — l'appelant enveloppe les `Result` :
//! - `steamNews(game)`       → [`steam_news`] ; `Ok(items)` → `{ok: true, items}`, `Err(e)` → `{ok: false, error: e}`
//! - `integrationStatus()`   → [`statut_integration`] (ne rejette jamais)
//! - `setSteamApiKey(key)`   → [`ecrire_cle`] ; `Err` = rejet
//! - `clearSteamApiKey()`    → [`effacer_cle`] ; `Err` = rejet (n'arrive plus pour un fichier abîmé)
//! - `steamProfile()`        → [`profil_steam`] ; `Err` = rejet
use serde_json::Value;

pub mod actus;
pub mod chiffrement;
pub mod cle;
pub mod http;
pub mod profil;

pub use actus::{nettoyer_texte, steam_news};
pub use cle::{ecrire_cle, effacer_cle, profil_steam, statut_integration};
pub use profil::{cle_api_valide, steam_id_valide};

/// Les deux jeux et leur numéro d'application Steam.
pub const JEUX: [(&str, u32); 2] = [("ets2", 227300), ("ats", 270880)];

/// Numéro Steam d'un jeu (`ets2` ou `ats`), sinon `None`.
pub fn appid(jeu: &str) -> Option<u32> {
    JEUX.iter().find(|(j, _)| *j == jeu).map(|(_, id)| *id)
}

/// Valeur « vraie » au sens de JavaScript (pour lire des réponses JSON tolérantes, comme le JS).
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
    use serde_json::json;

    #[test]
    fn jeux_et_conversions() {
        assert_eq!(appid("ets2"), Some(227300));
        assert_eq!(appid("ats"), Some(270880));
        assert_eq!(appid("ETS2"), None);
        assert!(js_vrai(&json!("a")) && !js_vrai(&json!("")) && !js_vrai(&json!(0)) && js_vrai(&json!({})));
        assert_eq!(js_texte(&json!(12)), "12");
        assert_eq!(js_nombre(&json!("1700000000")), 1.7e9);
        assert!(js_nombre(&json!("x")).is_nan());
    }
}
