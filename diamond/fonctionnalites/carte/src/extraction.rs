//! Préparation de la carte du jeu (port de `carteJeu.lancer` de main.js) : programme séparé
//! `node --max-old-space-size=4096 <tch-map>/extraction/extraire.cjs <dossier du jeu> <sortie>` (GPL-3),
//! lecture seule des .scs. Progression lue sur sa sortie (lignes `@TCH {…}`), journal de la dernière
//! tentative dans `<jeu>/journal.txt`, arrêt s'il n'avance plus pendant 3 min, nouvel essai en mode simple.
use crate::jeu::{CarteJeu, Progression};
use crate::processus::{commande, horodatage, iso, lire_lignes, message_tch, Ligne};
use serde_json::{json, Map, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant, SystemTime};

/// Une tentative de préparation.
#[derive(Clone)]
struct Essai { game: &'static str, dir: PathBuf, en_jeu: bool, auto: bool, simple: bool }

/// Ce que lance une tentative : nom du dossier, dossier de sortie, lignes du programme.
struct Lance { stamp: String, out: PathBuf, rx: Receiver<Ligne> }

fn ajouter(journal: &Path, t: &str) {
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(journal) { let _ = f.write_all(t.as_bytes()); }
}

fn avec_jeu(game: &str, m: &Map<String, Value>) -> Value {
    let mut v = Map::new();
    v.insert("game".into(), json!(game));
    v.extend(m.clone());
    Value::Object(v)
}

fn vrai(v: &Value) -> bool { !matches!(v, Value::Null | Value::Bool(false)) && v != "" && v != 0 }

impl CarteJeu {
    fn journal(&self, game: &str) -> PathBuf { self.dossier(game).join("journal.txt") }

    /// `tchMap.preparer(g)` : lance la préparation. `dossier_jeu` : dossier d'installation trouvé par l'appelant ;
    /// `en_jeu` : le jeu envoie des données (moitié moins de cœurs) ; `auto` : lancement automatique.
    /// Renvoie `{ok: true}` ou `{ok: false, error}` ; la suite arrive par `progression`.
    pub fn lancer(&self, game: &str, dossier_jeu: Option<&Path>, en_jeu: bool, auto: bool, progression: Progression) -> Value {
        let game = crate::jeu(game);
        {
            let Ok(mut e) = self.i.etat.lock() else { return json!({ "ok": false, "error": "Carte indisponible." }) };
            if e.actif { return json!({ "ok": false, "error": "Une préparation de carte est déjà en cours." }); }
            let Some(_) = dossier_jeu else {
                return json!({ "ok": false, "error": "Jeu introuvable : indique son dossier dans Paramètres → Jeu." });
            };
            e.actif = true;
            e.game = game;
            e.annule = false;
            e.avance = json!({ "etape": "lecture", "s": 0, "auto": auto }).as_object().cloned();
        }
        let essai = Essai { game, dir: dossier_jeu.unwrap_or(Path::new("")).to_path_buf(), en_jeu, auto, simple: false };
        match self.demarrer(&essai) {
            Ok(l) => {
                let moi = self.clone();
                std::thread::spawn(move || moi.surveiller(essai, l, progression));
                json!({ "ok": true })
            }
            Err(err) => {
                if let Ok(mut e) = self.i.etat.lock() { e.actif = false; e.avance = None; }
                json!({ "ok": false, "error": err })
            }
        }
    }

    /// Lance une tentative (nouveau dossier de sortie, journal remis à zéro).
    fn demarrer(&self, essai: &Essai) -> Result<Lance, String> {
        let stamp = horodatage(SystemTime::now());
        let out = self.dossier(essai.game).join(&stamp);
        std::fs::create_dir_all(&out).map_err(|_| "Impossible de créer le dossier de la carte.".to_string())?;
        let ext = self.i.tch_map.join("extraction");
        let fond = self.i.tch_map.join("viewer").join("fond").join(if essai.game == "ats" { "terres.geojson" } else { "terres-ets2.geojson" });
        let coeurs = std::thread::available_parallelism().map_or(1, |n| n.get());
        let libres = { let mut s = sysinfo::System::new(); s.refresh_memory(); s.available_memory() / (1 << 20) };
        let journal = self.journal(essai.game);
        let _ = std::fs::write(&journal, format!("{} — {} — {coeurs} cœurs, {libres} Mo libres{}{}\n", iso(SystemTime::now()),
            essai.dir.display(), if essai.en_jeu { ", jeu en cours" } else { "" }, if essai.simple { ", mode simple" } else { "" }));
        let mut c = commande(&self.i.node, true);
        c.arg("--max-old-space-size=4096").arg(ext.join("extraire.cjs")).arg(&essai.dir).arg(&out)
            .env("TCH_LANGUE", "fr_fr").env("TCH_RESSOURCES", &ext).env("TCH_FOND", &fond)
            .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        // Pendant une partie, la préparation se fait discrète : moitié moins de cœurs (et toujours en priorité basse)
        if essai.en_jeu { c.env("TCH_OUVRIERS", (coeurs.saturating_sub(2) / 2).clamp(1, 4).to_string()); }
        if essai.simple { c.env("TCH_OUVRIERS", "0"); } // secours : tout sur un seul fil
        let mut enfant = match c.spawn() {
            Ok(e) => e,
            Err(_) => { let _ = std::fs::remove_dir_all(&out); return Err("Impossible de lancer la préparation de la carte.".into()); }
        };
        let (tx, rx) = channel();
        if let Some(s) = enfant.stdout.take() { lire_lignes(s, true, tx.clone()); }
        if let Some(s) = enfant.stderr.take() { lire_lignes(s, false, tx); }
        if let Ok(mut e) = self.i.etat.lock() { e.enfant = Some(enfant); }
        Ok(Lance { stamp, out, rx })
    }

