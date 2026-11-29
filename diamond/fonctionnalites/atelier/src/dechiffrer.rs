//! Lecture d'un fichier .sii en texte clair, quel que soit son format (texte, chiffré ScsC, binaire BSII).
//! Déchiffrement : bibliothèque DecryptTruck (licence MIT, © 2024 Fernando Garrido,
//! https://github.com/CoffeSiberian/DecryptTruck), appelée directement : plus de programme externe
//! ni de fichier temporaire comme dans la version classique.
use std::path::Path;

pub const ENTETE: &[u8] = b"SiiNunit";

/// Format d'après les premiers octets : « texte », « chiffré », « binaire », ou inconnu.
pub fn format(tete: &[u8]) -> Option<&'static str> {
    if tete.starts_with(ENTETE) { Some("texte") }
    else if tete.starts_with(b"ScsC") { Some("chiffré") }
    else if tete.starts_with(b"BSII") { Some("binaire") }
    else { None }
}

/// Octets d'un .sii → texte clair. Erreur en français si le contenu n'est pas lisible.
pub fn dechiffrer(octets: &[u8]) -> Result<String, String> {
    if octets.starts_with(ENTETE) {
        return Ok(String::from_utf8_lossy(octets).into_owned());
    }
    // DecryptTruck peut paniquer sur un fichier binaire tronqué : on l'arrête ici (voir LISEZ-MOI,
    // « panic = abort » de l'espace de travail).
    let v = octets.to_vec();
    let res = std::panic::catch_unwind(move || decrypt_truck::decrypt_bin_file(&v));
    match res {
        Ok(Ok(clair)) if clair.starts_with(ENTETE) => Ok(String::from_utf8_lossy(&clair).into_owned()),
        _ => Err("Déchiffrement impossible.".into()),
    }
}

/// Lit et déchiffre un fichier .sii.
pub fn lire_sii(fichier: &Path) -> Result<String, String> {
    let octets = std::fs::read(fichier).map_err(|_| "Fichier introuvable ou illisible.".to_string())?;
    dechiffrer(&octets)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texte_clair_rendu_tel_quel() {
        assert_eq!(dechiffrer(b"SiiNunit\n{\n}\n").unwrap(), "SiiNunit\n{\n}\n");
        assert_eq!(format(b"ScsC...."), Some("chiffré"));
        assert_eq!(format(b"BSII"), Some("binaire"));
        assert_eq!(format(b"abcd"), None);
    }

    #[test]
    fn contenu_abime_refuse_sans_planter() {
        assert_eq!(dechiffrer(b"ScsC").unwrap_err(), "Déchiffrement impossible.");
        assert_eq!(dechiffrer(b"ScsC0123456789abcdef0123456789abcdef0123456789abcdef0123456789").unwrap_err(), "Déchiffrement impossible.");
        // binaire BSII tronqué : DecryptTruck panique, on renvoie une erreur
        assert!(dechiffrer(b"BSII\x02\x00\x00\x00\x01").is_err());
        assert!(dechiffrer(b"xx").is_err());
    }

    /// Fichier chiffré réel des tests de DecryptTruck (MIT), s'il est présent sur la machine :
    /// variable TCH_DECRYPT_TEST_DATA = dossier `tests/test_data` du dépôt DecryptTruck.
    #[test]
    fn vraie_sauvegarde_chiffree() {
        let dossier = std::env::var("TCH_DECRYPT_TEST_DATA").unwrap_or_else(|_| "/tmp/claude-0/ext/DecryptTruck/tests/test_data".into());
        let chiffre = Path::new(&dossier).join("encrypted_sig/game.sii");
        let clair = Path::new(&dossier).join("plain_text_sig/game.sii");
        if !chiffre.exists() || !clair.exists() { eprintln!("données de test DecryptTruck absentes : test sauté"); return; }
        let texte = lire_sii(&chiffre).unwrap();
        assert_eq!(texte.as_bytes(), std::fs::read(&clair).unwrap().as_slice());
    }
}
