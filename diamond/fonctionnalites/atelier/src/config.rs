//! Réglages du jeu : console de développement et convoi (`config.cfg`), positions de caméra (`cams.txt`),
//! copie des fichiers de réglages d'un profil vers un autre.
//! `config.cfg` est lu et réécrit en octets (un caractère non UTF-8 n'est jamais abîmé) et de façon atomique (G12).
use crate::fichiers::{copier_fichier_atomique, ecrire_atomique, modifie_ms};
use crate::nombres::{nombre, number};
use crate::{Atelier, Resultat};
use regex::bytes::Regex;
use serde_json::{json, Value};
use std::path::PathBuf;

const SUFFIXE_AVANT: &str = ".avant-truck-coach-hub";

/// Motif `^\s*uset\s+<cle>\s+"?(<valeur>)"?` ; le groupe 1 est le début de la ligne jusqu'à la valeur.
fn motif(cle: &str, valeur: &str) -> Regex {
    Regex::new(&format!(r#"(?m)^(\s*uset\s+{}\s+)"?({valeur})"?"#, regex::escape(cle))).unwrap()
}

fn valeur(txt: &[u8], cle: &str, chiffres: &str) -> Option<String> {
    motif(cle, chiffres).captures(txt).map(|c| String::from_utf8_lossy(&c[2]).into_owned())
}

/// Remplace la première valeur de `cle` (ou ajoute la ligne à la fin). Remplacement littéral.
fn changer(txt: &[u8], cle: &str, chiffres: &str, v: &str) -> Vec<u8> {
    match motif(cle, chiffres).captures(txt) {
        Some(c) => {
            let (debut, fin) = (c.get(1).unwrap().end(), c.get(0).unwrap().end());
            [&txt[..debut], format!("\"{v}\"").as_bytes(), &txt[fin..]].concat()
        }
        None => [txt, format!("\nuset {cle} \"{v}\"").as_bytes()].concat(),
    }
}

impl Atelier {
    fn config(&self, game: &str) -> Result<PathBuf, String> {
        Ok(self.dossier_jeu(Self::jeu(game)?).join("config.cfg"))
    }

    /// Lit config.cfg, garde une copie `config.cfg.avant-truck-coach-hub`, applique `f` et réécrit.
    fn modifier_config(&self, game: &str, f: impl Fn(Vec<u8>) -> Vec<u8>) -> Result<(), String> {
        let j = Self::jeu(game)?;
        self.exiger_ferme(j, "d'abord : le jeu réécrit ce réglage en quittant.")?;
        let fichier = self.config(game)?;
        let txt = std::fs::read(&fichier).map_err(|_| "Fichier config.cfg introuvable : lance le jeu une fois.".to_string())?;
        let mut avant = fichier.clone().into_os_string();
        avant.push(SUFFIXE_AVANT);
        ecrire_atomique(&PathBuf::from(avant), &txt).map_err(|_| "Impossible de garder une copie de config.cfg.".to_string())?;
        ecrire_atomique(&fichier, &f(txt)).map_err(|_| "Impossible d'écrire config.cfg.".to_string())
    }

    /// `atelier.consoleState(game)` : `{found, enabled}`.
    pub fn console_state(&self, game: &str) -> Resultat {
        let Ok(txt) = std::fs::read(self.config(game)?) else { return Ok(json!({ "found": false, "enabled": false })) };
        let actif = |k| valeur(&txt, k, "[0-9]").as_deref() == Some("1");
        Ok(json!({ "found": true, "enabled": actif("g_developer") && actif("g_console") }))
    }

    /// `atelier.setConsole(game, on)`.
    pub fn set_console(&self, game: &str, on: bool) -> Resultat {
        let v = if on { "1" } else { "0" };
        self.modifier_config(game, |t| changer(&changer(&t, "g_developer", "[0-9]", v), "g_console", "[0-9]", v))?;
        self.console_state(game)
    }

    /// `atelier.convoy(game)` : `{found, size}` (places en convoi, `g_max_convoy_size`).
    pub fn convoy(&self, game: &str) -> Resultat {
        let Ok(txt) = std::fs::read(self.config(game)?) else { return Ok(json!({ "found": false, "size": null })) };
        let taille = valeur(&txt, "g_max_convoy_size", "[0-9]+").map_or(Value::Null, |v| nombre(number(&v)));
        Ok(json!({ "found": true, "size": taille }))
    }

    /// `atelier.setConvoy(game, big)` : 128 places si `big`, sinon 8.
    pub fn set_convoy(&self, game: &str, big: bool) -> Resultat {
        let v = if big { "128" } else { "8" };
        self.modifier_config(game, |t| changer(&t, "g_max_convoy_size", "[0-9]+", v))?;
        self.convoy(game)
    }

    /// `atelier.cams(game)` : positions enregistrées en jeu avec Alt+F12 (`cams.txt`).
    pub fn cams(&self, game: &str) -> Resultat {
        let fichier = self.dossier_jeu(Self::jeu(game)?).join("cams.txt");
        let Ok(o) = std::fs::read(&fichier) else { return Ok(json!({ "found": false, "positions": [], "modified": 0 })) };
        Ok(json!({ "found": true, "positions": lire_cams(&String::from_utf8_lossy(&o)), "modified": modifie_ms(&fichier) }))
    }

    /// `atelier.copyConfig(from, to, files)` : `files` ⊂ `controls`, `config`, `local` (vide = tous).
    pub fn copy_config(&self, de: &str, vers: &str, files: &[String]) -> Resultat {
        let (a, b) = (self.resoudre(de)?, self.resoudre(vers)?);
        if a.id() == b.id() { return Err("Choisis deux profils différents.".into()); }
        for j in [a.jeu, b.jeu] { self.exiger_ferme(j, "avant de copier des réglages.")?; }
        const PERMIS: [(&str, &str); 3] = [("controls", "controls.sii"), ("config", "config.cfg"), ("local", "config_local.cfg")];
        let mut liste: Vec<&str> = PERMIS.iter().filter(|(k, _)| files.is_empty() || files.iter().any(|f| f == k)).map(|(_, f)| *f).collect();
        liste.dedup();
        if liste.is_empty() { return Err("Aucun fichier choisi.".into()); }
        let presents: Vec<&str> = liste.into_iter().filter(|f| a.dir.join(f).is_file()).collect();
        if presents.is_empty() { return Err("Le profil source n'a aucun de ces fichiers de réglages.".into()); }
        self.creer_copie(&b, "Avant copie des réglages")?;
        for f in &presents {
            copier_fichier_atomique(&a.dir.join(f), &b.dir.join(f)).map_err(|_| format!("Copie de {f} impossible (copie de secours gardée)."))?;
        }
        Ok(json!({ "copied": presents }))
    }
}

/// Une ligne de cams.txt : « …;x;y;z;rw;rx;ry;rz;… ». Les lignes vides, « # » ou incomplètes sont ignorées.
pub fn lire_cams(contenu: &str) -> Vec<Value> {
    contenu.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l).trim())
        .filter(|l| !l.is_empty() && !l.starts_with('#') && l.contains(';'))
        .filter_map(|l| {
            let compact: String = l.chars().filter(|c| !c.is_whitespace()).collect();
            let p: Vec<&str> = compact.split(';').collect();
            if p.len() < 8 { return None; }
            let n: Vec<f64> = p[1..8].iter().map(|v| number(v)).collect();
            if n.iter().any(|x| !x.is_finite()) { return None; }
            Some(json!({ "x": nombre(n[0]), "y": nombre(n[1]), "z": nombre(n[2]), "rot": n[3..7].iter().map(|v| nombre(*v)).collect::<Vec<_>>(), "raw": l }))
        }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::essais::{atelier, faux_profil};
    use std::fs;

    #[test]
    fn console_et_convoi() {
        let (a, docs, _) = atelier(&[]);
        assert_eq!(a.console_state("ets2").unwrap(), json!({ "found": false, "enabled": false }));
        assert_eq!(a.convoy("ats").unwrap(), json!({ "found": false, "size": null }));
        assert_eq!(a.set_console("ets2", true).unwrap_err(), "Fichier config.cfg introuvable : lance le jeu une fois.");
        for f in [a.console_state("x"), a.convoy("x"), a.set_console("x", true), a.set_convoy("x", true), a.cams("x")] {
            assert_eq!(f.unwrap_err(), "Jeu inconnu.", "S11");
        }
        let cfg = docs.join("Euro Truck Simulator 2/config.cfg");
        fs::create_dir_all(cfg.parent().unwrap()).unwrap();
        fs::write(&cfg, b"# caf\xe9 (octet latin-1)\nuset g_developer \"0\"\nuset g_console 0\nuset g_max_convoy_size \"8\"\n").unwrap();
        assert_eq!(a.console_state("ets2").unwrap()["enabled"], false);
        assert_eq!(a.set_console("ets2", true).unwrap(), json!({ "found": true, "enabled": true }));
        let t = fs::read(&cfg).unwrap();
        assert!(t.starts_with(b"# caf\xe9"), "octet non UTF-8 conservé");
        assert!(String::from_utf8_lossy(&t).contains("uset g_developer \"1\"\nuset g_console \"1\"\n"));
        assert!(docs.join("Euro Truck Simulator 2/config.cfg.avant-truck-coach-hub").exists());
        assert_eq!(a.set_convoy("ets2", true).unwrap(), json!({ "found": true, "size": 128 }));
        assert_eq!(a.set_convoy("ets2", false).unwrap()["size"], 8);
        // clé absente : ajoutée à la fin
        fs::write(&cfg, "uset autre 1").unwrap();
        a.set_console("ets2", true).unwrap();
        assert_eq!(fs::read_to_string(&cfg).unwrap(), "uset autre 1\nuset g_developer \"1\"\nuset g_console \"1\"");
        let restes: Vec<_> = fs::read_dir(cfg.parent().unwrap()).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().contains(".tmp")).collect();
        assert!(restes.is_empty());
    }

    #[test]
    fn jeu_ouvert_refuse() {
        let (a, docs, _) = atelier(&["amtrucks.exe"]);
        let cfg = docs.join("American Truck Simulator/config.cfg");
        fs::create_dir_all(cfg.parent().unwrap()).unwrap();
        fs::write(&cfg, "uset g_console 0").unwrap();
        assert_eq!(a.set_console("ats", true).unwrap_err(), "Ferme American Truck Simulator d'abord : le jeu réécrit ce réglage en quittant.");
    }

    #[test]
    fn cams_comme_le_js() {
        let c = lire_cams("# commentaire\nfree;-100.5;20;3000.25;0.9;0;0.4;0;\r\nautre;1;2;3;1;0;0;0;\ncourte;1;2\nmauvaise;a;1;1;1;1;1;1\n");
        assert_eq!(c.len(), 2);
        assert_eq!(c[0], json!({ "x": -100.5, "y": 20, "z": 3000.25, "rot": [0.9, 0, 0.4, 0], "raw": "free;-100.5;20;3000.25;0.9;0;0.4;0;" }));
        let (a, docs, _) = atelier(&[]);
        assert_eq!(a.cams("ats").unwrap(), json!({ "found": false, "positions": [], "modified": 0 }));
        fs::create_dir_all(docs.join("American Truck Simulator")).unwrap();
        fs::write(docs.join("American Truck Simulator/cams.txt"), "x;1;2;3;1;0;0;0;").unwrap();
        let r = a.cams("ats").unwrap();
        assert_eq!(r["found"], true);
        assert_eq!(r["positions"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn copie_des_reglages_entre_jeux() {
        let (a, docs, _) = atelier(&[]);
        let de = faux_profil(&docs, "ets2", "profiles", "Source");
        let vers = faux_profil(&docs, "ats", "profiles", "Cible");
        assert_eq!(a.copy_config(&de, &de, &[]).unwrap_err(), "Choisis deux profils différents.");
        assert_eq!(a.copy_config(&de, &vers, &["autre".into()]).unwrap_err(), "Aucun fichier choisi.");
        assert_eq!(a.copy_config(&de, &vers, &[]).unwrap_err(), "Le profil source n'a aucun de ces fichiers de réglages.");
        let (pa, pb) = (a.resoudre(&de).unwrap(), a.resoudre(&vers).unwrap());
        fs::write(pa.dir.join("controls.sii"), "touches").unwrap();
        fs::write(pa.dir.join("config_local.cfg"), "local").unwrap();
        assert_eq!(a.copy_config(&de, &vers, &["controls".into(), "config".into()]).unwrap(), json!({ "copied": ["controls.sii"] }));
        assert_eq!(fs::read_to_string(pb.dir.join("controls.sii")).unwrap(), "touches");
        assert!(!pb.dir.join("config_local.cfg").exists());
        assert_eq!(a.copy_config(&de, &vers, &[]).unwrap()["copied"], json!(["controls.sii", "config_local.cfg"]));
        assert_eq!(a.liste_copies(&pb)[0]["label"], "Avant copie des réglages");
    }
}
