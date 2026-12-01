//! Rapport de diagnostic (fichier texte, à joindre à un message au support) : versions, système, état
//! du plugin et du jeu, derniers journaux et, si le joueur le veut, ses réglages. Les clés, identifiants
//! (SteamID, ID Discord) et le pseudo sont TOUJOURS masqués, même dans les journaux.
use serde_json::{Map, Value};

const MASQUE: &str = "(masqué)";

/// Clé dont la valeur ne doit jamais sortir du PC.
pub fn cle_secrete(k: &str) -> bool {
    let k = k.to_lowercase();
    let k = k.rsplit('.').next().unwrap_or(&k);   // « tch.cle » → « cle »
    ["token", "secret", "password", "motdepasse"].iter().any(|m| k.contains(m))
        || k.ends_with("key") || k.ends_with("clientid") || k.starts_with("cle") || k.starts_with("clé")
        || ["pseudo", "steamid", "steamids"].contains(&k)
}

/// Copie d'une valeur JSON avec les valeurs secrètes masquées (à toute profondeur).
pub fn masquer(v: &Value) -> Value {
    match v {
        Value::Object(o) => Value::Object(o.iter().map(|(k, x)| {
            (k.clone(), if cle_secrete(k) && !x.is_null() && x != "" { Value::String(MASQUE.into()) } else { masquer(x) })
        }).collect::<Map<String, Value>>()),
        Value::Array(a) => Value::Array(a.iter().map(masquer).collect()),
        Value::String(s) => Value::String(masquer_texte(s)),
        x => x.clone(),
    }
}

/// Masque dans un texte ce qui ressemble à un SteamID64 (17 chiffres), un ID Discord (17–20 chiffres)
/// ou une clé (32 caractères hexadécimaux ou plus).
pub fn masquer_texte(t: &str) -> String {
    let mut sortie = String::with_capacity(t.len());
    let mut mot = String::new();
    let vider = |mot: &mut String, sortie: &mut String| {
        let chiffres = mot.len() >= 17 && mot.bytes().all(|b| b.is_ascii_digit());
        let hexa = mot.len() >= 32 && mot.bytes().all(|b| b.is_ascii_hexdigit());
        sortie.push_str(if chiffres || hexa { MASQUE } else { mot });
        mot.clear();
    };
    for c in t.chars() {
        if c.is_ascii_alphanumeric() { mot.push(c); } else { vider(&mut mot, &mut sortie); sortie.push(c); }
    }
    vider(&mut mot, &mut sortie);
    sortie
}

/// Le rapport complet. `infos` : `{ cle: valeur }` déjà préparées par la coquille (versions, système, plugin…).
pub fn rapport(infos: &[(&str, String)], reglages: Option<&Value>, interface: Option<&Value>, journal: &[String]) -> String {
    let mut t = String::from("Truck & Coach Hub — rapport de diagnostic\n");
    t.push_str("Les clés, les identifiants (SteamID, ID Discord) et le pseudo sont masqués.\n\n== Appli et système ==\n");
    for (k, v) in infos { t.push_str(&format!("{k} : {}\n", masquer_texte(v))); }
    if let Some(r) = reglages {
        t.push_str("\n== Réglages ==\n");
        t.push_str(&serde_json::to_string_pretty(&masquer(r)).unwrap_or_default());
        t.push('\n');
    }
    if let Some(i) = interface {
        t.push_str("\n== Préférences de l’interface ==\n");
        t.push_str(&serde_json::to_string_pretty(&masquer(i)).unwrap_or_default());
        t.push('\n');
    }
    t.push_str("\n== Derniers journaux ==\n");
    if journal.is_empty() { t.push_str("(aucun journal enregistré)\n"); }
    for l in journal { t.push_str(&masquer_texte(l)); t.push('\n'); }
    t
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn rien_de_secret_ne_sort() {
        let r = json!({ "pseudo": "James", "steamId": "76561198000000000", "discordClientId": "123456789012345678",
            "steamApiKey": "0123456789abcdef0123456789abcdef", "units": "metric", "vehicleType": "camion", "look": { "theme": "sombre" },
            "games": { "ets2": { "limitTruck": 90 } }, "texte": "id 76561198000000001 fin" });
        let i = json!({ "tch.notifs": "{\"actif\":true}", "tch.cle": "x" });
        let t = rapport(&[("Version", "Diamond 0.6".into()), ("Clé", "0123456789ABCDEF0123456789ABCDEF".into())],
            Some(&r), Some(&i), &["10:00:00 [info] SteamID 76561198000000002".into()]);
        for secret in ["James", "76561198000000000", "123456789012345678", "0123456789abcdef", "0123456789ABCDEF", "76561198000000001", "76561198000000002"] {
            assert!(!t.contains(secret), "{secret} visible dans le rapport");
        }
        assert!(t.contains("Diamond 0.6") && t.contains("\"units\": \"metric\"") && t.contains("limitTruck"));
        assert!(t.contains("\"tch.cle\": \"(masqué)\""));
        assert!(t.contains("\"vehicleType\": \"camion\""), "un réglage ordinaire n'est pas masqué");
    }

    #[test]
    fn nombres_courts_gardes() {
        assert_eq!(masquer_texte("90 km/h, version 0.6.0"), "90 km/h, version 0.6.0");
        assert_eq!(masquer_texte("a 12345678901234567 b"), "a (masqué) b");
    }
}
