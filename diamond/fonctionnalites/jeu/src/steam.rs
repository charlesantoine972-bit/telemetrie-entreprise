//! Où est Steam, et quelles sont ses bibliothèques de jeux (port de `steamRoot` / `steamLibraries`).
use crate::outils::normaliser;
use regex::Regex;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Dossiers de secours si le registre ne donne rien (comme la version classique).
const DOSSIERS_HABITUELS: [&str; 2] = ["C:\\Program Files (x86)\\Steam", "C:\\Program Files\\Steam"];

/// Chemin de Steam lu dans le registre : `HKCU\Software\Valve\Steam`, valeur `SteamPath`.
#[cfg(windows)]
fn depuis_registre() -> Option<PathBuf> {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    let cle = RegKey::predef(HKEY_CURRENT_USER).open_subkey("Software\\Valve\\Steam").ok()?;
    let valeur: String = cle.get_value("SteamPath").ok()?;
    let valeur = valeur.trim();
    (!valeur.is_empty()).then(|| normaliser(valeur))
}

#[cfg(not(windows))]
fn depuis_registre() -> Option<PathBuf> { None }

/// Dossier d'installation de Steam, ou `None` s'il n'est pas trouvé.
pub fn racine_steam() -> Option<PathBuf> {
    depuis_registre().or_else(|| DOSSIERS_HABITUELS.iter().map(PathBuf::from).find(|p| p.exists()))
}

/// Chemins des bibliothèques listées dans `libraryfolders.vdf` (`"path"  "D:\\SteamLibrary"`).
pub fn analyser_vdf(texte: &str) -> Vec<PathBuf> {
    static MOTIF: OnceLock<Regex> = OnceLock::new();
    let motif = MOTIF.get_or_init(|| Regex::new(r#""path"\s+"([^"]+)""#).expect("motif valide"));
    motif.captures_iter(texte).map(|c| normaliser(&c[1].replace("\\\\", "\\"))).collect()
}

/// Toutes les bibliothèques Steam : la racine d'abord, puis celles du fichier, sans doublon.
pub fn bibliotheques(racine: Option<&Path>) -> Vec<PathBuf> {
    let Some(racine) = racine else { return Vec::new() };
    let mut libs = vec![racine.to_path_buf()];
    let vdf = racine.join("steamapps").join("libraryfolders.vdf");
    if let Ok(texte) = std::fs::read_to_string(vdf) {
        for p in analyser_vdf(&texte) {
            if !libs.contains(&p) { libs.push(p); }
        }
    }
    libs
}

#[cfg(test)]
mod tests {
    use super::*;

    const VDF: &str = r#""libraryfolders"
{
	"0"
	{
		"path"		"C:\\Program Files (x86)\\Steam"
		"label"		""
		"apps" { "227300"		"1234" }
	}
	"1"
	{
		"path"		"D:\\SteamLibrary"
	}
}"#;

    #[test]
    fn libraryfolders_vdf_analyse() {
        let libs = analyser_vdf(VDF);
        assert_eq!(libs.len(), 2);
        assert_eq!(libs[1], normaliser("D:\\SteamLibrary"));
        assert_eq!(libs[0], normaliser("C:\\Program Files (x86)\\Steam"));
        assert!(analyser_vdf("rien").is_empty());
    }

    #[test]
    fn bibliotheques_sans_doublon() {
        let racine = std::env::temp_dir().join(format!("tch-jeu-steam-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&racine);
        std::fs::create_dir_all(racine.join("steamapps")).unwrap();
        let echappe = racine.to_string_lossy().replace('\\', "\\\\");
        std::fs::write(racine.join("steamapps/libraryfolders.vdf"),
            format!("\"path\" \"{echappe}\"\n\"path\" \"/autre/biblio\"\n\"path\" \"/autre/biblio\"")).unwrap();
        let libs = bibliotheques(Some(&racine));
        assert_eq!(libs, vec![racine.clone(), normaliser("/autre/biblio")]);
        assert!(bibliotheques(None).is_empty());
        assert_eq!(bibliotheques(Some(Path::new("/pas/de/steam"))).len(), 1, "fichier absent : la racine seule");
    }
}
