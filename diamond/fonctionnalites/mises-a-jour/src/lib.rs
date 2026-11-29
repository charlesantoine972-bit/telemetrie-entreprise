//! Mises à jour : numéro affiché et mise à jour automatique depuis GitHub Releases (canal Diamond),
//! comme la bêta. Voir canal.rs (quelle Release) et service.rs (recherche, téléchargement, installation).
use serde_json::{json, Value};

pub mod canal;
mod service;
pub use service::MisesAJour;

/// Numéro affiché de Diamond : sa propre numérotation, jamais celle de la version classique.
pub fn version_affichee(technique: &str) -> String {
    let mut morceaux = technique.split('.');
    match (morceaux.next(), morceaux.next()) {
        (Some(a), Some(b)) => format!("Diamond {a}.{b}"),
        _ => format!("Diamond {technique}"),
    }
}

pub fn etat(technique: &str) -> Value {
    json!({ "state": "dev", "version": null, "current": version_affichee(technique) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numero_diamond() {
        assert_eq!(version_affichee("0.1.0"), "Diamond 0.1");
        let e = etat("0.1.0");
        assert_eq!(e["state"], "dev");
        assert_eq!(e["current"], "Diamond 0.1");
    }
}
