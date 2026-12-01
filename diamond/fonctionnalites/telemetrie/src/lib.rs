//! Télémétrie : réception des messages du plugin du jeu (UDP local, 127.0.0.1:47311, JSON) et comptage
//! des kilomètres, portage de `src/telemetry.js` et `src/coach.js` de la version classique.
//! Sans Tauri : l'appelant passe les réglages (forme de getSettings()) et lit les évènements dans une file.
mod coach;
mod etat;
mod historique;
mod js;
mod mission;
mod motifs;
mod reprise;
mod suivi;
mod vues;
#[cfg(test)]
mod tests_etat;

pub use etat::{Etat, Evenement};
pub use mission::{mission_car_job, mission_jeu};
pub use reprise::{dossiers_classiques, reprendre_historique};

use serde_json::Value;
use socket2::{Domain, Protocol, Socket, Type};
use std::net::{SocketAddr, UdpSocket};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub const PORT: u16 = 47311;
const ATTENTE: Duration = Duration::from_millis(200); // cadence des minuteries quand le jeu n'envoie rien

struct Interne {
    etat: Mutex<Etat>,
    arret: AtomicBool,
    fil: Mutex<Option<JoinHandle<()>>>,
}

impl Drop for Interne {
    // Filet de sécurité : sauvegarde finale si l'appelant n'a pas appelé `arreter()`.
    fn drop(&mut self) {
        if let Ok(e) = self.etat.get_mut() { e.arreter(Instant::now()); }
    }
}

/// Réception en arrière-plan : un fil d'exécution écoute le port du plugin.
#[derive(Clone)]
pub struct Telemetrie { interne: Arc<Interne> }

impl Default for Telemetrie {
    /// Sans écoute ni persistance (tests, aperçus).
    fn default() -> Self { Telemetrie::avec_etat(Etat::nouveau(None)) }
}

/// Port ouvert avec SO_REUSEADDR, comme `dgram.createSocket({ type: 'udp4', reuseAddr: true })` :
/// Diamond et la version classique peuvent écouter en même temps.
fn ouvrir(port: u16) -> std::io::Result<UdpSocket> {
    let s = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    s.set_reuse_address(true)?;
    s.bind(&SocketAddr::from(([127, 0, 0, 1], port)).into())?;
    let u: UdpSocket = s.into();
    u.set_read_timeout(Some(ATTENTE))?;
    Ok(u)
}

fn ecouter(sock: UdpSocket, faible: Weak<Interne>) {
    let mut tampon = vec![0u8; 65_536];
    loop {
        let lu = sock.recv(&mut tampon);
        let Some(i) = faible.upgrade() else { break };
        if i.arret.load(Ordering::SeqCst) { break; }
        let t = Instant::now();
        let mut pause = false;
        if let Ok(mut e) = i.etat.lock() {
            match lu {
                Ok(n) => e.recevoir(&tampon[..n], t),
                Err(err) => match err.kind() {
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut | std::io::ErrorKind::Interrupted => {}
                    // Windows signale parfois un « port injoignable » sur UDP : ignoré, comme le fait Node (libuv).
                    std::io::ErrorKind::ConnectionReset => {}
                    _ => { e.erreur_socket = Some(err.to_string()); pause = true; }
                },
            }
            e.tic(t);
        }
        drop(i);
        if pause { std::thread::sleep(ATTENTE); }
    }
}

impl Telemetrie {
    fn avec_etat(etat: Etat) -> Self {
        Telemetrie { interne: Arc::new(Interne { etat: Mutex::new(etat), arret: AtomicBool::new(false), fil: Mutex::new(None) }) }
    }

    /// Écoute le port du plugin, sans historique sur disque.
    pub fn demarrer() -> Self { Self::demarrer_sur(PORT) }

    pub fn demarrer_sur(port: u16) -> Self { Self::lancer(None, port) }

    /// Écoute le port du plugin ; l'historique est lu et écrit dans `dossier/donnees.json`.
    pub fn demarrer_avec(dossier: PathBuf) -> Self { Self::lancer(Some(dossier), PORT) }

    /// Comme `demarrer_avec`, sur un autre port (tests, simulateur).
    pub fn demarrer_avec_sur(dossier: Option<PathBuf>, port: u16) -> Self { Self::lancer(dossier, port) }

    fn lancer(dossier: Option<PathBuf>, port: u16) -> Self {
        let t = Telemetrie::avec_etat(Etat::nouveau(dossier));
        match ouvrir(port) {
            Err(e) => t.avec(|etat| etat.erreur_socket = Some(e.to_string())),
            Ok(sock) => {
                let faible = Arc::downgrade(&t.interne);
                let fil = std::thread::Builder::new().name("tch-telemetrie".into()).spawn(move || ecouter(sock, faible));
                match fil {
                    Ok(f) => { if let Ok(mut place) = t.interne.fil.lock() { *place = Some(f); } }
                    Err(e) => t.avec(|etat| etat.erreur_socket = Some(e.to_string())),
                }
            }
        }
        t
    }

