//! Trouver ETS2 et ATS : bibliothèques Steam + dossiers choisis à la main (port de `findGames`).
use crate::outils::normaliser;
use crate::{steam, JEUX};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

const EXE_ETS2: &str = "eurotrucks2.exe";
const EXE_ATS: &str = "amtrucks.exe";

/// Un jeu installé.
#[derive(Debug, Clone, PartialEq)]
pub struct Jeu {
    /// `ets2` ou `ats`.
    pub id: &'static str,
    /// Nom complet du jeu.
    pub name: &'static str,
    /// Dossier donné (bibliothèque Steam ou choisi à la main).
    pub dir: PathBuf,
    /// Dossier qui contient l'exécutable (`bin\win_x64`) ; le plugin va dans `bin\win_x64\plugins`.
    pub bin: PathBuf,
}

impl Jeu {
    /// Forme du contrat : `{id, name, dir, bin}`.
    pub fn json(&self) -> Value {
        json!({ "id": self.id, "name": self.name, "dir": self.dir.to_string_lossy(), "bin": self.bin.to_string_lossy() })
    }
}

/// `gameBinDir(dir)` : accepte le dossier du jeu, ou directement `bin\win_x64`.
pub fn dossier_bin(dir: &Path) -> Option<PathBuf> {
    [dir.join("bin").join("win_x64"), dir.to_path_buf()].into_iter()
        .find(|c| c.join(EXE_ETS2).exists() || c.join(EXE_ATS).exists())
}

/// Vrai si ce dossier contient ETS2 ou ATS (vérification de `plugin:choose`).
pub fn dossier_de_jeu_valide(dir: &Path) -> bool {
    dossier_bin(dir).is_some()
}

/// Jeux trouvés dans ces bibliothèques Steam et ces dossiers ajoutés à la main, sans doublon.
pub fn trouver_jeux_dans(bibliotheques: &[PathBuf], dossiers: &[String]) -> Vec<Jeu> {
    let mut trouves = Vec::new();
    let mut vus = HashSet::new();
    let mut ajouter = |dir: PathBuf, connu: Option<usize>| {
        let Some(bin) = dossier_bin(&dir) else { return };
        if !vus.insert(bin.to_string_lossy().to_lowercase()) { return; }
        let i = connu.unwrap_or(if bin.join(EXE_ATS).exists() { 1 } else { 0 });
        let (id, name, _) = JEUX[i];
        trouves.push(Jeu { id, name, dir, bin });
    };
    for lib in bibliotheques {
        for (i, (_, _, dossier)) in JEUX.iter().enumerate() {
            ajouter(lib.join("steamapps").join("common").join(dossier), Some(i));
        }
    }
    for d in dossiers { ajouter(normaliser(d), None); }
    trouves
}

/// `findGames(customPaths)` : Steam (registre, `libraryfolders.vdf`) puis dossiers ajoutés à la main.
pub fn trouver_jeux(dossiers: &[String]) -> Vec<Jeu> {
    trouver_jeux_dans(&steam::bibliotheques(steam::racine_steam().as_deref()), dossiers)
}

/// Faux dossiers de jeu pour les tests (aussi utilisés par les autres modules).
#[cfg(test)]
pub mod essai {
    use std::path::{Path, PathBuf};

    pub fn dossier(nom: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("tch-jeu-{nom}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// Crée `<dir>/bin/win_x64/<exe>` et renvoie le dossier bin.
    pub fn faux_jeu(dir: &Path, exe: &str) -> PathBuf {
        let bin = dir.join("bin").join("win_x64");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(bin.join(exe), "").unwrap();
        bin
    }
}

#[cfg(test)]
mod tests {
    use super::essai::*;
    use super::*;

    #[test]
    fn dossier_du_jeu_ou_bin_accepte() {
        let d = dossier("bin");
        assert!(!dossier_de_jeu_valide(&d));
        let bin = faux_jeu(&d, EXE_ETS2);
        assert_eq!(dossier_bin(&d), Some(bin.clone()));
        assert_eq!(dossier_bin(&bin), Some(bin), "directement bin\\win_x64");
        assert!(dossier_de_jeu_valide(&d));
    }

    #[test]
    fn jeux_trouves_dans_steam_et_a_la_main() {
        let racine = dossier("detection");
        let lib = racine.join("SteamLibrary");
        let ets2 = lib.join("steamapps/common/Euro Truck Simulator 2");
        let bin_ets2 = faux_jeu(&ets2, EXE_ETS2);
        let ats = racine.join("Jeux/ATS");
        let bin_ats = faux_jeu(&ats, EXE_ATS);
        let dossiers = vec![ats.to_string_lossy().into_owned(), ets2.to_string_lossy().into_owned(), "/pas/de/jeu".into()];
        let jeux = trouver_jeux_dans(&[lib.clone(), racine.join("vide")], &dossiers);
        assert_eq!(jeux.len(), 2, "ETS2 déjà trouvé par Steam n'est pas compté deux fois");
        assert_eq!((jeux[0].id, jeux[0].name, &jeux[0].bin), ("ets2", "Euro Truck Simulator 2", &bin_ets2));
        assert_eq!((jeux[1].id, &jeux[1].dir, &jeux[1].bin), ("ats", &ats, &bin_ats), "ATS reconnu à son exécutable");
        assert_eq!(jeux[1].json()["name"], "American Truck Simulator");
    }
}
