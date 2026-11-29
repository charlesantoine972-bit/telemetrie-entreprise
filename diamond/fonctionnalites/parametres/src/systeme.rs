//! Couleur d'accentuation de Windows (`systemAccent()` du contrat), comme
//! `systemPreferences.getAccentColor()` d'Electron : '#RRGGBB' ou rien hors Windows.
//! Lue dans le registre (HKCU\Software\Microsoft\Windows\DWM\AccentColor), jamais par une commande.

/// Le registre range la couleur en 0xAABBGGRR : on la remet en '#RRGGBB'.
pub fn depuis_abgr(v: u32) -> String {
    let (r, g, b) = (v & 0xFF, (v >> 8) & 0xFF, (v >> 16) & 0xFF);
    format!("#{r:02X}{g:02X}{b:02X}")
}

/// Couleur actuelle de Windows, ou `None` (autre système, valeur absente).
pub fn accent() -> Option<String> {
    #[cfg(windows)]
    {
        use winreg::{enums::HKEY_CURRENT_USER, RegKey};
        let cle = RegKey::predef(HKEY_CURRENT_USER).open_subkey("Software\\Microsoft\\Windows\\DWM").ok()?;
        let v: u32 = cle.get_value("AccentColor").ok()?;
        Some(depuis_abgr(v))
    }
    #[cfg(not(windows))]
    {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conversion_abgr() {
        assert_eq!(depuis_abgr(0xFFD77800), "#0078D7");
        assert_eq!(depuis_abgr(0x00112233), "#332211");
    }

    #[test]
    fn hors_windows_rien() {
        if !cfg!(windows) { assert_eq!(accent(), None); }
    }
}
