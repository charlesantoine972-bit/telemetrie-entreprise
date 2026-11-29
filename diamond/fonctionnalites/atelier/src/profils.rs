//! Profils et sauvegardes : liste, profils supprimés, créneaux, résumé, analyse, copie d'un profil.
use crate::analyse::{controler_creneau, controler_fichier};
use crate::bilan::resume;
use crate::dechiffrer::lire_sii;
use crate::fichiers::{copier_dossier, ecrire_atomique, modifie_ms, sous_dossiers};
use crate::sii::{dec_str, enc_str, get, set, verifier_nom};
use crate::{nom_sur, Atelier, Resultat, JEUX, TYPES_PROFIL};
use serde_json::{json, Value};
use std::path::Path;

/// Le nom du dossier d'un profil est le nom du profil écrit en hexadécimal.
pub(crate) fn decoder_nom(dossier: &str) -> String {
    if !dossier.is_empty() && dossier.len().is_multiple_of(2) && dossier.bytes().all(|b| b.is_ascii_hexdigit()) {
        let octets: Vec<u8> = (0..dossier.len()).step_by(2).filter_map(|i| u8::from_str_radix(&dossier[i..i + 2], 16).ok()).collect();
        let s = String::from_utf8_lossy(&octets).into_owned();
        if !s.is_empty() && !s.chars().any(|c| (c as u32) < 0x20) { return s; }
    }
    dossier.to_string()
}

/// Nom réel lu dans un profile.sii en texte clair (après un renommage par l'Atelier). Un fichier chiffré
/// n'est pas déchiffré ici, comme dans la version classique : la liste des profils reste instantanée.
fn nom_en_clair(fichier: &Path) -> Option<String> {
    let octets = std::fs::read(fichier).ok()?;
    if !octets.starts_with(b"SiiNunit") { return None; }
    let t = String::from_utf8_lossy(&octets);
    let v = t.split('\n').find_map(|l| l.strip_prefix(" profile_name: "))?;
    Some(dec_str(Some(v))).filter(|n| !n.is_empty())
}

fn libelle_creneau(slot: &str, nom: &str) -> String {
    match slot {
        "autosave" => "Sauvegarde automatique".into(),
        "quicksave" => "Sauvegarde rapide".into(),
        s if s.starts_with("autosave_drive") => "Auto (conduite)".into(),
        s if s.starts_with("autosave_job") => "Auto (mission)".into(),
        s if nom.is_empty() => format!("Sauvegarde {s}"),
        _ => nom.into(),
    }
}

fn trier_recents(v: &mut [Value], cle: &str) {
    v.sort_by(|a, b| b[cle].as_i64().unwrap_or(0).cmp(&a[cle].as_i64().unwrap_or(0)));
}

impl Atelier {
    /// `atelier.profiles()` : profils des deux jeux, du plus récent au plus ancien.
    pub fn profiles(&self) -> Resultat {
        let mut out = Vec::new();
        for j in &JEUX {
            for kind in TYPES_PROFIL {
                let dossier = self.dossier_jeu(j).join(kind);
                // Un dossier temporaire du Hub (« ….tch-… ») resté après une coupure n'est pas un profil.
                for folder in sous_dossiers(&dossier).into_iter().filter(|f| !f.contains(".tch-")) {
                    let plein = dossier.join(&folder);
                    let mut modifie = modifie_ms(&plein.join("profile.sii"));
                    if modifie == 0 { modifie = modifie_ms(&plein); }
                    let name = nom_en_clair(&plein.join("profile.sii")).unwrap_or_else(|| decoder_nom(&folder));
                    let id = format!("{}/{kind}/{folder}", j.code);
                    let backups = self.resoudre(&id).map(|p| self.liste_copies(&p)).unwrap_or_default();
                    out.push(json!({ "id": id, "game": j.code, "gameName": j.nom, "kind": kind, "folder": folder, "name": name,
                        "cloud": kind == "steam_profiles", "modified": modifie, "backups": backups }));
                }
            }
        }
        trier_recents(&mut out, "modified");
        Ok(Value::Array(out))
    }

