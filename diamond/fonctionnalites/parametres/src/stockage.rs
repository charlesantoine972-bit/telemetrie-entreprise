//! Lecture et écriture de `reglages.json` (G5 et G12, port de `lireReglages` / `ecrireReglages`).
//! Lecture : un fichier illisible n'est JAMAIS écrasé : il est renommé `reglages.corrompu-<date>.json`,
//! puis on repart de la copie de secours `reglages.bak.json` (refaite au plus une fois par 24 h).
//! Écriture : fichier `.tmp` puis renommage (une coupure ne laisse jamais un fichier à moitié écrit).
use serde_json::{Map, Value};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const UN_JOUR: Duration = Duration::from_secs(24 * 60 * 60);

/// État de la lecture, pour prévenir le joueur (« Réglages récupérés ») au démarrage.
#[derive(Debug, Clone, PartialEq)]
pub enum Lecture {
    /// Fichier lu normalement (copie de secours du jour faite si besoin).
    Ok,
    /// Pas encore de fichier (premier lancement).
    Absent,
    /// Fichier abîmé, mis de côté sous ce nom ; la copie de secours a été reprise.
    Restaure(PathBuf),
    /// Fichier abîmé, mis de côté sous ce nom ; pas de copie de secours : réglages par défaut.
    Defaut(PathBuf),
    /// Fichier présent mais impossible à ouvrir (droits, disque) : réglages par défaut en mémoire,
    /// et AUCUNE écriture tant que l'appli tourne (pour ne pas écraser un fichier qu'on n'a pas lu).
    Erreur(String),
}

impl Lecture {
    /// Même nom d'état que la version classique : `ok`, `absent`, `restaure`, `defaut` (+ `erreur`).
    pub fn etat(&self) -> &'static str {
        match self { Self::Ok => "ok", Self::Absent => "absent", Self::Restaure(_) => "restaure", Self::Defaut(_) => "defaut", Self::Erreur(_) => "erreur" }
    }
    /// Nom complet du fichier abîmé mis de côté, s'il y en a un.
    pub fn fichier_abime(&self) -> Option<&Path> {
        match self { Self::Restaure(f) | Self::Defaut(f) => Some(f), _ => None }
    }
    /// Faut-il prévenir le joueur ?
    pub fn a_signaler(&self) -> bool {
        matches!(self, Self::Restaure(_) | Self::Defaut(_) | Self::Erreur(_))
    }
}

/// `reglages.json` → `reglages<suffixe>.json`.
fn voisin(fichier: &Path, suffixe: &str) -> PathBuf {
    let nom = fichier.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let base = nom.strip_suffix(".json").unwrap_or(&nom);
    fichier.with_file_name(format!("{base}{suffixe}.json"))
}

/// Chemin de la copie de secours (`reglages.bak.json`).
pub fn fichier_secours(fichier: &Path) -> PathBuf { voisin(fichier, ".bak") }

enum Echec { Absent, Abime, Autre(String) }

fn lire_json(fichier: &Path) -> Result<Map<String, Value>, Echec> {
    let octets = std::fs::read(fichier).map_err(|e| match e.kind() {
        ErrorKind::NotFound => Echec::Absent,
        _ => Echec::Autre(e.to_string()),
    })?;
    match serde_json::from_str::<Value>(&String::from_utf8_lossy(&octets)) {
        Ok(Value::Object(m)) => Ok(m),
        _ => Err(Echec::Abime),
    }
}

/// `new Date(ms).toISOString()` (UTC, millisecondes), sans bibliothèque de dates.
pub fn date_iso(ms: u128) -> String {
    let (s, milli) = ((ms / 1000) as i64, (ms % 1000) as u32);
    let (jours, sec) = (s.div_euclid(86_400), s.rem_euclid(86_400));
    // Conversion jours → date civile (algorithme de Howard Hinnant).
    let z = jours + 719_468;
    let ere = z.div_euclid(146_097);
    let doe = z - ere * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let jour = doy - (153 * mp + 2) / 5 + 1;
    let mois = if mp < 10 { mp + 3 } else { mp - 9 };
    let annee = yoe + ere * 400 + i64::from(mois <= 2);
    format!("{annee:04}-{mois:02}-{jour:02}T{:02}:{:02}:{:02}.{milli:03}Z", sec / 3600, sec % 3600 / 60, sec % 60)
}

/// Maintenant, en millisecondes depuis 1970.
pub fn maintenant() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis())
}

/// `lireReglages(file, maintenant)` : renvoie les réglages lus (objet brut) et l'état.
pub fn lire_reglages(fichier: &Path, maintenant_ms: u128) -> (Map<String, Value>, Lecture) {
    match lire_json(fichier) {
        Err(Echec::Absent) => (Map::new(), Lecture::Absent),
        Err(Echec::Autre(e)) => (Map::new(), Lecture::Erreur(e)),
        Err(Echec::Abime) => {
            let date = date_iso(maintenant_ms).replace([':', '.'], "-");
            let garde = voisin(fichier, &format!(".corrompu-{date}"));
            let _ = std::fs::rename(fichier, &garde);
            match lire_json(&fichier_secours(fichier)) {
                Ok(m) => (m, Lecture::Restaure(garde)),
                Err(_) => (Map::new(), Lecture::Defaut(garde)),
            }
        }
        Ok(lus) => {
            // Fichier lisible : copie de secours du jour (au plus une fois par 24 h).
            let secours = fichier_secours(fichier);
            let instant = UNIX_EPOCH + Duration::from_millis(maintenant_ms as u64);
            let ancienne = std::fs::metadata(&secours).and_then(|m| m.modified()).ok()
                .is_none_or(|date| instant.duration_since(date).is_ok_and(|age| age > UN_JOUR));
            if ancienne {
                if let Ok(texte) = serde_json::to_string_pretty(&lus) { let _ = ecrire_atomique(&secours, &texte); }
            }
            (lus, Lecture::Ok)
        }
    }
}

