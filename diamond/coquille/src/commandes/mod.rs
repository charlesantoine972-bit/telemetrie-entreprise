//! Commandes appelables par l'interface (une par fonction du contrat, voir CONTRAT-NOYAU.md).
//! Chacune ne fait que passer la main à une bibliothèque de ../fonctionnalites.
pub mod acces;
pub mod atelier;
pub mod carte;
pub mod general;
pub mod integrations;
pub mod jeu;
pub mod mise_a_jour;
pub mod mods;
pub mod parametres_locaux;

/// Vrai / faux comme `!!valeur` en JavaScript (l'interface envoie parfois 1 / 0).
pub fn vrai(v: &serde_json::Value) -> bool {
    match v {
        serde_json::Value::Bool(b) => *b,
        serde_json::Value::Number(n) => n.as_f64().is_some_and(|x| x != 0.0 && !x.is_nan()),
        serde_json::Value::String(s) => !s.is_empty(),
        serde_json::Value::Null => false,
        _ => true,
    }
}
