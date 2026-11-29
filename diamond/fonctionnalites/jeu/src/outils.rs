//! Petits outils communs : empreinte SHA-256, dates ISO, codes d'erreur comme Node, chemins.
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

/// Empreinte SHA-256 en hexadécimal minuscule.
pub fn sha256_hex(octets: &[u8]) -> String {
    Sha256::digest(octets).iter().map(|b| format!("{b:02x}")).collect()
}

/// Millisecondes depuis 1970 (avec fraction, comme `stat.mtimeMs`).
pub fn millis(t: SystemTime) -> f64 {
    t.duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_nanos() as f64 / 1e6)
}

/// `new Date(ms).toISOString()` (UTC), sans bibliothèque de dates.
pub fn date_iso(t: SystemTime) -> String {
    let ms = t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis()) as i64;
    let (s, milli) = (ms.div_euclid(1000), ms.rem_euclid(1000));
    let (jours, sec) = (s.div_euclid(86_400), s.rem_euclid(86_400));
    // Jours → date civile (algorithme de Howard Hinnant).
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

/// Code d'erreur au format de Node (`ENOENT`, `EBUSY`, `EPERM`…), repris dans les messages et le contrat.
pub fn code_erreur(e: &std::io::Error) -> String {
    let code = match (cfg!(windows), e.raw_os_error()) {
        (true, Some(32 | 33)) => "EBUSY",
        (true, Some(5)) => "EPERM",
        (true, Some(2 | 3)) => "ENOENT",
        (true, Some(112)) => "ENOSPC",
        (false, Some(1)) => "EPERM",
        (false, Some(2)) => "ENOENT",
        (false, Some(13)) => "EACCES",
        (false, Some(16)) => "EBUSY",
        (false, Some(20)) => "ENOTDIR",
        (false, Some(21)) => "EISDIR",
        (false, Some(28)) => "ENOSPC",
        (false, Some(30)) => "EROFS",
        _ => match e.kind() {
            std::io::ErrorKind::NotFound => "ENOENT",
            std::io::ErrorKind::PermissionDenied => if cfg!(windows) { "EPERM" } else { "EACCES" },
            _ => "EIO",
        },
    };
    code.to_string()
}

/// `path.normalize` (le principal) : sous Windows, `/` devient `\` et les séparateurs doublés sont fusionnés.
pub fn normaliser(chemin: &str) -> PathBuf {
    if !cfg!(windows) { return PathBuf::from(chemin); }
    let c = chemin.replace('/', "\\");
    let (debut, reste) = if let Some(r) = c.strip_prefix("\\\\") { ("\\\\", r) } else { ("", c.as_str()) };
    let mut propre = String::from(debut);
    for ch in reste.chars() {
        if ch == '\\' && propre.ends_with('\\') && propre.len() > debut.len() { continue; }
        propre.push(ch);
    }
    PathBuf::from(propre)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn empreinte_et_date() {
        assert_eq!(sha256_hex(b"hello world"), "b94d27b9934d3e08a52e52d7da7dabfac484efe37a5380ee9088f7ace2efcde9");
        assert_eq!(date_iso(UNIX_EPOCH + Duration::from_millis(1_795_780_800_123)), "2026-11-27T12:00:00.123Z");
        assert_eq!(millis(UNIX_EPOCH + Duration::from_micros(1_500)), 1.5);
    }

    #[test]
    fn codes_d_erreur() {
        let e = std::fs::read("/n/existe/pas").unwrap_err();
        assert_eq!(code_erreur(&e), "ENOENT");
        assert_eq!(code_erreur(&std::io::Error::other("x")), "EIO");
    }
}