/// Écriture atomique : `<fichier>.tmp` puis renommage. Le `.tmp` est retiré en cas d'échec.
pub fn ecrire_atomique(fichier: &Path, texte: &str) -> std::io::Result<()> {
    if let Some(parent) = fichier.parent() { std::fs::create_dir_all(parent)?; }
    let mut tmp = fichier.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    let resultat = std::fs::write(&tmp, texte).and_then(|_| std::fs::rename(&tmp, fichier));
    if resultat.is_err() { let _ = std::fs::remove_file(&tmp); }
    resultat
}

/// `ecrireReglages(file, settings)` : JSON lisible (2 espaces), écriture atomique.
pub fn ecrire_reglages(fichier: &Path, reglages: &Value) -> std::io::Result<()> {
    let texte = serde_json::to_string_pretty(reglages).map_err(std::io::Error::other)?;
    ecrire_atomique(fichier, &texte)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn dossier(nom: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("tch-parametres-stockage-{nom}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    fn lire(f: &Path) -> Value { serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap() }
    const MIDI: u128 = 1_795_780_800_000; // 27 novembre 2026, 12 h UTC

    #[test]
    fn date_comme_to_iso_string() {
        assert_eq!(date_iso(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(date_iso(MIDI), "2026-11-27T12:00:00.000Z");
        assert_eq!(date_iso(951_782_400_123), "2000-02-29T00:00:00.123Z");
    }

    // Port de « réglages : un reglages.json abîmé n'est jamais écrasé, écriture atomique (G5, G12) »
    #[test]
    fn fichier_abime_jamais_ecrase_et_ecriture_atomique() {
        let d = dossier("g5");
        let f = d.join("reglages.json");
        let bak = d.join("reglages.bak.json");
        assert_eq!(lire_reglages(&f, maintenant()), (Map::new(), Lecture::Absent));
        ecrire_reglages(&f, &json!({ "pseudo": "James" })).unwrap();
        assert!(!d.join("reglages.json.tmp").exists(), "pas de fichier temporaire laissé");
        let (lus, etat) = lire_reglages(&f, maintenant());
        assert_eq!((Value::Object(lus), etat), (json!({ "pseudo": "James" }), Lecture::Ok));
        assert_eq!(lire(&bak), json!({ "pseudo": "James" }), "copie de secours du jour");
        // la copie de secours n'est refaite qu'une fois par jour
        ecrire_reglages(&f, &json!({ "pseudo": "Jo" })).unwrap();
        lire_reglages(&f, maintenant());
        assert_eq!(lire(&bak)["pseudo"], "James");
        // ... mais elle l'est le lendemain
        lire_reglages(&f, maintenant() + 25 * 3_600_000);
        assert_eq!(lire(&bak)["pseudo"], "Jo");
        ecrire_reglages(&bak, &json!({ "pseudo": "James" })).unwrap();
        // fichier abîmé : mis de côté (jamais effacé), copie de secours reprise
        std::fs::write(&f, r#"{"pseudo": "Jo", "look": {"#).unwrap();
        let (lus, etat) = lire_reglages(&f, MIDI);
        assert_eq!(etat.etat(), "restaure");
        assert_eq!(lus["pseudo"], "James");
        assert!(!f.exists());
        let garde = etat.fichier_abime().unwrap();
        assert_eq!(std::fs::read_to_string(garde).unwrap(), r#"{"pseudo": "Jo", "look": {"#);
        assert_eq!(garde.file_name().unwrap(), "reglages.corrompu-2026-11-27T12-00-00-000Z.json");
        // abîmé et pas de copie de secours : réglages par défaut, fichier abîmé gardé
        std::fs::remove_file(&bak).unwrap();
        std::fs::write(&f, "null").unwrap();
        let (lus, etat) = lire_reglages(&f, MIDI + 3_600_000);
        assert_eq!(etat.etat(), "defaut");
        assert!(lus.is_empty());
        assert!(etat.fichier_abime().unwrap().exists());
        assert!(etat.a_signaler());
    }

    #[test]
    fn echec_d_ecriture_ne_laisse_rien() {
        let d = dossier("echec");
        let f = d.join("reglages.json");
        std::fs::write(&f, "{\"pseudo\":\"James\"}").unwrap();
        std::fs::create_dir_all(d.join("reglages.json.tmp")).unwrap(); // le .tmp ne peut pas être créé
        assert!(ecrire_reglages(&f, &json!({ "pseudo": "Jo" })).is_err());
        assert_eq!(lire(&f)["pseudo"], "James", "l'ancien fichier est intact");
    }
}
