//! Protocole IPC local de Discord (celui qu'utilise `discord-rpc`), écrit ici pour maîtriser les délais.
//! Trame = opération (u32 little-endian) + longueur (u32 little-endian) + JSON.
//! Windows : tube nommé `\\.\pipe\discord-ipc-N` ; ailleurs : socket Unix `discord-ipc-N` (N = 0 à 9).
//! Chaque lecture a une échéance : on n'attend jamais Discord plus de quelques secondes.
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::time::{Duration, Instant};

pub const OP_HANDSHAKE: u32 = 0;
pub const OP_FRAME: u32 = 1;
pub const OP_CLOSE: u32 = 2;
pub const OP_PING: u32 = 3;
pub const OP_PONG: u32 = 4;
const TAILLE_MAX: usize = 64 * 1024;

#[derive(Debug, Clone, PartialEq)]
pub enum ErreurIpc {
    /// Aucun Discord à l'écoute sur ce PC.
    Absent,
    /// Discord n'a pas répondu à temps.
    Delai,
    /// Discord a fermé la connexion (ex. code 4000 « Invalid Client ID »).
    Ferme(String),
    /// Discord a refusé la commande.
    Refus(String),
    /// Autre erreur de lecture / écriture (Discord quitté…).
    Io(String),
}

enum Flux {
    #[cfg(unix)]
    Unix(std::os::unix::net::UnixStream),
    #[cfg(windows)]
    Tube(std::fs::File),
}

/// Une connexion ouverte avec l'application Discord.
pub struct Connexion {
    flux: Flux,
    nonce: u64,
}

fn io(e: std::io::Error) -> ErreurIpc {
    match e.kind() {
        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut => ErreurIpc::Delai,
        _ => ErreurIpc::Io(e.to_string()),
    }
}

/// Dossiers où Discord (paquet normal, Flatpak, Snap) dépose ses sockets.
#[cfg(unix)]
fn chemins_unix() -> Vec<std::path::PathBuf> {
    let mut bases: Vec<String> = ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"]
        .iter()
        .filter_map(|v| std::env::var(v).ok().filter(|s| !s.is_empty()))
        .collect();
    bases.push("/tmp".into());
    let mut chemins = vec![];
    for base in bases {
        for sous in ["", "app/com.discordapp.Discord", "snap.discord", ".flatpak/com.discordapp.Discord/xdg-run"] {
            for n in 0..10 {
                chemins.push(std::path::Path::new(&base).join(sous).join(format!("discord-ipc-{n}")));
            }
        }
    }
    chemins
}

impl Connexion {
    /// Ouvre le premier canal Discord disponible (ne bloque pas : rien n'écoute → `Absent` tout de suite).
    pub fn ouvrir() -> Result<Self, ErreurIpc> {
        #[cfg(unix)]
        for c in chemins_unix() {
            if let Ok(s) = std::os::unix::net::UnixStream::connect(&c) {
                return Ok(Self::depuis_unix(s));
            }
        }
        #[cfg(windows)]
        for n in 0..10 {
            let nom = format!(r"\\.\pipe\discord-ipc-{n}");
            if let Ok(f) = std::fs::OpenOptions::new().read(true).write(true).open(&nom) {
                return Ok(Connexion { flux: Flux::Tube(f), nonce: 0 });
            }
        }
        Err(ErreurIpc::Absent)
    }

    #[cfg(unix)]
    pub(crate) fn depuis_unix(s: std::os::unix::net::UnixStream) -> Self {
        let _ = s.set_write_timeout(Some(Duration::from_secs(3)));
        Connexion { flux: Flux::Unix(s), nonce: 0 }
    }

