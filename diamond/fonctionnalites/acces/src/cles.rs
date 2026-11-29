//! Clés d'activation (préparation, sans serveur). Port de `src/acces/cles.js`.
//!
//! Format : TCH-XXXX-XXXX-XXXX-C
//!   - 12 caractères aléatoires en base 32 « de Crockford » (sans I, L, O, U : pas de confusion 0/O, 1/I) ;
//!   - C = caractère de contrôle, pour repérer une faute de frappe AVANT d'interroger le serveur.
//!
//! Important : un format correct ne veut PAS dire que la clé est valide. Seul le serveur saura si une clé existe,
//! ce qu'elle donne, si elle a expiré ou déjà servi. L'aperçu local simule ce fonctionnement mais ne protège rien.
use crate::{js_nombre, js_vrai};
use chrono::{DateTime, Local, NaiveDate, NaiveDateTime, TimeZone, Utc};
use serde_json::{json, Value};

pub const ALPHA: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
pub const PREFIXE: &str = "TCH";

fn rang_alpha(c: u8) -> Option<usize> {
    ALPHA.iter().position(|a| *a == c)
}

/// Caractère de contrôle des 12 caractères du corps.
pub fn caractere_controle(corps: &str) -> char {
    let mut somme: usize = 0;
    for (i, c) in corps.bytes().enumerate() {
        somme = (somme * 31 + rang_alpha(c).unwrap_or(0) * (i + 7)) % 32;
    }
    ALPHA[somme] as char
}

/// Fabrique une clé à partir de 12 octets (aléatoires en vrai, fixes dans les tests).
pub fn cle_depuis_octets(octets: [u8; 12]) -> String {
    let corps: String = octets.iter().map(|b| ALPHA[(*b % 32) as usize] as char).collect();
    format!("{PREFIXE}-{}-{}-{}-{}", &corps[..4], &corps[4..8], &corps[8..], caractere_controle(&corps))
}

/// Nouvelle clé aléatoire (générateur du système).
pub fn generer_cle() -> Result<String, String> {
    let mut o = [0u8; 12];
    getrandom::fill(&mut o).map_err(|_| "Le générateur aléatoire du système est indisponible.".to_string())?;
    Ok(cle_depuis_octets(o))
}

/// Accepte minuscules, espaces, tirets manquants et les confusions courantes (O→0, I/L→1).
pub fn normaliser_cle(saisie: &str) -> Option<String> {
    let mut s: String = saisie.to_uppercase().chars().filter(|c| !c.is_whitespace() && *c != '_' && *c != '-').collect();
    if let Some(reste) = s.strip_prefix(PREFIXE) {
        s = reste.to_string();
    }
    let s = s.replace('O', "0").replace(['I', 'L'], "1");
    if s.len() != 13 || !s.bytes().all(|b| rang_alpha(b).is_some()) {
        return None;
    }
    Some(format!("{PREFIXE}-{}-{}-{}-{}", &s[..4], &s[4..8], &s[8..12], &s[12..]))
}

/// Bon format ET bon caractère de contrôle.
pub fn bien_formee(saisie: &str) -> bool {
    normaliser_cle(saisie).is_some_and(|k| {
        let corps = k[4..18].replace('-', "");
        k[19..].starts_with(caractere_controle(&corps))
    })
}

/// Lecture d'une date comme `Date.parse` pour les formats utiles : `AAAA-MM-JJ` (minuit UTC),
/// `AAAA-MM-JJTHH:MM[:SS[.mmm]]` (heure locale, ce qu'envoie l'interface) et ISO avec fuseau (`Z`, `+01:00`).
pub fn lire_date(s: &str) -> Option<DateTime<Utc>> {
    let s = s.trim();
    if let Ok(d) = DateTime::parse_from_rfc3339(s) {
        return Some(d.with_timezone(&Utc));
    }
    for f in ["%Y-%m-%dT%H:%M%:z", "%Y-%m-%dT%H:%M%#z"] {
        if let Ok(d) = DateTime::parse_from_str(s, f) {
            return Some(d.with_timezone(&Utc));
        }
    }
    if let Ok(d) = NaiveDate::parse_from_str(s, "%Y-%m-%d") {
        return Some(Utc.from_utc_datetime(&d.and_hms_opt(0, 0, 0)?));
    }
    for f in ["%Y-%m-%dT%H:%M:%S%.f", "%Y-%m-%dT%H:%M"] {
        if let Ok(d) = NaiveDateTime::parse_from_str(s, f) {
            return Local.from_local_datetime(&d).earliest().map(|d| d.with_timezone(&Utc));
        }
    }
    None
}

