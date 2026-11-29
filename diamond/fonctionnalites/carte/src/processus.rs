//! Outils communs aux programmes séparés : lancement sans fenêtre ni shell, lecture des lignes, dates.
use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::process::Command;
use std::sync::mpsc::Sender;
use std::time::{SystemTime, UNIX_EPOCH};

/// Commande prête à lancer `programme` directement (jamais de `cmd /c` ni de shell). Sous Windows :
/// aucune fenêtre de console, et priorité basse si `basse` (le jeu reste fluide).
pub fn commande(programme: &Path, basse: bool) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(programme);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x0000_4000;
        c.creation_flags(CREATE_NO_WINDOW | if basse { BELOW_NORMAL_PRIORITY_CLASS } else { 0 });
    }
    #[cfg(not(windows))]
    let _ = basse; // extraire.cjs se met lui-même en priorité basse (os.setPriority)
    c
}

/// Ce qu'envoie un fil de lecture : une ligne (sans le saut de ligne), de la sortie (`true`) ou des erreurs.
pub struct Ligne { pub sortie: bool, pub texte: String }

/// Lit `flux` ligne par ligne dans un fil à part et envoie chaque ligne. S'arrête à la fin du flux.
pub fn lire_lignes<R: Read + Send + 'static>(flux: R, sortie: bool, tx: Sender<Ligne>) {
    std::thread::spawn(move || {
        let mut r = BufReader::new(flux);
        let mut tampon = Vec::new();
        loop {
            tampon.clear();
            match r.read_until(b'\n', &mut tampon) {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    let mut t = String::from_utf8_lossy(&tampon).into_owned();
                    while t.ends_with('\n') || t.ends_with('\r') { t.pop(); }
                    if tx.send(Ligne { sortie, texte: t }).is_err() { break; }
                }
            }
        }
    });
}

/// Message d'une ligne `@TCH {…}` (sinon rien).
pub fn message_tch(ligne: &str) -> Option<serde_json::Value> {
    serde_json::from_str(ligne.strip_prefix("@TCH ")?).ok()
}

/// Millisecondes depuis 1970, arrondies (comme `Math.round(st.mtimeMs)`).
pub fn ms(t: SystemTime) -> i64 {
    match t.duration_since(UNIX_EPOCH) {
        Ok(d) => ((d.as_nanos() + 500_000) / 1_000_000) as i64,
        Err(e) => -(((e.duration().as_nanos() + 499_999) / 1_000_000) as i64),
    }
}

/// Date au format `new Date().toISOString()` : `2026-11-29T10:20:30.123Z`.
pub fn iso(t: SystemTime) -> String {
    let d = t.duration_since(UNIX_EPOCH).unwrap_or_default();
    let (s, milli) = (d.as_secs() as i64, d.subsec_millis());
    let (jours, sec) = (s.div_euclid(86_400), s.rem_euclid(86_400));
    // Jour civil depuis le nombre de jours (algorithme de H. Hinnant)
    let z = jours + 719_468;
    let ere = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let jour = doy - (153 * mp + 2) / 5 + 1;
    let mois = if mp < 10 { mp + 3 } else { mp - 9 };
    let annee = yoe + ere * 400 + i64::from(mois <= 2);
    format!("{annee:04}-{mois:02}-{jour:02}T{:02}:{:02}:{:02}.{milli:03}Z", sec / 3600, sec % 3600 / 60, sec % 60)
}

/// Nom de dossier tiré de la date : `toISOString().replace(/[:.]/g, '-')`.
pub fn horodatage(t: SystemTime) -> String { iso(t).replace([':', '.'], "-") }

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn dates() {
        let t = UNIX_EPOCH + Duration::from_millis(1_795_947_630_123);
        assert_eq!(iso(t), "2026-11-29T10:20:30.123Z");
        assert_eq!(horodatage(t), "2026-11-29T10-20-30-123Z");
        assert_eq!(iso(UNIX_EPOCH + Duration::from_secs(951_782_400)), "2000-02-29T00:00:00.000Z");
        assert_eq!(ms(UNIX_EPOCH + Duration::from_nanos(1_499_999)), 1);
        assert_eq!(ms(UNIX_EPOCH + Duration::from_nanos(1_500_000)), 2);
    }

    #[test]
    fn lignes_tch() {
        assert_eq!(message_tch("@TCH {\"a\":1}").unwrap()["a"], 1);
        assert!(message_tch("@TCH pas du json").is_none());
        assert!(message_tch("{\"a\":1}").is_none());
    }
}