    /// Lit exactement `tampon.len()` octets avant l'échéance.
    fn lire_exact(&mut self, tampon: &mut [u8], echeance: Instant) -> Result<(), ErreurIpc> {
        match &mut self.flux {
            #[cfg(unix)]
            Flux::Unix(s) => {
                let reste = echeance.saturating_duration_since(Instant::now());
                if reste.is_zero() {
                    return Err(ErreurIpc::Delai);
                }
                s.set_read_timeout(Some(reste)).map_err(io)?;
                s.read_exact(tampon).map_err(io)
            }
            #[cfg(windows)]
            Flux::Tube(f) => {
                // Un tube ouvert en mode simple n'a pas de délai de lecture : on attend que les octets
                // soient là (PeekNamedPipe) avant de lire, pour ne jamais bloquer au-delà de l'échéance.
                use std::os::windows::io::AsRawHandle;
                use windows_sys::Win32::System::Pipes::PeekNamedPipe;
                let mut lus = 0;
                while lus < tampon.len() {
                    let mut dispo: u32 = 0;
                    // SÛRETÉ : poignée valide tant que `f` vit ; on ne demande que le nombre d'octets disponibles.
                    let ok = unsafe {
                        PeekNamedPipe(f.as_raw_handle() as _, std::ptr::null_mut(), 0, std::ptr::null_mut(), &mut dispo, std::ptr::null_mut())
                    };
                    if ok == 0 {
                        return Err(ErreurIpc::Io("Discord a fermé la connexion.".into()));
                    }
                    if dispo == 0 {
                        if Instant::now() >= echeance {
                            return Err(ErreurIpc::Delai);
                        }
                        std::thread::sleep(Duration::from_millis(15));
                        continue;
                    }
                    let n = (tampon.len() - lus).min(dispo as usize);
                    f.read_exact(&mut tampon[lus..lus + n]).map_err(io)?;
                    lus += n;
                }
                Ok(())
            }
        }
    }

    fn ecrire(&mut self, octets: &[u8]) -> Result<(), ErreurIpc> {
        match &mut self.flux {
            #[cfg(unix)]
            Flux::Unix(s) => s.write_all(octets).map_err(io),
            #[cfg(windows)]
            Flux::Tube(f) => f.write_all(octets).map_err(io),
        }
    }

    /// Envoie une trame.
    pub fn envoyer(&mut self, op: u32, donnees: &Value) -> Result<(), ErreurIpc> {
        self.ecrire(&encoder(op, donnees))
    }

    /// Reçoit une trame (répond tout seul aux PING de Discord).
    pub fn recevoir(&mut self, echeance: Instant) -> Result<(u32, Value), ErreurIpc> {
        loop {
            let mut entete = [0u8; 8];
            self.lire_exact(&mut entete, echeance)?;
            let op = u32::from_le_bytes(entete[..4].try_into().unwrap_or_default());
            let longueur = u32::from_le_bytes(entete[4..].try_into().unwrap_or_default()) as usize;
            if longueur > TAILLE_MAX {
                return Err(ErreurIpc::Io("Trame Discord trop longue.".into()));
            }
            let mut corps = vec![0u8; longueur];
            self.lire_exact(&mut corps, echeance)?;
            let v: Value = serde_json::from_slice(&corps).map_err(|_| ErreurIpc::Io("Réponse Discord illisible.".into()))?;
            match op {
                OP_PING => self.envoyer(OP_PONG, &v)?,
                OP_CLOSE => return Err(ErreurIpc::Ferme(texte_erreur(&v))),
                _ => return Ok((op, v)),
            }
        }
    }

    /// Poignée de main : `{v: 1, client_id}` puis attente de l'évènement READY.
    pub fn poignee_de_main(&mut self, client_id: &str, delai: Duration) -> Result<(), ErreurIpc> {
        self.envoyer(OP_HANDSHAKE, &json!({ "v": 1, "client_id": client_id }))?;
        let echeance = Instant::now() + delai;
        loop {
            let (_, v) = self.recevoir(echeance)?;
            if v["evt"] == "READY" {
                return Ok(());
            }
            if v["evt"] == "ERROR" {
                return Err(ErreurIpc::Refus(texte_erreur(&v["data"])));
            }
        }
    }

