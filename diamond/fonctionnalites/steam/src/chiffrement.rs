//! Chiffrement de la clé Steam par le système.
//! Windows : DPAPI (`CryptProtectData` / `CryptUnprotectData`), portée « utilisateur Windows actuel » ;
//! c'est la même protection que celle sur laquelle repose `safeStorage` d'Electron sous Windows.
//! Ailleurs : indisponible. On ne garde JAMAIS la clé en clair.
pub const INDISPONIBLE: &str = "Le stockage chiffré du système est indisponible.";

/// Chiffre et déchiffre de petits secrets. Le vrai est [`Systeme`] ; les tests utilisent un faux.
pub trait Chiffreur {
    fn chiffrer(&self, clair: &[u8]) -> Result<Vec<u8>, String>;
    fn dechiffrer(&self, chiffre: &[u8]) -> Result<Vec<u8>, String>;
}

/// Chiffrement du système d'exploitation (DPAPI sous Windows).
pub struct Systeme;

/// Sel supplémentaire passé à DPAPI : un autre programme de la session ne peut pas déchiffrer
/// la clé « par hasard » sans le connaître (ce n'est pas un secret, juste une séparation).
#[cfg(windows)]
const ENTROPIE: &[u8] = b"Truck & Coach Hub Diamond : cle Steam Web API";

#[cfg(windows)]
mod dpapi {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    fn bloc(donnees: &[u8]) -> CRYPT_INTEGER_BLOB {
        CRYPT_INTEGER_BLOB { cbData: donnees.len() as u32, pbData: donnees.as_ptr() as *mut u8 }
    }

    /// Appelle DPAPI dans un sens ou dans l'autre et recopie le résultat (libéré avec LocalFree).
    pub fn appeler(entree: &[u8], entropie: &[u8], chiffrer: bool) -> Result<Vec<u8>, ()> {
        let ent = bloc(entree);
        let sel = bloc(entropie);
        let mut sortie = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
        // SÛRETÉ : les blocs pointent sur des tranches vivantes pendant l'appel ; DPAPI ne les modifie pas ;
        // `sortie` est allouée par DPAPI et libérée ci-dessous avec LocalFree, après copie.
        let ok = unsafe {
            if chiffrer {
                CryptProtectData(&ent, std::ptr::null(), &sel, std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut sortie)
            } else {
                CryptUnprotectData(&ent, std::ptr::null_mut(), &sel, std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut sortie)
            }
        };
        if ok == 0 || sortie.pbData.is_null() {
            return Err(());
        }
        let copie = unsafe { std::slice::from_raw_parts(sortie.pbData, sortie.cbData as usize).to_vec() };
        unsafe { LocalFree(sortie.pbData as _) };
        Ok(copie)
    }
}

impl Chiffreur for Systeme {
    #[cfg(windows)]
    fn chiffrer(&self, clair: &[u8]) -> Result<Vec<u8>, String> {
        dpapi::appeler(clair, ENTROPIE, true).map_err(|_| INDISPONIBLE.to_string())
    }
    #[cfg(windows)]
    fn dechiffrer(&self, chiffre: &[u8]) -> Result<Vec<u8>, String> {
        dpapi::appeler(chiffre, ENTROPIE, false).map_err(|_| {
            "La clé Steam enregistrée ne peut pas être relue (autre compte Windows ?). Enregistre-la de nouveau.".to_string()
        })
    }
    #[cfg(not(windows))]
    fn chiffrer(&self, _clair: &[u8]) -> Result<Vec<u8>, String> {
        Err(INDISPONIBLE.to_string())
    }
    #[cfg(not(windows))]
    fn dechiffrer(&self, _chiffre: &[u8]) -> Result<Vec<u8>, String> {
        Err(INDISPONIBLE.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(not(windows))]
    #[test]
    fn hors_windows_indisponible() {
        assert_eq!(Systeme.chiffrer(b"x"), Err(INDISPONIBLE.to_string()));
        assert_eq!(Systeme.dechiffrer(b"x"), Err(INDISPONIBLE.to_string()));
    }

    #[cfg(windows)]
    #[test]
    fn aller_retour_dpapi() {
        let c = Systeme.chiffrer(b"0123456789abcdef0123456789abcdef").unwrap();
        assert_ne!(&c[..], b"0123456789abcdef0123456789abcdef");
        assert_eq!(Systeme.dechiffrer(&c).unwrap(), b"0123456789abcdef0123456789abcdef");
    }
}