/// `toISOString()` : `2026-12-01T22:59:59.000Z`.
pub fn date_iso(d: DateTime<Utc>) -> String {
    d.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string()
}

fn js_chaine(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        autre => autre.to_string(),
    }
}

/// `validateGrant` : ce qu'une clé donne (rang et/ou permissions, date de fin, nombre d'utilisations).
pub fn valider_don(g: &Value) -> Result<Value, String> {
    let rang = if js_vrai(&g["rank"]) { Value::String(js_chaine(&g["rank"])) } else { Value::Null };
    let perms: Vec<String> = g["perms"].as_array().map(|l| l.iter().map(js_chaine).collect()).unwrap_or_default();
    let mut fin = Value::Null;
    if js_vrai(&g["expiresAt"]) {
        let d = g["expiresAt"].as_str().and_then(lire_date).ok_or("Date de fin invalide.")?;
        fin = Value::String(date_iso(d));
    }
    let mut max = 1i64;
    if !g["maxUses"].is_null() {
        let n = js_nombre(&g["maxUses"]);
        if n.fract() != 0.0 || !(1.0..=1000.0).contains(&n) {
            return Err("Utilisations : de 1 à 1000.".into());
        }
        max = n as i64;
    }
    if rang.is_null() && perms.is_empty() {
        return Err("Une clé doit donner un rang ou au moins une permission.".into());
    }
    Ok(json!({ "rank": rang, "perms": perms, "expiresAt": fin, "maxUses": max }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fabrication_et_controle() {
        let k = cle_depuis_octets([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 31]);
        assert_eq!(&k[..18], "TCH-0123-4567-89AZ");
        assert!(bien_formee(&k));
        assert!(bien_formee(&k.to_lowercase().replace('-', " ")));
        assert!(bien_formee(&k.replace('0', "O").replace('1', "l")));
        let faute = format!("{}{}", &k[..17], if &k[17..18] == "Z" { "Y" } else { "Z" });
        assert!(!bien_formee(&format!("{faute}{}", &k[18..])));
        for _ in 0..20 {
            assert!(bien_formee(&generer_cle().unwrap()));
        }
        assert_eq!(normaliser_cle("TCH-ABCD-EFGH-JKMN-U"), None); // U n'existe pas
        assert_eq!(normaliser_cle("abc"), None);
    }

    #[test]
    fn meme_controle_que_le_js() {
        // Valeurs calculées avec src/acces/cles.js (checkChar).
        assert_eq!(caractere_controle("000000000000"), '0');
        assert_eq!(caractere_controle("0123456789AZ"), 'M');
        assert_eq!(caractere_controle("ZZZZZZZZZZZZ"), 'T');
    }

    #[test]
    fn dates() {
        assert_eq!(date_iso(lire_date("2026-12-01").unwrap()), "2026-12-01T00:00:00.000Z");
        assert_eq!(date_iso(lire_date("2026-12-01T10:00:00.000Z").unwrap()), "2026-12-01T10:00:00.000Z");
        assert_eq!(date_iso(lire_date("2026-12-01T10:00:00+01:00").unwrap()), "2026-12-01T09:00:00.000Z");
        assert!(lire_date("2026-12-01T23:59:59").is_some()); // heure locale
        assert!(lire_date("demain").is_none());
    }

    #[test]
    fn dons() {
        assert_eq!(valider_don(&json!({"rank": "testeur", "maxUses": 3})).unwrap(),
            json!({"rank": "testeur", "perms": [], "expiresAt": null, "maxUses": 3}));
        assert_eq!(valider_don(&json!({"perms": ["beta.acces"], "maxUses": null})).unwrap()["maxUses"], 1);
        assert_eq!(valider_don(&json!({"rank": "x", "expiresAt": "bof"})).unwrap_err(), "Date de fin invalide.");
        assert_eq!(valider_don(&json!({"rank": "x", "maxUses": 0})).unwrap_err(), "Utilisations : de 1 à 1000.");
        assert_eq!(valider_don(&json!({"rank": "x", "maxUses": 1001})).unwrap_err(), "Utilisations : de 1 à 1000.");
        assert_eq!(valider_don(&json!({"rank": null, "perms": []})).unwrap_err(), "Une clé doit donner un rang ou au moins une permission.");
        assert_eq!(valider_don(&Value::Null).unwrap_err(), "Une clé doit donner un rang ou au moins une permission.");
    }
}