    /// SET_ACTIVITY : `Some(activité)` l'affiche, `None` l'efface. Attend la réponse de même `nonce`.
    pub fn definir_activite(&mut self, activite: Option<&Value>, delai: Duration) -> Result<(), ErreurIpc> {
        self.nonce += 1;
        let nonce = format!("tch-{}-{}", std::process::id(), self.nonce);
        let mut args = json!({ "pid": std::process::id() });
        if let Some(a) = activite {
            args["activity"] = a.clone();
        }
        self.envoyer(OP_FRAME, &json!({ "cmd": "SET_ACTIVITY", "args": args, "nonce": nonce }))?;
        let echeance = Instant::now() + delai;
        loop {
            let (_, v) = self.recevoir(echeance)?;
            if v["nonce"] == nonce.as_str() {
                return if v["evt"] == "ERROR" { Err(ErreurIpc::Refus(texte_erreur(&v["data"]))) } else { Ok(()) };
            }
        }
    }
}

/// Trame binaire : op (LE) + longueur (LE) + JSON.
pub fn encoder(op: u32, donnees: &Value) -> Vec<u8> {
    let corps = donnees.to_string().into_bytes();
    let mut t = Vec::with_capacity(8 + corps.len());
    t.extend_from_slice(&op.to_le_bytes());
    t.extend_from_slice(&(corps.len() as u32).to_le_bytes());
    t.extend_from_slice(&corps);
    t
}

fn texte_erreur(v: &Value) -> String {
    v["message"].as_str().map(str::to_string).unwrap_or_else(|| format!("code {}", v["code"]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trame_little_endian() {
        let t = encoder(OP_FRAME, &json!({"a": 1}));
        assert_eq!(&t[..8], &[1, 0, 0, 0, 7, 0, 0, 0]);
        assert_eq!(&t[8..], br#"{"a":1}"#);
    }

    #[test]
    fn message_d_erreur() {
        assert_eq!(texte_erreur(&json!({"code": 4000, "message": "Invalid Client ID"})), "Invalid Client ID");
        assert_eq!(texte_erreur(&json!({"code": 4000})), "code 4000");
    }

    #[cfg(unix)]
    #[test]
    fn poignee_de_main_et_activite() {
        let (mut c, recus) = crate::faux::lancer(|op, v| {
            let mut r = vec![];
            if op == OP_FRAME { r.push((OP_PING, json!({"x": 1}))); } // Discord peut glisser un PING
            r.extend(crate::faux::normal(op, v));
            r
        });
        c.poignee_de_main("123456789012345678", Duration::from_secs(2)).unwrap();
        c.definir_activite(Some(&json!({"details": "ETS2"})), Duration::from_secs(2)).unwrap();
        c.definir_activite(None, Duration::from_secs(2)).unwrap();
        let r = recus.lock().unwrap().clone();
        assert_eq!(r[0], (OP_HANDSHAKE, json!({"v": 1, "client_id": "123456789012345678"})));
        assert_eq!(r[1].1["args"]["activity"], json!({"details": "ETS2"}));
        assert_eq!(r[2].0, OP_PONG);
        assert!(r[3].1["args"].get("activity").is_none());
    }

    #[cfg(unix)]
    #[test]
    fn refus_fermeture_et_delai() {
        let (mut c, _) = crate::faux::lancer(|_, _| vec![(OP_CLOSE, json!({"code": 4000, "message": "Invalid Client ID"}))]);
        assert_eq!(c.poignee_de_main("1", Duration::from_secs(2)), Err(ErreurIpc::Ferme("Invalid Client ID".into())));

        let (mut c, _) = crate::faux::lancer(|op, v| match op {
            OP_HANDSHAKE => crate::faux::normal(op, v),
            _ => vec![(OP_FRAME, json!({"evt": "ERROR", "nonce": v["nonce"], "data": {"code": 4002, "message": "child \"activity\" fails"}}))],
        });
        c.poignee_de_main("1", Duration::from_secs(2)).unwrap();
        assert!(matches!(c.definir_activite(Some(&json!({})), Duration::from_secs(2)), Err(ErreurIpc::Refus(_))));

        let (mut c, _) = crate::faux::lancer(|_, _| vec![]); // Discord muet
        let debut = Instant::now();
        assert_eq!(c.poignee_de_main("1", Duration::from_millis(200)), Err(ErreurIpc::Delai));
        assert!(debut.elapsed() < Duration::from_secs(1));
    }
}
