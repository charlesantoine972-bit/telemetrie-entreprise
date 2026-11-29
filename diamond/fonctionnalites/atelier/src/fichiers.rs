//! Outils de fichiers : copie de dossier, écriture atomique (.tmp puis renommage, défaut G12), dates.
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// Date de modification en millisecondes (0 si inconnue).
pub fn modifie_ms(p: &Path) -> i64 {
    fs::metadata(p).and_then(|m| m.modified()).ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as i64)
}


/// Sous-dossiers d'un dossier (vide si absent).
pub fn sous_dossiers(dossier: &Path) -> Vec<String> {
    let Ok(lecture) = fs::read_dir(dossier) else { return vec![] };
    lecture.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).map(|e| e.file_name().to_string_lossy().into_owned()).collect()
}

/// Fichier temporaire voisin (même dossier, donc même disque : le renommage est atomique).
fn voisin(cible: &Path, suffixe: &str) -> PathBuf {
    let mut n = cible.file_name().map(|n| n.to_os_string()).unwrap_or_default();
    n.push(format!(".{suffixe}-{}", std::process::id()));
    cible.with_file_name(n)
}

/// Écrit tout le contenu dans un .tmp, le force sur le disque, puis remplace la cible d'un coup.
pub fn ecrire_atomique(cible: &Path, contenu: &[u8]) -> io::Result<()> {
    let tmp = voisin(cible, "tmp");
    let res = (|| {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(contenu)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp, cible)
    })();
    if res.is_err() { let _ = fs::remove_file(&tmp); }
    res
}

/// Copie un fichier de façon atomique (la cible n'est jamais à moitié écrite).
pub fn copier_fichier_atomique(source: &Path, cible: &Path) -> io::Result<()> {
    let tmp = voisin(cible, "tmp");
    let res = fs::copy(source, &tmp)
        // Sous Windows, forcer l'écriture sur le disque demande un accès en écriture (FlushFileBuffers).
        .and_then(|_| fs::OpenOptions::new().write(true).open(&tmp)?.sync_all()).and_then(|_| fs::rename(&tmp, cible));
    if res.is_err() { let _ = fs::remove_file(&tmp); }
    res
}

/// Copie récursive d'un dossier dans `cible` (créé si besoin). Les liens symboliques sont ignorés :
/// rien n'est jamais lu en dehors du dossier copié.
pub fn copier_dossier(source: &Path, cible: &Path) -> io::Result<()> {
    fs::create_dir_all(cible)?;
    for e in fs::read_dir(source)? {
        let e = e?;
        let t = e.file_type()?;
        let dest = cible.join(e.file_name());
        if t.is_dir() { copier_dossier(&e.path(), &dest)?; } else if t.is_file() { fs::copy(e.path(), &dest)?; }
    }
    Ok(())
}

/// Copie un dossier vers un dossier voisin temporaire, puis le met à la place de `cible`
/// (l'ancien contenu n'est effacé qu'une fois la nouvelle copie complète en place).
pub fn remplacer_dossier(source: &Path, cible: &Path, retirer: &[&str]) -> io::Result<()> {
    let neuf = voisin(cible, "tch-neuf");
    let ancien = voisin(cible, "tch-ancien");
    let _ = fs::remove_dir_all(&neuf);
    let _ = fs::remove_dir_all(&ancien);
    if let Err(e) = copier_dossier(source, &neuf) { let _ = fs::remove_dir_all(&neuf); return Err(e); }
    for f in retirer { let _ = fs::remove_file(neuf.join(f)); }
    let avait = cible.exists();
    if avait {
        if let Err(e) = fs::rename(cible, &ancien) { let _ = fs::remove_dir_all(&neuf); return Err(e); }
    }
    if let Err(e) = fs::rename(&neuf, cible) {
        if avait { let _ = fs::rename(&ancien, cible); }
        let _ = fs::remove_dir_all(&neuf);
        return Err(e);
    }
    if avait { let _ = fs::remove_dir_all(&ancien); }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ecriture_atomique_et_copie() {
        let d = crate::essais::dossier("fichiers");
        let f = d.join("config.cfg");
        ecrire_atomique(&f, b"un").unwrap();
        ecrire_atomique(&f, b"deux").unwrap();
        assert_eq!(fs::read(&f).unwrap(), b"deux");
        assert_eq!(fs::read_dir(&d).unwrap().count(), 1, "aucun .tmp ne doit rester");
        fs::create_dir_all(d.join("a/b")).unwrap();
        fs::write(d.join("a/b/x.txt"), "x").unwrap();
        copier_dossier(&d.join("a"), &d.join("c")).unwrap();
        assert_eq!(fs::read_to_string(d.join("c/b/x.txt")).unwrap(), "x");
        assert!(modifie_ms(&d.join("c/b/x.txt")) > 0);
        assert_eq!(modifie_ms(&d.join("absent")), 0);
    }

    #[test]
    fn remplacement_de_dossier() {
        let d = crate::essais::dossier("remplacer");
        fs::create_dir_all(d.join("src")).unwrap();
        fs::write(d.join("src/n.txt"), "neuf").unwrap();
        fs::write(d.join("src/.etiquette"), "x").unwrap();
        fs::create_dir_all(d.join("cible")).unwrap();
        fs::write(d.join("cible/vieux.txt"), "vieux").unwrap();
        remplacer_dossier(&d.join("src"), &d.join("cible"), &[".etiquette"]).unwrap();
        assert!(d.join("cible/n.txt").exists());
        assert!(!d.join("cible/vieux.txt").exists());
        assert!(!d.join("cible/.etiquette").exists());
        let mut restes = sous_dossiers(&d);
        restes.sort();
        assert_eq!(restes, vec!["cible", "src"]);
    }
}