    fn avec<R: Default>(&self, f: impl FnOnce(&mut Etat) -> R) -> R {
        self.interne.etat.lock().map(|mut e| f(&mut e)).unwrap_or_default()
    }

    /// Réglages utilisés entre deux appels (limites de vitesse, cars connus…) par le fil de réception.
    /// `snapshot` et `capacites` les mettent aussi à jour.
    pub fn definir_reglages(&self, reglages: &Value) { self.avec(|e| e.reglages = reglages.clone()); }

    /// `snapshot()` du contrat.
    pub fn snapshot(&self, reglages: &Value) -> Value {
        self.avec(|e| { e.reglages = reglages.clone(); e.snapshot(Instant::now()) })
    }

    /// `journal()` du contrat : `{days, jobs (300 max, sans tracé GPS)}`.
    pub fn journal(&self) -> Value { self.avec(|e| e.journal()) }

    /// `map.history()` du contrat.
    pub fn map_history(&self) -> Value { self.avec(|e| e.map_history(Instant::now())) }

    /// `telemetryCapabilities()` du contrat.
    pub fn capacites(&self, reglages: &Value) -> Value {
        self.avec(|e| { e.reglages = reglages.clone(); e.capacites(Instant::now()) })
    }

    /// Évènements émis depuis le dernier appel (« coachVehicle », « notCoachVehicle », « event », « job »…).
    pub fn prendre_evenements(&self) -> Vec<Evenement> { self.avec(|e| e.prendre_evenements()) }

    /// État de lecture de donnees.json : `{etat: "ok" | "absent" | "restaure" | "defaut" | "bloque", fichierAbime?, erreur?}`,
    /// plus `erreurSauvegarde` si la dernière écriture a échoué.
    pub fn historique(&self) -> Value {
        self.avec(|e| {
            let mut h = e.historique.clone();
            if let (Some(o), Some(err)) = (h.as_object_mut(), &e.erreur_sauvegarde) { o.insert("erreurSauvegarde".into(), Value::String(err.clone())); }
            h
        })
    }

    /// Copie complète de l'historique (contenu de donnees.json), pour l'export et les copies de tes données.
    pub fn donnees(&self) -> Value { self.avec(|e| Value::Object(e.donnees.clone())) }

    /// Remplace l'historique par celui d'un export ou d'une copie (même forme que donnees.json), puis
    /// l'enregistre tout de suite. Refusé si la forme n'est pas la bonne (rien ne change alors) ; une erreur
    /// d'écriture du disque est renvoyée telle quelle.
    pub fn remplacer_donnees(&self, lu: &Value) -> Result<(), String> {
        let octets = serde_json::to_vec(lu).map_err(|_| "Historique illisible.".to_string())?;
        let propre = historique::lire_json(&octets).map_err(|e| format!("Historique refusé : {e}."))?;
        let r: Option<Result<(), String>> = self.avec(|e| {
            e.donnees = historique::fusionner(propre);
            e.sale = true;
            e.sauver();
            Some(match &e.erreur_sauvegarde { Some(err) => Err(err.clone()), None => Ok(()) })
        });
        r.unwrap_or_else(|| Err("Historique occupé : réessaie.".into()))
    }

    /// Jeu connecté (un message reçu il y a moins de 3 s).
    pub fn connecte(&self) -> bool { self.avec(|e| e.connecte(Instant::now())) }

    /// Données assez récentes pour afficher le HUD (moins de 700 ms).
    pub fn frais(&self) -> bool { self.avec(|e| e.frais(Instant::now())) }

    /// Ancienneté du dernier message du plugin (`Date.now() - lastPacket`), `None` si rien reçu.
    pub fn dernier_paquet(&self) -> Option<Duration> {
        self.avec(|e| e.dernier_paquet.map(|p| p.elapsed()))
    }

