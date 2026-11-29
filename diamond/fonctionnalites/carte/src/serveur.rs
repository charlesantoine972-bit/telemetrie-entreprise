//! Serveur TCH Map (port de `tchMap` de main.js). TCH Map (GPL-3) est un programme Node séparé :
//! `node <gpl>/relais.cjs <tch-map>/server.js <données>/TCH Map`. Le relais transmet nos lignes JSON au
//! canal de messages de Node (`process.on('message')` de server.js) et nous renvoie ses messages en lignes
//! `@TCH {…}`. server.js écoute 127.0.0.1 sur un port au hasard, derrière un jeton secret (PROTOCOLE.md).
use crate::processus::{commande, message_tch};
use regex::Regex;
use serde_json::{json, Map, Value};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

type Rappel = Arc<dyn Fn(Value) + Send + Sync>;

struct Lien { enfant: Child, entree: ChildStdin, url: Option<String>, numero: u64 }

/// Serveur de la carte : lancé une seule fois, à la demande, arrêté avec `arreter` (ou à la destruction).
pub struct ServeurCarte {
    tch_map: PathBuf,
    relais: PathBuf,
    node: PathBuf,
    donnees: PathBuf,
    demarrage: Mutex<()>,
    lien: Arc<Mutex<Option<Lien>>>,
    rappel: Arc<Mutex<Option<Rappel>>>,
    numero: AtomicU64,
    delai: Duration,
}

/// Adresse attendue : `http://127.0.0.1:<port>/<jeton de 48 chiffres hexadécimaux>/` (même contrôle que main.js).
pub(crate) fn adresse_valide(url: &str) -> bool {
    Regex::new(r"^http://127\.0\.0\.1:\d+/[0-9a-f]{48}/$").is_ok_and(|r| r.is_match(url))
}

impl ServeurCarte {
    /// `tch_map` : dossier tch-map ; `relais` : gpl/relais.cjs ; `node` : programme Node fourni ;
    /// `donnees` : `<données>/TCH Map` (cartes préparées). Tous construits par l'appelant.
    pub fn new(tch_map: PathBuf, relais: PathBuf, node: PathBuf, donnees: PathBuf) -> Self {
        ServeurCarte { tch_map, relais, node, donnees, demarrage: Mutex::new(()), lien: Arc::new(Mutex::new(None)),
            rappel: Arc::new(Mutex::new(None)), numero: AtomicU64::new(0), delai: Duration::from_secs(15) }
    }

    /// Facultatif : reçoit les autres messages de TCH Map (aujourd'hui il n'envoie que `ready`).
    pub fn quand_message(&self, f: impl Fn(Value) + Send + Sync + 'static) {
        if let Ok(mut r) = self.rappel.lock() { *r = Some(Arc::new(f)); }
    }

    /// Adresse de la carte si le serveur tourne.
    pub fn adresse(&self) -> Option<String> { self.lien.lock().ok()?.as_ref()?.url.clone() }

