//! Faux Discord pour les tests : l'autre bout d'une paire de sockets Unix (fichier compilé seulement en test).
use crate::ipc::*;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::sync::{Arc, Mutex};

pub type Recus = Arc<Mutex<Vec<(u32, Value)>>>;

/// Comportement normal : READY à la poignée de main, réponse vide de même nonce aux commandes.
pub fn normal(op: u32, v: &Value) -> Vec<(u32, Value)> {
    match op {
        OP_HANDSHAKE => vec![(OP_FRAME, json!({"cmd": "DISPATCH", "evt": "READY", "data": {"v": 1}}))],
        _ => vec![(OP_FRAME, json!({"cmd": v["cmd"], "evt": null, "nonce": v["nonce"], "data": {}}))],
    }
}

/// Lance le faux Discord ; `repondre` donne les trames à renvoyer pour chaque trame reçue.
pub fn lancer(repondre: impl Fn(u32, &Value) -> Vec<(u32, Value)> + Send + 'static) -> (Connexion, Recus) {
    let (a, mut b) = UnixStream::pair().unwrap();
    let recus: Recus = Arc::default();
    let r = recus.clone();
    std::thread::spawn(move || loop {
        let mut e = [0u8; 8];
        if b.read_exact(&mut e).is_err() { return; }
        let mut c = vec![0u8; u32::from_le_bytes(e[4..].try_into().unwrap()) as usize];
        if b.read_exact(&mut c).is_err() { return; }
        let op = u32::from_le_bytes(e[..4].try_into().unwrap());
        let v: Value = serde_json::from_slice(&c).unwrap();
        r.lock().unwrap().push((op, v.clone()));
        for (op2, v2) in repondre(op, &v) {
            if b.write_all(&encoder(op2, &v2)).is_err() { return; }
        }
    });
    (Connexion::depuis_unix(a), recus)
}
