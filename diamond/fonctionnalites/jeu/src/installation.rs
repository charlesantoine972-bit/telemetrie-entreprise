//! Installer (ou mettre à jour) le plugin de télémétrie dans chaque jeu trouvé (port de `install`).
//! La DLL n'est copiée que si elle est absente ou différente ; copie dans un `.tmp` puis renommage,
//! pour ne jamais laisser une DLL à moitié écrite dans le jeu.
use crate::detection::{trouver_jeux, Jeu};
use crate::outils::{code_erreur, sha256_hex};
use serde_json::{json, Value};
use std::path::Path;

/// Nom de la DLL du plugin, dans `bin\win_x64\plugins`.
pub const DLL_NAME: &str = "telemetrie_entreprise.dll";

fn reponse(jeu: &Jeu, ok: bool, message: String) -> Value {
    let mut v = jeu.json();
    v["status"] = json!(if ok { "ok" } else { "error" });
    v["message"] = json!(message);
    v
}

fn copier(octets: &[u8], cible: &Path) -> std::io::Result<()> {
    if let Some(dossier) = cible.parent() { std::fs::create_dir_all(dossier)?; }
    let mut tmp = cible.as_os_str().to_owned();
    tmp.push(".tmp");
    let r = std::fs::write(&tmp, octets).and_then(|_| std::fs::rename(&tmp, cible));
    if r.is_err() { let _ = std::fs::remove_file(&tmp); }
    r
}

fn installer_un(jeu: &Jeu, octets: &[u8], voulu: &str) -> Value {
    let cible = jeu.bin.join("plugins").join(DLL_NAME);
    let actuelle = std::fs::read(&cible).ok().map(|o| sha256_hex(&o));
    if actuelle.as_deref() == Some(voulu) {
        return reponse(jeu, true, "Plugin installé et à jour".into());
    }
    let existait = cible.exists();
    match copier(octets, &cible) {
        Ok(()) => reponse(jeu, true, (if existait { "Plugin mis à jour" } else { "Plugin installé" }).into()),
        Err(e) => {
            let code = code_erreur(&e);
            let bloque = code == "EBUSY" || (code == "EPERM" && cible.exists());
            reponse(jeu, false, if bloque { "Le jeu est ouvert : ferme-le pour mettre à jour le plugin.".into() }
                else { format!("Impossible d'écrire dans le dossier du jeu ({code}).") })
        }
    }
}

/// Installe la DLL `dll` dans ces jeux : liste `[{id, name, dir, bin, status, message}]`.
pub fn installer_dans(jeux: &[Jeu], dll: &Path) -> Value {
    let octets = std::fs::read(dll).ok();
    let voulu = octets.as_deref().map(sha256_hex);
    Value::Array(jeux.iter().map(|jeu| match (&octets, &voulu) {
        (Some(o), Some(v)) => installer_un(jeu, o, v),
        // Corrigé : sans DLL fournie, la version classique pouvait répondre « à jour ».
        _ => reponse(jeu, false, "Le plugin fourni avec l'appli est introuvable : réinstalle l'appli.".into()),
    }).collect())
}

/// `installPlugin()` : trouve les jeux (Steam + `custom_paths`) et installe la DLL.
/// Liste vide hors Windows, comme la version classique.
pub fn installer(dll: &Path, custom_paths: &[String]) -> Value {
    if !cfg!(windows) { return json!([]); }
    installer_dans(&trouver_jeux(custom_paths), dll)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detection::essai::{dossier, faux_jeu};
    use crate::detection::trouver_jeux_dans;

    #[test]
    fn copie_si_absente_ou_differente_jamais_si_identique() {
        let d = dossier("installation");
        let dll = d.join("plugin.dll");
        std::fs::write(&dll, b"version 1").unwrap();
        let bin = faux_jeu(&d.join("ETS2"), "eurotrucks2.exe");
        let jeux = trouver_jeux_dans(&[], &[d.join("ETS2").to_string_lossy().into_owned()]);
        let cible = bin.join("plugins").join(DLL_NAME);

        let r = installer_dans(&jeux, &dll);
        assert_eq!(r[0]["status"], "ok");
        assert_eq!(r[0]["message"], "Plugin installé");
        assert_eq!(r[0]["id"], "ets2");
        assert_eq!(std::fs::read(&cible).unwrap(), b"version 1");
        assert!(!bin.join("plugins").join(format!("{DLL_NAME}.tmp")).exists(), "pas de .tmp laissé");

        // DLL identique : pas recopiée (date de modification inchangée)
        let date = std::fs::metadata(&cible).unwrap().modified().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        assert_eq!(installer_dans(&jeux, &dll)[0]["message"], "Plugin installé et à jour");
        assert_eq!(std::fs::metadata(&cible).unwrap().modified().unwrap(), date);

        std::fs::write(&dll, b"version 2").unwrap();
        assert_eq!(installer_dans(&jeux, &dll)[0]["message"], "Plugin mis à jour");
        assert_eq!(std::fs::read(&cible).unwrap(), b"version 2");
    }

    #[test]
    fn erreurs_par_jeu() {
        let d = dossier("installation-erreurs");
        let bin = faux_jeu(&d.join("ATS"), "amtrucks.exe");
        let jeux = trouver_jeux_dans(&[], &[d.join("ATS").to_string_lossy().into_owned()]);
        let r = installer_dans(&jeux, &d.join("absente.dll"));
        assert_eq!(r[0]["status"], "error");
        assert!(!bin.join("plugins").exists(), "rien n'est créé sans DLL");
        // « plugins » est un fichier : impossible d'y écrire
        std::fs::write(bin.join("plugins"), "").unwrap();
        std::fs::write(d.join("plugin.dll"), b"x").unwrap();
        let r = installer_dans(&jeux, &d.join("plugin.dll"));
        assert_eq!(r[0]["status"], "error");
        assert!(r[0]["message"].as_str().unwrap().starts_with("Impossible d'écrire dans le dossier du jeu ("));
        assert_eq!(r[0]["name"], "American Truck Simulator");
    }

    #[cfg(not(windows))]
    #[test]
    fn rien_hors_windows() {
        assert_eq!(installer(Path::new("plugin.dll"), &[]), json!([]));
    }
}
