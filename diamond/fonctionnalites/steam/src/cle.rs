//! Clé Steam Web API rangée dans `integrations.json` (dossier de données de Diamond), toujours chiffrée.
//! Port de `readSteamApiKey`, `writeSteamApiKey`, `clearSteamApiKey` et `integration:status` (main.js).
//!
//! Défauts de la version classique corrigés :
//! - S20 : un fichier abîmé ne bloque plus rien. Il compte comme « pas de clé » ; on peut ressaisir la clé
//!   (le fichier est alors réécrit proprement) ou l'effacer (le fichier abîmé est supprimé).
//! - S22 / G12 : écriture atomique (`.tmp` puis renommage) ; une lecture ne réécrit JAMAIS le fichier
//!   (DPAPI n'a pas de « rechiffrement » à faire) ; lecture-modification-écriture protégées par un verrou.
use crate::chiffrement::{Chiffreur, Systeme};
use crate::profil::{self, cle_api_valide};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Map, Value};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub const FICHIER: &str = "integrations.json";
/// Format de Diamond : « dpapi1: » + base64 du bloc DPAPI. Différent du format d'Electron (illisible ici).
const PREFIXE: &str = "dpapi1:";
const CHAMP: &str = "steamApiKey";

static VERROU: Mutex<()> = Mutex::new(());

enum Contenu {
    Absent,
    Lu(Map<String, Value>),
    Abime,
}

fn chemin(dossier: &Path) -> PathBuf {
    dossier.join(FICHIER)
}

fn lire_fichier(f: &Path) -> Contenu {
    match fs::read_to_string(f) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Contenu::Absent,
        Err(_) => Contenu::Abime,
        Ok(t) => match serde_json::from_str::<Value>(&t) {
            Ok(Value::Object(m)) => Contenu::Lu(m),
            _ => Contenu::Abime,
        },
    }
}

/// Écrit `fichier.tmp`, le force sur le disque, puis le renomme : jamais de fichier à moitié écrit.
pub(crate) fn ecrire_atomique(f: &Path, texte: &str) -> Result<(), String> {
    let echec = |e: std::io::Error| format!("Impossible d’écrire {} : {e}", f.file_name().unwrap_or_default().to_string_lossy());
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

fn verrou() -> std::sync::MutexGuard<'static, ()> {
    VERROU.lock().unwrap_or_else(|e| e.into_inner())
}

/// `readSteamApiKey` : la clé en clair, ou "" s'il n'y en a pas (fichier absent ou abîmé = pas de clé).
pub fn lire_cle_avec(dossier: &Path, ch: &dyn Chiffreur) -> Result<String, String> {
    let _v = verrou();
    let Contenu::Lu(m) = lire_fichier(&chemin(dossier)) else { return Ok(String::new()) };
    let texte = match m.get(CHAMP) {
        Some(Value::String(s)) if !s.is_empty() => s.clone(),
        _ => return Ok(String::new()),
    };
    let illisible = || "La clé Steam enregistrée ne peut pas être relue. Enregistre-la de nouveau.".to_string();
    let b64 = texte.strip_prefix(PREFIXE).ok_or_else(illisible)?;
    let bloc = STANDARD.decode(b64).map_err(|_| illisible())?;
    let clair = String::from_utf8(ch.dechiffrer(&bloc)?).map_err(|_| illisible())?;
    if !cle_api_valide(&clair) {
        return Err(illisible());
    }
    Ok(clair)
}

/// `setSteamApiKey(key)` : vérifie, chiffre puis enregistre. Réponse `{configured: true}`.
pub fn ecrire_cle_avec(dossier: &Path, cle: &str, ch: &dyn Chiffreur) -> Result<Value, String> {
    if !cle_api_valide(cle) {
        return Err(profil::message_cle_invalide());
    }
    let bloc = ch.chiffrer(cle.as_bytes())?;
    let _v = verrou();
    let f = chemin(dossier);
    let mut m = match lire_fichier(&f) {
        Contenu::Lu(m) => m,
        Contenu::Absent | Contenu::Abime => Map::new(), // S20 : un fichier abîmé est remplacé
    };
    m.insert(CHAMP.into(), Value::String(format!("{PREFIXE}{}", STANDARD.encode(bloc))));
    ecrire_atomique(&f, &serde_json::to_string_pretty(&Value::Object(m)).unwrap_or_default())?;
    Ok(json!({ "configured": true }))
}

/// `clearSteamApiKey()` : retire la clé (et le fichier s'il devient vide, ou s'il est abîmé). `{configured: false}`.
pub fn effacer_cle(dossier: &Path) -> Result<Value, String> {
    let _v = verrou();
    let f = chemin(dossier);
    let supprimer = |f: &Path| match fs::remove_file(f) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("Impossible d’effacer la clé Steam : {e}")),
        _ => Ok(()),
    };
    match lire_fichier(&f) {
        Contenu::Absent => {}
        Contenu::Abime => supprimer(&f)?,
        Contenu::Lu(mut m) => {
            m.remove(CHAMP);
            if m.is_empty() {
                supprimer(&f)?;
            } else {
                ecrire_atomique(&f, &serde_json::to_string_pretty(&Value::Object(m)).unwrap_or_default())?;
            }
        }
    }
    Ok(json!({ "configured": false }))
}

