//! Demande remise au programme d'analyse (tch-mods/analyse.js) : dossiers, mods actifs de chaque profil,
//! sauvegarde la plus récente des 3 profils les plus récents, déchiffrée en texte dans le dossier temporaire.
//! Forme : `{jeu, documents, jeuDossier, workshop, profils: [{id, nom, actifs, sauvegarde?, sauvegardeNom?}]}`.
use regex::Regex;
use serde_json::{json, Value};
use std::path::Path;
use std::sync::OnceLock;
use tch_atelier::{Atelier, JEUX};

/// Identifiant Steam du jeu (dossier `steamapps/workshop/content/<id>`).
pub(crate) fn appid(game: &str) -> &'static str { if game == "ats" { "270880" } else { "227300" } }

/// Dossier du jeu dans les Documents (`<Documents>/Euro Truck Simulator 2`).
pub(crate) fn dossier_documents(documents: &Path, game: &str) -> std::path::PathBuf {
    let j = JEUX.iter().find(|j| j.code == game).unwrap_or(&JEUX[0]);
    documents.join(j.dossier)
}

/// Clés des mods actifs d'un profile.sii (`active_mods[0]: "clé|Nom"` → `clé`).
pub(crate) fn mods_actifs(texte: &str) -> Vec<String> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r#"(?m)^\s*active_mods\[\d+\]:\s*"([^"|]*)\|?[^"]*""#).expect("expression valide"));
    re.captures_iter(texte).map(|c| c[1].to_string()).collect()
}

/// Prépare la demande ; les sauvegardes déchiffrées sont écrites dans `tmp`.
pub(crate) fn preparer(game: &str, atelier: &Atelier, documents: &Path, dossier_jeu: Option<&Path>, tmp: &Path) -> Result<Value, String> {
    let liste = atelier.profiles()?;
    let mut profils = Vec::new();
    for (i, p) in liste.as_array().into_iter().flatten().filter(|p| p["game"] == game).enumerate() {
        let id = p["id"].as_str().unwrap_or("");
        let actifs = atelier.texte_profil(id).map(|t| mods_actifs(&t)).unwrap_or_default();
        let mut pr = json!({ "id": id, "nom": p["name"], "actifs": actifs });
        // Sauvegarde la plus récente des 3 profils les plus récents (les plus longues à lire)
        if i < 3 {
            let creneau = atelier.slots(id).ok().and_then(|s| s.as_array().and_then(|a| a.first().cloned()));
            if let Some(c) = creneau {
                if let Ok(txt) = atelier.texte_sauvegarde(id, c["slot"].as_str().unwrap_or("")) {
                    let f = tmp.join(format!("sauvegarde-{i}.sii"));
                    if std::fs::write(&f, txt).is_ok() {
                        pr["sauvegarde"] = json!(f.to_string_lossy());
                        pr["sauvegardeNom"] = c["label"].clone();
                    }
                }
            }
        }
        profils.push(pr);
    }
    let chemin = |p: &Path| json!(p.to_string_lossy());
    let workshop = dossier_jeu.and_then(|d| d.parent()?.parent().map(|s| s.join("workshop").join("content").join(appid(game))));
    Ok(json!({
        "jeu": game,
        "documents": chemin(&dossier_documents(documents, game)),
        "jeuDossier": dossier_jeu.map_or(Value::Null, chemin),
        "workshop": workshop.as_deref().map_or(Value::Null, chemin),
        "profils": profils,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mods_actifs_du_profil() {
        let t = "SiiNunit\n{\nuser_profile : x {\n active_mods: 3\n active_mods[0]: \"promods|ProMods 2.70\"\n  active_mods[1]: \"mod_workshop_package.00000000123|Carte\"\n active_mods[2]: \"sans_nom\"\n active_mods[x]: \"faux|Faux\"\n}\n}\n";
        assert_eq!(mods_actifs(t), ["promods", "mod_workshop_package.00000000123", "sans_nom"]);
        assert!(mods_actifs("").is_empty());
    }

    #[test]
    fn dossiers() {
        assert_eq!(dossier_documents(Path::new("/D"), "ats"), Path::new("/D/American Truck Simulator"));
        assert_eq!(dossier_documents(Path::new("/D"), "autre"), Path::new("/D/Euro Truck Simulator 2"));
        assert_eq!(appid("ats"), "270880");
        assert_eq!(appid("ets2"), "227300");
    }
}
