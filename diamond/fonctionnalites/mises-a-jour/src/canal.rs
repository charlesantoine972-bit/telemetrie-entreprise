//! Canal Diamond sur GitHub Releases : quelle Release est la plus récente, et que contient sa fiche
//! `diamond-latest.json`. Fonctions pures (testées sans réseau).
//!
//! Seules les étiquettes `vX.Y.Z-diamond.N` comptent : Diamond ne prend jamais une version officielle
//! ou bêta pour une mise à jour (et inversement, voir G19 du tableau de bord).
use serde_json::Value;

/// Dépôt fixe : jamais une adresse venant de l'interface.
pub const DEPOT: &str = "charlesantoine972-bit/telemetrie-entreprise";
pub const FICHE: &str = "diamond-latest.json";

/// Numéro comparable : (X, Y, Z, N) d'une étiquette `vX.Y.Z-diamond.N`.
pub type Numero = (u64, u64, u64, u64);

pub fn lire_etiquette(t: &str) -> Option<Numero> {
    let reste = t.strip_prefix('v')?;
    let (version, n) = reste.split_once("-diamond.")?;
    let mut p = version.split('.');
    let nombre = |s: Option<&str>| s.filter(|s| !s.is_empty() && s.len() <= 6 && s.bytes().all(|b| b.is_ascii_digit()))?.parse().ok();
    let num = (nombre(p.next())?, nombre(p.next())?, nombre(p.next())?, nombre(Some(n))?);
    if p.next().is_some() { return None; }
    Some(num)
}

/// Numéro du programme en cours (`0.3.0`) : N = 0, toute Release `0.3.0-diamond.N` n'est donc PAS plus récente
/// (même version publiée deux fois) ; il faut un X.Y.Z supérieur.
pub fn lire_version(v: &str) -> Option<Numero> {
    let mut p = v.split('.');
    let mut nombre = || p.next().and_then(|s| s.parse().ok());
    Some((nombre()?, nombre()?, nombre()?, 0))
}

/// Dans la liste des Releases (API GitHub), la plus récente du canal Diamond (ni brouillon), si elle
/// est plus récente que `actuelle`. Renvoie son étiquette.
pub fn plus_recente(releases: &Value, actuelle: &str) -> Option<String> {
    let actuelle = lire_version(actuelle)?;
    releases.as_array()?.iter()
        .filter(|r| r["draft"] != true)
        .filter_map(|r| { let t = r["tag_name"].as_str()?; Some((lire_etiquette(t)?, t.to_string())) })
        .filter(|(n, _)| (n.0, n.1, n.2) > (actuelle.0, actuelle.1, actuelle.2))
        .max_by_key(|(n, _)| *n)
        .map(|(_, t)| t)
}

/// Fiche publiée avec chaque Release Diamond par le workflow.
#[derive(Debug, Clone, PartialEq)]
pub struct Fiche {
    pub version: String,
    pub fichier: String,
    pub sha256: String,
    pub taille: u64,
    pub notes: String,
}

pub fn lire_fiche(v: &Value) -> Result<Fiche, String> {
    let texte = |k: &str| v[k].as_str().map(str::to_string);
    let fichier = texte("fichier").filter(|f| f.len() <= 120 && f.ends_with(".exe")
        && f.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)))
        .ok_or("Fiche de mise à jour invalide (fichier).")?;
    let sha256 = texte("sha256").map(|s| s.to_ascii_lowercase())
        .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or("Fiche de mise à jour invalide (empreinte).")?;
    let taille = v["taille"].as_u64().filter(|t| (1..=500 * 1024 * 1024).contains(t)).ok_or("Fiche de mise à jour invalide (taille).")?;
    let version = texte("version").filter(|s| lire_version(s).is_some()).ok_or("Fiche de mise à jour invalide (version).")?;
    let notes: String = texte("notes").unwrap_or_default().chars().take(200).collect();
    Ok(Fiche { version, fichier, sha256, taille, notes })
}

/// Adresses fixes, construites à partir d'une étiquette et d'un nom de fichier déjà vérifiés.
pub fn adresse_liste() -> String { format!("https://api.github.com/repos/{DEPOT}/releases?per_page=30") }
pub fn adresse_fichier(etiquette: &str, fichier: &str) -> String {
    format!("https://github.com/{DEPOT}/releases/download/{etiquette}/{fichier}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn etiquettes() {
        assert_eq!(lire_etiquette("v0.4.0-diamond.1"), Some((0, 4, 0, 1)));
        assert_eq!(lire_etiquette("v0.13.36-beta.11"), None, "la bêta n'est jamais une mise à jour de Diamond");
        assert_eq!(lire_etiquette("v0.13.35"), None);
        assert_eq!(lire_etiquette("v0.4-diamond.1"), None);
        assert_eq!(lire_etiquette("v0.4.0.1-diamond.1"), None);
        assert_eq!(lire_etiquette("v0.4.x-diamond.1"), None);
    }

    #[test]
    fn choix_de_la_plus_recente() {
        let l = json!([
            { "tag_name": "v0.13.36-beta.11" }, { "tag_name": "v0.13.35" },
            { "tag_name": "v0.3.0-diamond.1" }, { "tag_name": "v0.5.0-diamond.1", "draft": true },
            { "tag_name": "v0.4.0-diamond.1" }, { "tag_name": "v0.4.0-diamond.2" }
        ]);
        assert_eq!(plus_recente(&l, "0.3.0").as_deref(), Some("v0.4.0-diamond.2"));
        assert_eq!(plus_recente(&l, "0.4.0"), None, "même version : rien à faire");
        assert_eq!(plus_recente(&json!([]), "0.3.0"), None);
    }

    #[test]
    fn fiche() {
        let bonne = json!({ "version": "0.4.0", "fichier": "Truck-and-Coach-Hub-Diamond-Setup-0.4.0-diamond.1.exe",
            "sha256": "A".repeat(64), "taille": 28_000_000, "notes": "Diamond 0.4" });
        let f = lire_fiche(&bonne).unwrap();
        assert_eq!(f.sha256, "a".repeat(64));
        assert_eq!(adresse_fichier("v0.4.0-diamond.1", &f.fichier),
            "https://github.com/charlesantoine972-bit/telemetrie-entreprise/releases/download/v0.4.0-diamond.1/Truck-and-Coach-Hub-Diamond-Setup-0.4.0-diamond.1.exe");
        for (k, v) in [("fichier", json!("../autre.exe")), ("fichier", json!("x.msi")), ("sha256", json!("12")), ("taille", json!(0)), ("version", json!("x"))] {
            let mut m = bonne.clone();
            m[k] = v;
            assert!(lire_fiche(&m).is_err(), "{k}");
        }
    }
}