    /// Suit les tentatives jusqu'au bout (fil à part).
    fn surveiller(&self, mut essai: Essai, mut l: Lance, progression: Progression) {
        let game = essai.game;
        let journal = self.journal(game);
        loop {
            let (mut fini, mut erreur, mut bloque) = (false, None::<String>, false);
            let mut vu = Instant::now();
            let mut lire = |ligne: Ligne, vu: &mut Instant| {
                *vu = Instant::now();
                ajouter(&journal, &format!("{}\n", ligne.texte));
                let Some(m) = ligne.sortie.then(|| message_tch(&ligne.texte)).flatten() else { return };
                let avance = {
                    let Ok(mut e) = self.i.etat.lock() else { return };
                    let avant = e.avance.as_ref().and_then(|a| a.get("version").cloned());
                    let mut a = Map::new();
                    for k in ["etape", "s", "mo", "fait", "total"] { if let Some(v) = m.get(k) { a.insert(k.into(), v.clone()); } }
                    a.insert("auto".into(), json!(essai.auto));
                    if let Some(v) = m.get("version").filter(|v| vrai(v)).cloned().or(avant) { a.insert("version".into(), v); }
                    e.avance = Some(a.clone());
                    a
                };
                if m["etape"] == "fini" { fini = true; }
                if m["etape"] == "erreur" { erreur = Some(m["message"].as_str().map_or_else(|| m["message"].to_string(), String::from)); }
                progression(avec_jeu(game, &avance));
            };
            // Attente de la fin du programme, en lisant ses lignes
            let code = loop {
                match l.rx.recv_timeout(Duration::from_millis(200)) {
                    Ok(ligne) => lire(ligne, &mut vu),
                    Err(RecvTimeoutError::Timeout) | Err(RecvTimeoutError::Disconnected) => {}
                }
                let Ok(mut e) = self.i.etat.lock() else { break None };
                // Sécurité : si plus rien n'avance pendant 3 minutes, on arrête (puis nouvel essai en mode simple)
                if !bloque && vu.elapsed() > self.i.garde {
                    bloque = true;
                    ajouter(&journal, "Bloquée depuis 3 minutes : arrêt.\n");
                    if let Some(c) = e.enfant.as_mut() { let _ = c.kill(); }
                }
                match e.enfant.as_mut().map(|c| c.try_wait()) {
                    Some(Ok(Some(st))) => { e.enfant = None; break st.code(); }
                    Some(Ok(None)) => {}
                    _ => { e.enfant = None; break None; }
                }
            };
            // Dernières lignes encore en route (le message « fini » arrive souvent juste avant la fin)
            let fin = Instant::now() + Duration::from_secs(2);
            while let Ok(ligne) = l.rx.recv_timeout(fin.saturating_duration_since(Instant::now())) { lire(ligne, &mut vu); }
            let code_txt = code.map_or_else(|| "null".to_string(), |c| c.to_string());
            ajouter(&journal, &format!("Fin (code {code_txt})\n"));
            let annule = self.i.etat.lock().map(|e| e.annule).unwrap_or(true);
            if fini && code == Some(0) {
                let courant = self.dossier(game).join("courant.txt");
                let tmp = courant.with_extension("txt.tmp");
                if std::fs::write(&tmp, &l.stamp).is_err() || std::fs::rename(&tmp, &courant).is_err() { let _ = std::fs::write(&courant, &l.stamp); }
                self.nettoyer(game, &l.stamp);
                self.terminer();
                let rappel = self.i.fini.lock().ok().and_then(|f| f.clone());
                if let Some(f) = rappel { f(game, &l.stamp); }
                let mut m = Map::new();
                m.insert("etape".into(), json!("fini"));
                if let Value::Object(s) = self.statut(game, Some(&essai.dir)) { m.extend(s); }
                progression(avec_jeu(game, &m));
                return;
            }
            let _ = std::fs::remove_dir_all(&l.out);
            // Échec avec plusieurs cœurs (bloquée, ouvrier arrêté…) : on réessaie une fois, tout seul, en mode simple
            let ouvrier = erreur.as_deref().is_some_and(|t| { let b = t.to_lowercase(); b.contains("ouvrier") || b.contains("worker") });
            if !essai.simple && !annule && (bloque || ouvrier || erreur.is_none()) {
                if let Ok(mut e) = self.i.etat.lock() { e.avance = json!({ "etape": "lecture", "s": 0, "auto": essai.auto }).as_object().cloned(); }
                progression(json!({ "game": game, "etape": "lecture", "s": 0, "message": "Nouvel essai en mode simple…" }));
                std::thread::sleep(self.i.pause_essai);
                essai.simple = true;
                let encore = !self.i.etat.lock().map(|e| e.annule).unwrap_or(true);
                match encore.then(|| self.demarrer(&essai)) {
                    Some(Ok(n)) => { l = n; continue; }
                    Some(Err(e)) => erreur = Some(e),
                    None => {}
                }
            }
            self.terminer();
            let texte = erreur.unwrap_or_else(|| format!("La préparation s'est arrêtée (code {code_txt})."));
            progression(json!({ "game": game, "etape": "erreur", "message": format!("{texte} Détails : {}", journal.display()) }));
            return;
        }
    }

    fn terminer(&self) {
        if let Ok(mut e) = self.i.etat.lock() { e.actif = false; e.avance = None; e.enfant = None; e.annule = false; }
    }
}

#[cfg(test)]
#[path = "extraction_tests.rs"]
mod tests;