/// `integrationStatus()` : `{steamKeyConfigured, discordClientId}`. Ne rejette jamais (S20).
/// `discord_client_id` vient des réglages, lus par l'appelant.
pub fn statut_integration(dossier: &Path, discord_client_id: &str) -> Value {
    let _v = verrou();
    let configuree = match lire_fichier(&chemin(dossier)) {
        Contenu::Lu(m) => matches!(m.get(CHAMP), Some(Value::String(s)) if !s.is_empty()),
        _ => false,
    };
    json!({ "steamKeyConfigured": configuree, "discordClientId": discord_client_id })
}

/// `setSteamApiKey` avec le chiffrement du système.
pub fn ecrire_cle(dossier: &Path, cle: &str) -> Result<Value, String> {
    ecrire_cle_avec(dossier, cle, &Systeme)
}

/// `steamProfile()` : clé enregistrée + SteamID des réglages (fourni par l'appelant).
pub fn profil_steam(dossier: &Path, steam_id: &str) -> Result<Value, String> {
    let cle = lire_cle_avec(dossier, &Systeme)?;
    if cle.is_empty() {
        return Err("Enregistre une clé Steam Web API dans les options.".into());
    }
    profil::profil(&cle, steam_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Faux chiffrement (inversion des octets) : seulement pour tester le fichier.
    struct Faux;
    impl Chiffreur for Faux {
        fn chiffrer(&self, c: &[u8]) -> Result<Vec<u8>, String> { Ok(c.iter().map(|b| !b).collect()) }
        fn dechiffrer(&self, c: &[u8]) -> Result<Vec<u8>, String> { Ok(c.iter().map(|b| !b).collect()) }
    }
    const CLE: &str = "0123456789abcdef0123456789abcdef";

    fn dossier(nom: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("tch-steam-{nom}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn aller_retour_sans_clair_sur_le_disque() {
        let d = dossier("aller");
        assert_eq!(lire_cle_avec(&d, &Faux).unwrap(), "");
        assert_eq!(statut_integration(&d, "123")["steamKeyConfigured"], false);
        assert_eq!(ecrire_cle_avec(&d, CLE, &Faux).unwrap(), json!({"configured": true}));
        let brut = fs::read_to_string(d.join(FICHIER)).unwrap();
        assert!(!brut.contains(CLE) && brut.contains("dpapi1:"));
        assert!(!d.join("integrations.json.tmp").exists());
        assert_eq!(lire_cle_avec(&d, &Faux).unwrap(), CLE);
        assert_eq!(statut_integration(&d, "123"), json!({"steamKeyConfigured": true, "discordClientId": "123"}));
        assert_eq!(effacer_cle(&d).unwrap(), json!({"configured": false}));
        assert!(!d.join(FICHIER).exists());
        assert_eq!(effacer_cle(&d).unwrap(), json!({"configured": false}));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn s20_fichier_abime() {
        let d = dossier("abime");
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join(FICHIER), "{\"steamApiKey\": \"dpapi1:AAA").unwrap(); // coupure pendant l'écriture
        assert_eq!(lire_cle_avec(&d, &Faux).unwrap(), "");
        assert_eq!(statut_integration(&d, "")["steamKeyConfigured"], false);
        effacer_cle(&d).unwrap();
        assert!(!d.join(FICHIER).exists());
        fs::write(d.join(FICHIER), "[1,2]").unwrap();
        ecrire_cle_avec(&d, CLE, &Faux).unwrap();
        assert_eq!(lire_cle_avec(&d, &Faux).unwrap(), CLE);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn garde_les_autres_champs_et_refuse_les_mauvaises_cles() {
        let d = dossier("champs");
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join(FICHIER), r#"{"autre": 1, "steamApiKey": "djEw...format-electron"}"#).unwrap();
        assert_eq!(statut_integration(&d, "")["steamKeyConfigured"], true);
        assert!(lire_cle_avec(&d, &Faux).unwrap_err().contains("Enregistre-la de nouveau"));
        assert!(ecrire_cle_avec(&d, "pas-une-cle", &Faux).unwrap_err().contains("32 caractères"));
        effacer_cle(&d).unwrap();
        assert_eq!(fs::read_to_string(d.join(FICHIER)).unwrap().replace(char::is_whitespace, ""), r#"{"autre":1}"#);
        let _ = fs::remove_dir_all(&d);
    }

    #[cfg(not(windows))]
    #[test]
    fn hors_windows_jamais_en_clair() {
        let d = dossier("systeme");
        assert_eq!(ecrire_cle(&d, CLE).unwrap_err(), crate::chiffrement::INDISPONIBLE);
        assert!(!d.join(FICHIER).exists());
        assert_eq!(profil_steam(&d, "76561198000000000").unwrap_err(), "Enregistre une clé Steam Web API dans les options.");
    }
}