    /// `stop()` : mission en cours notée « interrompue », sauvegarde finale, port libéré.
    pub fn arreter(&self) {
        self.interne.arret.store(true, Ordering::SeqCst);
        self.avec(|e| e.arreter(Instant::now()));
        let fil = self.interne.fil.lock().ok().and_then(|mut f| f.take());
        if let Some(f) = fil { if f.thread().id() != std::thread::current().id() { let _ = f.join(); } }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn reglages() -> Value { json!({ "vehicleType": "camion", "limitTruck": 90, "limitCar": 100, "racePct": 5 }) }
    fn attendre(t: &Telemetrie, ok: impl Fn(&Value) -> bool) -> bool {
        (0..100).any(|_| { let fait = ok(&t.snapshot(&reglages())); if !fait { std::thread::sleep(Duration::from_millis(20)); } fait })
    }

    #[test]
    fn sans_jeu_rien_n_est_connecte() {
        let t = Telemetrie::default();
        let s = t.snapshot(&reglages());
        assert_eq!(s["connected"], false);
        assert!(s["live"].is_null());
        assert_eq!(s["thresholds"]["limit"], 90);
        assert_eq!(s["jobs"], json!([]));
        assert_eq!(t.journal(), json!({ "days": {}, "jobs": [] }));
        assert!(t.dernier_paquet().is_none());
    }

    #[test]
    fn historique_remplace_par_un_import() {
        let d = historique::tests::dossier("import");
        let t = Telemetrie::demarrer_avec_sur(Some(d.clone()), 47_395);
        assert!(t.remplacer_donnees(&json!({ "jobs": "pas une liste" })).is_err());
        assert_eq!(t.donnees()["jobs"], json!([]), "refusé : rien ne change");
        t.remplacer_donnees(&json!({ "jobs": [{ "from": "Paris" }], "days": {}, "totals": { "loaded": 12 } })).unwrap();
        assert_eq!(t.journal()["jobs"][0]["from"], "Paris");
        assert_eq!(t.donnees()["totals"]["deliveries"], 0, "totaux complétés");
        let lu: Value = serde_json::from_slice(&std::fs::read(d.join("donnees.json")).unwrap()).unwrap();
        assert_eq!(lu["totals"]["loaded"], 12, "enregistré tout de suite");
        t.arreter();
    }

    #[test]
    fn reception_udp_reelle() {
        let t = Telemetrie::demarrer_sur(47_399);
        let envoi = UdpSocket::bind("127.0.0.1:0").unwrap();
        envoi.send_to(br#"{"type":"state","speed":12}"#, "127.0.0.1:47399").unwrap();
        assert!(attendre(&t, |s| s["connected"] == true), "le message UDP doit être reçu");
        assert!(t.frais());
        assert!(t.dernier_paquet().unwrap() < Duration::from_secs(3));
        t.arreter();
    }

    #[test]
    fn deux_applis_sur_le_meme_port_reuseaddr() {
        let a = Telemetrie::demarrer_sur(47_398);
        let b = Telemetrie::demarrer_sur(47_398);
        assert!(a.snapshot(&reglages())["socketError"].is_null());
        assert!(b.snapshot(&reglages())["socketError"].is_null(), "la deuxième écoute s'ouvre aussi");
        a.arreter();
        b.arreter();
    }

    #[test]
    fn mission_par_udp_puis_sauvegarde_finale() {
        let d = historique::tests::dossier("api");
        let t = Telemetrie::demarrer_avec_sur(Some(d.clone()), 47_397);
        let envoi = UdpSocket::bind("127.0.0.1:0").unwrap();
        let job = json!({ "source.city": "Paris", "destination.city": "Lyon", "cargo": "Colis", "income": 5000 });
        for (i, odo) in [100.0, 100.3, 100.6].iter().enumerate() {
            let m = json!({ "type": "state", "speed": 20, "odometer": odo, "x": i * 500, "z": 0, "trailerConnected": true, "job": job,
                "truck": { "id": "vehicle.volvo.fh", "brand": "Volvo", "name": "FH" }, "game": "ets2" });
            envoi.send_to(m.to_string().as_bytes(), "127.0.0.1:47397").unwrap();
            std::thread::sleep(Duration::from_millis(30));
        }
        assert!(attendre(&t, |s| s["job"]["loaded"].as_f64().is_some_and(|k| (k - 0.6).abs() < 1e-9)));
        assert_eq!(t.map_history()["current"]["path"].as_array().unwrap().len(), 3);
        t.arreter();
        let lu: Value = serde_json::from_slice(&std::fs::read(d.join("donnees.json")).unwrap()).unwrap();
        assert_eq!(lu["jobs"][0]["status"], "interrompue");
        assert!(lu["jobs"][0].get("key").is_none());
        assert!(t.prendre_evenements().iter().all(|e| e.nom() != "job"), "arrêt silencieux, comme stop()");
        // Relancée sur le même dossier : l'historique est repris.
        let t2 = Telemetrie::demarrer_avec_sur(Some(d), 47_396);
        assert_eq!(t2.journal()["jobs"][0]["from"], "Paris");
        assert_eq!(t2.historique()["etat"], "ok");
        t2.arreter();
    }
}
