//! Télémétrie : réception des messages du plugin du jeu (UDP local, 127.0.0.1:47311, JSON),
//! comme `src/telemetry.js` de la version classique. Étape 1 : état en direct seulement
//! (pas encore de comptage des kilomètres, d'historique ni de missions suivies).
use serde_json::{json, Value};
use std::net::UdpSocket;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const PORT: u16 = 47311;
const CONNECTE: Duration = Duration::from_secs(3);
const FRAIS: Duration = Duration::from_millis(700);

/// État en mémoire, mis à jour à chaque message du plugin.
pub struct Etat {
    live: Option<Value>,
    dernier: Option<Instant>,
    erreur_socket: Option<String>,
    debut_ms: u64,
}

impl Default for Etat {
    fn default() -> Self {
        let debut_ms = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
        Etat { live: None, dernier: None, erreur_socket: None, debut_ms }
    }
}

impl Etat {
    /// Traite un message brut. Un message illisible est ignoré, comme dans la version classique.
    pub fn recevoir(&mut self, octets: &[u8], maintenant: Instant) {
        let Ok(mut msg) = serde_json::from_slice::<Value>(octets) else { return };
        self.dernier = Some(maintenant);
        match msg.get("type").and_then(Value::as_str) {
            Some("state") => {
                // Une livraison camion prime sur un ancien service de car resté rempli.
                if !msg["job"].is_null() && !msg["busJob"].is_null() { msg["busJob"] = Value::Null; }
                self.live = Some(msg);
            }
            Some("shutdown") => self.live = None,
            _ => {}
        }
    }

    pub fn connecte(&self, maintenant: Instant) -> bool {
        self.dernier.is_some_and(|t| maintenant.duration_since(t) < CONNECTE)
    }

    /// Données assez récentes pour afficher le HUD (le jeu n'envoie plus rien quand il est réduit).
    pub fn frais(&self, maintenant: Instant) -> bool {
        self.dernier.is_some_and(|t| maintenant.duration_since(t) < FRAIS)
    }

    /// Même forme que `snapshot()` du contrat ; les parties pas encore portées sont vides.
    pub fn snapshot(&self, reglages: &Value, maintenant: Instant) -> Value {
        let connecte = self.connecte(maintenant);
        let live = if connecte { self.live.clone() } else { None };
        let enregistre = reglages["vehicleType"].as_str().unwrap_or("camion");
        let vehicule = match &live {
            Some(l) if !l["busJob"].is_null() => "car",
            Some(_) if enregistre == "car" => "car",
            Some(_) => "camion",
            None => enregistre,
        };
        let limite = if vehicule == "car" { &reglages["limitCar"] } else { &reglages["limitTruck"] };
        let zero = json!({ "loaded": 0, "empty": 0 });
        json!({
            "connected": connecte, "socketError": self.erreur_socket, "live": live,
            "job": null, "mission": null, "clockSeconds": null, "coach": null, "gforce": null,
            "thresholds": { "limit": limite, "pct": reglages["racePct"] }, "vehicleType": vehicule,
            "session": { "loaded": 0, "empty": 0, "start": self.debut_ms },
            "totals": zero, "today": zero, "jobs": [], "lastEvent": null
        })
    }
}

/// Réception en arrière-plan : un fil d'exécution écoute le port du plugin.
#[derive(Clone, Default)]
pub struct Telemetrie { etat: Arc<Mutex<Etat>> }

impl Telemetrie {
    pub fn demarrer() -> Self {
        Self::demarrer_sur(PORT)
    }

    pub fn demarrer_sur(port: u16) -> Self {
        let t = Telemetrie::default();
        match UdpSocket::bind(("127.0.0.1", port)) {
            Err(e) => t.etat.lock().unwrap().erreur_socket = Some(e.to_string()),
            Ok(sock) => {
                let etat = t.etat.clone();
                std::thread::spawn(move || {
                    let mut tampon = vec![0u8; 65_536];
                    while let Ok(n) = sock.recv(&mut tampon) {
                        if let Ok(mut e) = etat.lock() { e.recevoir(&tampon[..n], Instant::now()); }
                    }
                });
            }
        }
        t
    }

    pub fn snapshot(&self, reglages: &Value) -> Value {
        self.etat.lock().map(|e| e.snapshot(reglages, Instant::now())).unwrap_or(Value::Null)
    }

    pub fn frais(&self) -> bool {
        self.etat.lock().is_ok_and(|e| e.frais(Instant::now()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reglages() -> Value { json!({ "vehicleType": "camion", "limitTruck": 90, "limitCar": 100, "racePct": 5 }) }

    #[test]
    fn sans_jeu_rien_n_est_connecte() {
        let e = Etat::default();
        let s = e.snapshot(&reglages(), Instant::now());
        assert_eq!(s["connected"], false);
        assert!(s["live"].is_null());
        assert_eq!(s["thresholds"]["limit"], 90);
    }

    #[test]
    fn un_message_state_rend_le_jeu_connecte() {
        let mut e = Etat::default();
        let t = Instant::now();
        e.recevoir(br#"{"type":"state","speed":22.5,"job":{"cargo":"Bois"},"busJob":{"x":1}}"#, t);
        let s = e.snapshot(&reglages(), t);
        assert_eq!(s["connected"], true);
        assert_eq!(s["live"]["speed"], 22.5);
        assert!(s["live"]["busJob"].is_null(), "la livraison camion prime");
        assert_eq!(s["vehicleType"], "camion");
        assert!(!e.connecte(t + Duration::from_secs(4)));
    }

    #[test]
    fn un_service_de_car_passe_en_car() {
        let mut e = Etat::default();
        let t = Instant::now();
        e.recevoir(br#"{"type":"state","speed":10,"busJob":{"a":1}}"#, t);
        let s = e.snapshot(&reglages(), t);
        assert_eq!(s["vehicleType"], "car");
        assert_eq!(s["thresholds"]["limit"], 100);
    }

    #[test]
    fn message_illisible_ou_shutdown() {
        let mut e = Etat::default();
        let t = Instant::now();
        e.recevoir(b"pas du json", t);
        assert!(!e.connecte(t));
        e.recevoir(br#"{"type":"state","speed":1}"#, t);
        e.recevoir(br#"{"type":"shutdown"}"#, t);
        assert!(e.snapshot(&reglages(), t)["live"].is_null());
    }

    #[test]
    fn reception_udp_reelle() {
        let t = Telemetrie::demarrer_sur(47_399);
        let envoi = UdpSocket::bind("127.0.0.1:0").unwrap();
        envoi.send_to(br#"{"type":"state","speed":12}"#, "127.0.0.1:47399").unwrap();
        let mut ok = false;
        for _ in 0..50 {
            if t.snapshot(&reglages())["connected"] == true { ok = true; break; }
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(ok, "le message UDP doit être reçu");
        assert!(t.frais());
    }
}