    /// `atelier.deletedProfiles()` : profils absents du jeu dont le Hub garde des copies.
    pub fn deleted_profiles(&self) -> Resultat {
        let mut out = Vec::new();
        for j in &JEUX {
            for kind in TYPES_PROFIL {
                for folder in sous_dossiers(&self.copies().join(j.code).join(kind)) {
                    let id = format!("{}/{kind}/{folder}", j.code);
                    let Ok(p) = self.resoudre(&id) else { continue };
                    if p.dir.exists() { continue; }
                    let backups = self.liste_copies(&p);
                    let Some(recente) = backups.first().and_then(|b| b["name"].as_str()) else { continue };
                    let name = nom_en_clair(&p.store.join(recente).join("profile.sii")).unwrap_or_else(|| decoder_nom(&folder));
                    out.push(json!({ "id": id, "game": j.code, "gameName": j.nom, "kind": kind, "folder": folder, "name": name,
                        "cloud": kind == "steam_profiles", "backups": backups }));
                }
            }
        }
        let recente = |v: &Value| v["backups"][0]["name"].as_str().unwrap_or("").to_string();
        out.sort_by_key(|v| std::cmp::Reverse(recente(v)));
        Ok(Value::Array(out))
    }

    /// Créneaux de sauvegarde (dossiers de `save/` qui ont un game.sii), du plus récent au plus ancien.
    fn creneaux(&self, dir: &Path) -> Vec<Value> {
        let save = dir.join("save");
        let mut out: Vec<Value> = sous_dossiers(&save).into_iter()
            .filter(|d| d != "multiplayer_backup" && save.join(d).join("game.sii").is_file())
            .map(|d| {
                let c = save.join(&d);
                // Nom donné en jeu (info.sii) ; la version classique le laissait avec ses « \xHH » : décodé ici.
                let nom = lire_sii(&c.join("info.sii")).ok().map(|t| dec_str(get(&t, "name"))).unwrap_or_default();
                json!({ "slot": d, "label": libelle_creneau(&d, &nom), "name": nom, "modified": modifie_ms(&c.join("game.sii")) })
            }).collect();
        trier_recents(&mut out, "modified");
        out
    }

    /// `atelier.slots(id)`.
    pub fn slots(&self, id: &str) -> Resultat {
        let p = self.resoudre(id)?;
        Ok(Value::Array(self.creneaux(&p.dir)))
    }

    /// `atelier.summary(id, slot)` : bilan complet d'une sauvegarde (lecture seule).
    pub fn summary(&self, id: &str, slot: &str) -> Resultat {
        let p = self.resoudre(id)?;
        if !nom_sur(slot, |c| c.is_ascii_alphanumeric() || c == '_' || c == '-') { return Err("Sauvegarde inconnue.".into()); }
        let fichier = p.dir.join("save").join(slot).join("game.sii");
        if !fichier.is_file() { return Err("Sauvegarde introuvable.".into()); }
        let texte = lire_sii(&fichier)?;
        let mut r = resume(&texte)?;
        let profil = lire_sii(&p.dir.join("profile.sii")).ok();
        let nom = |k| profil.as_deref().map(|t| dec_str(get(t, k))).unwrap_or_default();
        r.insert("profileName".into(), json!(nom("profile_name")));
        r.insert("companyName".into(), json!(nom("company_name")));
        Ok(Value::Object(r))
    }

    /// `atelier.analyze(id)` : profile.sii et chaque sauvegarde sont-ils corrompus ? (lecture seule)
    pub fn analyze(&self, id: &str) -> Resultat {
        let p = self.resoudre(id)?;
        if !p.dir.is_dir() { return Err("Dossier du profil introuvable.".into()); }
        let profil = controler_fichier(&p.dir.join("profile.sii"), &["user_profile"], false);
        let save = p.dir.join("save");
        let libelles: Vec<(String, String)> = self.creneaux(&p.dir).into_iter()
            .map(|c| (c["slot"].as_str().unwrap_or("").into(), c["label"].as_str().unwrap_or("").into())).collect();
        let mut slots: Vec<Value> = sous_dossiers(&save).into_iter().filter(|d| d != "multiplayer_backup").map(|d| {
            let c = save.join(&d);
            let mut modifie = modifie_ms(&c.join("game.sii"));
            if modifie == 0 { modifie = modifie_ms(&c); }
            let label = libelles.iter().find(|(s, _)| *s == d).map(|(_, l)| l.clone())
                .unwrap_or_else(|| if d == "autosave" { "Sauvegarde automatique".into() } else { format!("Sauvegarde {d}") });
            let (status, files) = controler_creneau(&c);
            json!({ "slot": d, "label": label, "modified": modifie, "status": status, "files": files })
        }).collect();
        trier_recents(&mut slots, "modified");
        let compte = |k: &str| slots.iter().filter(|s| s["status"] == k).count();
        let en_plus = |k: &str| usize::from(profil["status"] == k);
        let (ok, warn, bad) = (compte("ok"), compte("warn") + en_plus("warn"), compte("bad") + en_plus("bad"));
        let maintenant = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
        Ok(json!({ "id": p.id(), "running": self.en_cours(p.jeu), "tool": true, "profile": profil, "slots": slots,
            "ok": ok, "warn": warn, "bad": bad, "at": maintenant }))
    }