    /// `tchMap.start()` : lance le serveur (une seule fois ; un second appel attend le premier), attend
    /// `{type: 'ready'}` 15 s au plus, vérifie l'adresse, envoie les villes (`{ets2: […], ats: […]}`).
    /// Bloquant jusqu'à 15 s : à appeler hors du fil principal.
    pub fn demarrer(&self, villes: Value) -> Result<String, String> {
        let _un_seul = self.demarrage.lock().map_err(|_| "La carte ne répond pas.".to_string())?;
        if let Some(u) = self.adresse() { return Ok(u); }
        self.arreter();
        let mut c = commande(&self.node, false);
        c.arg(&self.relais).arg(self.tch_map.join("server.js")).arg(&self.donnees)
            .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        // La raison d'un échec doit être lisible par le joueur (et par nous) : programme introuvable, erreur de Node…
        let mut enfant = c.spawn().map_err(|e| format!("Impossible de lancer la carte : {} introuvable ou bloqué ({e}).",
            self.node.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "node".into())))?;
        let erreurs = Arc::new(Mutex::new(Vec::<String>::new()));
        if let Some(e) = enfant.stderr.take() {
            let tampon = erreurs.clone();
            std::thread::spawn(move || {
                for l in BufReader::new(e).lines().map_while(Result::ok) {
                    if let Ok(mut t) = tampon.lock() { if t.len() < 40 && !l.trim().is_empty() { t.push(l.trim().chars().take(300).collect()); } }
                }
            });
        }
        let (Some(entree), Some(sortie)) = (enfant.stdin.take(), enfant.stdout.take()) else {
            let _ = enfant.kill();
            return Err("Impossible de lancer la carte.".into());
        };
        let numero = self.numero.fetch_add(1, Ordering::SeqCst);
        if let Ok(mut l) = self.lien.lock() { *l = Some(Lien { enfant, entree, url: None, numero }); }
        // Lecture des messages du relais ; à la fin du flux (programme arrêté), on oublie ce serveur
        let (tx, rx) = channel::<String>();
        let (lien, rappel) = (self.lien.clone(), self.rappel.clone());
        std::thread::spawn(move || {
            let mut r = BufReader::new(sortie);
            let mut ligne = String::new();
            let mut pret = Some(tx);
            while r.read_line(&mut ligne).map(|n| n > 0).unwrap_or(false) {
                if let Some(m) = message_tch(ligne.trim_end()) {
                    if m["type"] == "ready" {
                        if let Some(tx) = pret.take() { let _ = tx.send(m["url"].as_str().unwrap_or("").to_string()); }
                    } else if let Some(f) = rappel.lock().ok().and_then(|f| f.clone()) { f(m); }
                }
                ligne.clear();
            }
            if let Ok(mut l) = lien.lock() {
                if l.as_ref().is_some_and(|x| x.numero == numero) {
                    if let Some(mut x) = l.take() { let _ = x.enfant.kill(); let _ = x.enfant.wait(); }
                }
            }
        });
        let url = match rx.recv_timeout(self.delai) {
            Ok(u) => u,
            Err(RecvTimeoutError::Timeout) | Err(RecvTimeoutError::Disconnected) => {
                self.arreter();
                std::thread::sleep(Duration::from_millis(200));
                // Première ligne d'erreur de Node (« Error: Cannot find module … »), sinon la première ligne.
                let detail = erreurs.lock().ok().and_then(|t| t.iter().find(|l| l.contains("Error")).or(t.first()).cloned()).unwrap_or_default();
                return Err(if detail.is_empty() { "La carte ne répond pas.".into() } else { format!("La carte ne répond pas. Détail : {detail}") });
            }
        };
        if !adresse_valide(&url) {
            self.arreter();
            return Err("Adresse de carte invalide.".into());
        }
        if let Ok(mut l) = self.lien.lock() {
            match l.as_mut() { Some(x) if x.numero == numero => x.url = Some(url.clone()), _ => return Err("La carte ne répond pas.".into()) }
        }
        let mut m = Map::new();
        m.insert("type".into(), json!("cities"));
        if let Value::Object(v) = villes { m.extend(v); }
        self.envoyer(&Value::Object(m));
        Ok(url)
    }

    /// Envoie un message à TCH Map (`config`, `theme`, `cities`, `trail`, `state`, `donnees`). Sans effet si
    /// le serveur ne tourne pas (comme `tchMap.post`).
    pub fn envoyer(&self, m: &Value) {
        let Ok(mut l) = self.lien.lock() else { return };
        if let Some(x) = l.as_mut() {
            let _ = writeln!(x.entree, "{m}").and_then(|_| x.entree.flush());
        }
    }

    /// `tchMap.stop()` : ferme l'entrée du relais (il arrête server.js puis s'arrête), attend 2 s au plus,
    /// sinon arrête le relais de force.
    pub fn arreter(&self) {
        let lien = self.lien.lock().ok().and_then(|mut l| l.take());
        let Some(Lien { mut enfant, entree, .. }) = lien else { return };
        drop(entree);
        let fin = Instant::now() + Duration::from_secs(2);
        while Instant::now() < fin {
            if !matches!(enfant.try_wait(), Ok(None)) { return; }
            std::thread::sleep(Duration::from_millis(20));
        }
        let _ = enfant.kill();
        let _ = enfant.wait();
    }
}

impl Drop for ServeurCarte {
    fn drop(&mut self) { self.arreter(); }
}

#[cfg(test)]
#[path = "serveur_tests.rs"]
mod tests;
