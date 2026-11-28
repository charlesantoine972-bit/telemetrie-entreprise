//! Mises à jour : numéro de version (`updateStatus()` du contrat). Étape 1 : Diamond est un
//! prototype sans canal de mise à jour, l'état est donc toujours « dev » (comme une version de test).
use serde_json::{json, Value};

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