    /// `atelier.duplicate(id, name)` : copie d'un profil sous un nouveau nom, toujours dans `profiles`
    /// (jamais dans le Steam Cloud). La copie est préparée à part puis mise en place d'un coup.
    pub fn duplicate(&self, id: &str, nouveau: &str) -> Resultat {
        let p = self.resoudre(id)?;
        self.exiger_ferme(p.jeu, "avant de dupliquer un profil.")?;
        if !p.dir.is_dir() { return Err("Dossier du profil introuvable.".into()); }
        let name = verifier_nom(nouveau, "Le nom de la copie")?;
        let folder: String = name.bytes().map(|b| format!("{b:02X}")).collect();
        let racine = self.dossier_jeu(p.jeu);
        let pris_dossier = TYPES_PROFIL.iter().any(|k| racine.join(k).join(&folder).exists());
        let bas = name.to_lowercase();
        let pris_nom = self.profiles()?.as_array().into_iter().flatten()
            .any(|x| x["game"] == p.jeu.code && x["name"].as_str().is_some_and(|n| n.to_lowercase() == bas));
        if pris_dossier || pris_nom { return Err(format!("Un profil s'appelle déjà « {name} ». Choisis un autre nom.")); }
        let dst = racine.join("profiles").join(&folder);
        let tmp = racine.join("profiles").join(format!("{folder}.tch-copie-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let preparer = || -> Result<(), String> {
            copier_dossier(&p.dir, &tmp).map_err(|e| format!("copie impossible ({e})."))?;
            let fichier = tmp.join("profile.sii");
            let texte = set(&lire_sii(&fichier)?, "profile_name", &enc_str(&name));
            if !texte.starts_with("SiiNunit") { return Err("Fichier du profil illisible.".into()); }
            ecrire_atomique(&fichier, texte.as_bytes()).map_err(|_| "écriture du profil impossible.".to_string())?;
            std::fs::rename(&tmp, &dst).map_err(|_| "mise en place impossible.".to_string())
        };
        if let Err(e) = preparer() {
            let _ = std::fs::remove_dir_all(&tmp);
            return Err(format!("Copie annulée : {e}"));
        }
        Ok(json!({ "id": format!("{}/profiles/{folder}", p.jeu.code), "name": name }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::essais::{atelier, faux_profil, SAVE};
    use std::fs;

    #[test]
    fn noms_de_dossier() {
        assert_eq!(decoder_nom("4A65616E"), "Jean");
        assert_eq!(decoder_nom("C3A9"), "é");
        assert_eq!(decoder_nom("0A"), "0A");
        assert_eq!(decoder_nom("ABC"), "ABC");
        assert_eq!(decoder_nom("profil"), "profil");
    }

    #[test]
    fn liste_des_profils_et_creneaux() {
        let (a, docs, _) = atelier(&[]);
        let id = faux_profil(&docs, "ets2", "profiles", "Jean");
        let cloud = faux_profil(&docs, "ats", "steam_profiles", "Zoé");
        fs::create_dir_all(docs.join("Euro Truck Simulator 2/profiles/pas-hex")).unwrap();
        fs::create_dir_all(docs.join("Euro Truck Simulator 2/profiles/4A.tch-neuf-1")).unwrap();
        let dir = a.resoudre(&id).unwrap().dir;
        fs::create_dir_all(dir.join("save/1")).unwrap();
        fs::write(dir.join("save/1/game.sii"), SAVE).unwrap();
        fs::write(dir.join("save/1/info.sii"), "SiiNunit\n{\nsave_container : _nameless.2 {\n name: \"Caf\\xc3\\xa9\"\n}\n}\n").unwrap();
        fs::create_dir_all(dir.join("save/multiplayer_backup")).unwrap();
        fs::write(dir.join("save/multiplayer_backup/game.sii"), SAVE).unwrap();
        fs::create_dir_all(dir.join("save/vide")).unwrap();
        let l = a.profiles().unwrap();
        assert_eq!(l.as_array().unwrap().len(), 3);
        let z = l.as_array().unwrap().iter().find(|p| p["id"] == cloud).unwrap();
        assert_eq!(z["name"], "Zoé");
        assert_eq!(z["cloud"], true);
        assert_eq!(z["gameName"], "American Truck Simulator");
        assert_eq!(z["backups"], json!([]));
        let s = a.slots(&id).unwrap();
        let noms: Vec<&str> = s.as_array().unwrap().iter().map(|c| c["slot"].as_str().unwrap()).collect();
        assert_eq!(noms.len(), 2);
        let un = s.as_array().unwrap().iter().find(|c| c["slot"] == "1").unwrap();
        assert_eq!(un["label"], "Café");
        assert_eq!(s.as_array().unwrap().iter().find(|c| c["slot"] == "autosave").unwrap()["label"], "Sauvegarde automatique");
        assert_eq!(a.slots("ets2/profiles/..").unwrap_err(), "Profil inconnu.");
        assert_eq!(libelle_creneau("autosave_job_3", ""), "Auto (mission)");
        assert_eq!(libelle_creneau("7", ""), "Sauvegarde 7");
    }

    #[test]
    fn resume_et_analyse() {
        let (a, docs, _) = atelier(&[]);
        let id = faux_profil(&docs, "ets2", "profiles", "Jean");
        let r = a.summary(&id, "autosave").unwrap();
        assert_eq!(r["profileName"], "Jean");
        assert_eq!(r["companyName"], "TCH");
        assert_eq!(r["money"], 5000);
        assert_eq!(r["bilan"]["trucks"], 3);
        assert_eq!(a.summary(&id, "../x").unwrap_err(), "Sauvegarde inconnue.");
        assert_eq!(a.summary(&id, "absent").unwrap_err(), "Sauvegarde introuvable.");
        let dir = a.resoudre(&id).unwrap().dir;
        fs::create_dir_all(dir.join("save/2")).unwrap();
        fs::write(dir.join("save/2/game.sii"), &SAVE[..SAVE.len() / 2]).unwrap();
        let an = a.analyze(&id).unwrap();
        assert_eq!(an["tool"], true);
        assert_eq!(an["profile"]["status"], "ok");
        assert_eq!((an["ok"].as_u64(), an["warn"].as_u64(), an["bad"].as_u64()), (Some(1), Some(0), Some(1)));
        let deux = an["slots"].as_array().unwrap().iter().find(|s| s["slot"] == "2").unwrap();
        assert_eq!(deux["label"], "Sauvegarde 2");
        assert_eq!(deux["files"][1]["issues"][0], "Fichier absent.");
        assert_eq!(a.analyze("ats/profiles/4A").unwrap_err(), "Dossier du profil introuvable.");
    }

    #[test]
    fn copie_d_un_profil() {
        let (a, docs, _) = atelier(&[]);
        let id = faux_profil(&docs, "ets2", "steam_profiles", "Jean");
        assert!(a.duplicate(&id, "jean").unwrap_err().contains("s'appelle déjà"));
        assert!(a.duplicate(&id, "").unwrap_err().contains("ne peut pas être vide"));
        let r = a.duplicate(&id, "Test $1 é").unwrap();
        assert_eq!(r["name"], "Test $1 é");
        let nouveau = a.resoudre(r["id"].as_str().unwrap()).unwrap();
        assert_eq!(nouveau.kind, "profiles");
        let t = fs::read_to_string(nouveau.dir.join("profile.sii")).unwrap();
        assert!(t.contains(" profile_name: \"Test $1 \\xc3\\xa9\"\n"), "S17 : le $ reste tel quel");
        assert!(nouveau.dir.join("save/autosave/game.sii").exists());
        assert_eq!(fs::read_dir(nouveau.dir.parent().unwrap()).unwrap().count(), 1, "aucun dossier temporaire ne reste");
        // profile.sii illisible : la copie ratée est effacée
        let id2 = faux_profil(&docs, "ats", "profiles", "Bob");
        fs::write(a.resoudre(&id2).unwrap().dir.join("profile.sii"), "abimé").unwrap();
        assert_eq!(a.duplicate(&id2, "Bob 2").unwrap_err(), "Copie annulée : Déchiffrement impossible.");
        assert_eq!(fs::read_dir(docs.join("American Truck Simulator/profiles")).unwrap().count(), 1);
        let (b, docs2, _) = atelier(&["eurotrucks2.exe"]);
        let id3 = faux_profil(&docs2, "ets2", "profiles", "Lea");
        assert_eq!(b.duplicate(&id3, "Lea 2").unwrap_err(), "Ferme Euro Truck Simulator 2 avant de dupliquer un profil.");
    }
}
