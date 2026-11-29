//! Reprise de l'historique de la version classique au premier lancement de Diamond (comme la bêta le
//! fait avec la version normale) : `donnees.json` est COPIÉ s'il n'existe pas encore dans Diamond.
//! Le fichier d'origine n'est jamais modifié ; un fichier illisible n'est pas repris.
use std::path::{Path, PathBuf};

/// Dossiers de données de la version classique, à côté de celui de Diamond (Windows : %APPDATA%).
/// Ordre : la bêta d'abord (format le plus récent), puis la version normale.
pub fn dossiers_classiques(diamond: &Path) -> Vec<PathBuf> {
    let Some(parent) = diamond.parent() else { return Vec::new() };
    ["Truck and Coach Hub Beta", "Truck and Coach Hub"].iter().map(|n| parent.join(n)).collect()
}

/// Copie le premier `donnees.json` lisible trouvé. Renvoie le dossier d'où il vient, ou `None`.
pub fn reprendre_historique(diamond: &Path, candidats: &[PathBuf]) -> Option<PathBuf> {
    let cible = diamond.join(crate::historique::FICHIER);
    if cible.exists() { return None; }
    for dossier in candidats {
        let source = dossier.join(crate::historique::FICHIER);
        let Ok(texte) = std::fs::read(&source) else { continue };
        if !serde_json::from_slice::<serde_json::Value>(&texte).is_ok_and(|v| v.is_object()) { continue; }
        std::fs::create_dir_all(diamond).ok()?;
        let tmp = diamond.join("donnees.json.reprise.tmp");
        if std::fs::write(&tmp, &texte).and_then(|_| std::fs::rename(&tmp, &cible)).is_ok() { return Some(dossier.clone()); }
        let _ = std::fs::remove_file(&tmp);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copie_une_seule_fois_sans_toucher_l_original() {
        let racine = std::env::temp_dir().join(format!("tch-reprise-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&racine);
        let diamond = racine.join("fr.telemetrie.entreprise.diamond");
        let [beta, normale] = [racine.join("Truck and Coach Hub Beta"), racine.join("Truck and Coach Hub")];
        std::fs::create_dir_all(&beta).unwrap();
        std::fs::create_dir_all(&normale).unwrap();
        std::fs::write(beta.join("donnees.json"), "{ abîmé").unwrap();
        std::fs::write(normale.join("donnees.json"), r#"{"jobs":[1]}"#).unwrap();
        let c = dossiers_classiques(&diamond);
        assert_eq!(c, vec![beta.clone(), normale.clone()]);
        assert_eq!(reprendre_historique(&diamond, &c), Some(normale.clone()), "la bêta abîmée est sautée");
        assert_eq!(std::fs::read_to_string(diamond.join("donnees.json")).unwrap(), r#"{"jobs":[1]}"#);
        std::fs::write(normale.join("donnees.json"), r#"{"jobs":[2]}"#).unwrap();
        assert_eq!(reprendre_historique(&diamond, &c), None, "déjà présent : rien n'est recopié");
        assert_eq!(std::fs::read_to_string(beta.join("donnees.json")).unwrap(), "{ abîmé", "original intact");
        let _ = std::fs::remove_dir_all(&racine);
    }
}
