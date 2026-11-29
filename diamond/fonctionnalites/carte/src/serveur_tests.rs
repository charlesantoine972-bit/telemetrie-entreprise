//! Tests du serveur de carte et de gpl/relais.cjs avec un faux server.js (canal de messages de Node).
use super::*;
use crate::essais::{depot, dossier, node};

/// Faux server.js : écrit son pid, répond `ready`, renvoie chaque message reçu (`echo`), quitte sur `quitter`.
const FAUX: &str = r#"
const fs = require('fs'), path = require('path');
fs.writeFileSync(path.join(process.argv[2], 'pid.txt'), String(process.pid));
const mode = fs.readFileSync(path.join(process.argv[2], 'mode.txt'), 'utf8').trim();
const url = mode === 'mauvaise' ? 'http://192.168.0.2:80/x/' : 'http://127.0.0.1:4321/' + 'ab'.repeat(24) + '/';
if (mode !== 'muet') process.send({ type: 'ready', port: 4321, token: 'x', url });
process.on('message', (m) => { if (m.type === 'quitter') process.exit(3); process.send({ type: 'echo', m }); });
setInterval(() => {}, 1000);
"#;

fn preparer(mode: &str) -> (PathBuf, PathBuf) {
    let d = dossier("serveur");
    let tch_map = d.join("tch-map");
    std::fs::create_dir_all(&tch_map).unwrap();
    std::fs::write(tch_map.join("server.js"), FAUX).unwrap();
    let donnees = d.join("TCH Map");
    std::fs::create_dir_all(&donnees).unwrap();
    std::fs::write(donnees.join("mode.txt"), mode).unwrap();
    (tch_map, donnees)
}

fn relais() -> PathBuf { depot().join("diamond/gpl/relais.cjs") }

/// Le programme `pid` tourne-t-il encore ? (sysinfo : marche aussi sous Windows, où la CI lance les tests)
fn vivant(pid: &str) -> bool {
    use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};
    let Ok(n) = pid.trim().parse::<usize>() else { return false };
    let mut s = System::new();
    s.refresh_processes_specifics(ProcessesToUpdate::Some(&[Pid::from(n)]), true, ProcessRefreshKind::nothing());
    s.process(Pid::from(n)).is_some_and(|p| !matches!(p.status(), sysinfo::ProcessStatus::Zombie | sysinfo::ProcessStatus::Dead))
}

fn attendre(f: impl Fn() -> bool) -> bool {
    let fin = Instant::now() + Duration::from_secs(5);
    while Instant::now() < fin { if f() { return true; } std::thread::sleep(Duration::from_millis(20)); }
    false
}

#[test]
fn adresse() {
    assert!(adresse_valide(&format!("http://127.0.0.1:5000/{}/", "0a".repeat(24))));
    assert!(!adresse_valide(&format!("http://127.0.0.1:5000/{}/", "0A".repeat(24))));
    assert!(!adresse_valide(&format!("http://localhost:5000/{}/", "0a".repeat(24))));
    assert!(!adresse_valide(&format!("http://127.0.0.1:5000/{}", "0a".repeat(24))));
    assert!(!adresse_valide(""));
}

#[test]
fn demarrage_messages_et_arret() {
    let (tch_map, donnees) = preparer("ok");
    let s = Arc::new(ServeurCarte::new(tch_map, relais(), node(), donnees.clone()));
    let recus = Arc::new(Mutex::new(Vec::new()));
    let r = recus.clone();
    s.quand_message(move |m| r.lock().unwrap().push(m));
    s.envoyer(&json!({ "type": "state" })); // pas encore lancé : sans effet
    // Deux démarrages en même temps → un seul serveur
    let (a, b) = (s.clone(), s.clone());
    let villes = json!({ "ets2": [["paris", "Paris", 1, 2]], "ats": [] });
    let v2 = villes.clone();
    let f1 = std::thread::spawn(move || a.demarrer(villes));
    let f2 = std::thread::spawn(move || b.demarrer(v2));
    let (u1, u2) = (f1.join().unwrap().unwrap(), f2.join().unwrap().unwrap());
    assert_eq!(u1, u2);
    assert_eq!(u1, format!("http://127.0.0.1:4321/{}/", "ab".repeat(24)));
    assert_eq!(s.adresse().as_deref(), Some(u1.as_str()));
    s.envoyer(&json!({ "type": "state", "x": 1.5, "nom": "Café « ok »" }));
    assert!(attendre(|| recus.lock().unwrap().len() >= 2), "{:?}", recus.lock().unwrap());
    let l = recus.lock().unwrap().clone();
    assert_eq!(l[0]["m"]["type"], "cities");
    assert_eq!(l[0]["m"]["ets2"][0][1], "Paris");
    assert_eq!(l[1]["m"], json!({ "type": "state", "x": 1.5, "nom": "Café « ok »" }));
    let pid = std::fs::read_to_string(donnees.join("pid.txt")).unwrap();
    assert!(vivant(&pid));
    s.arreter();
    assert!(attendre(|| !vivant(&pid)), "server.js arrêté avec le relais");
    assert!(s.adresse().is_none());
    s.arreter();
}

#[test]
fn programme_arrete_tout_seul() {
    let (tch_map, donnees) = preparer("ok");
    let s = ServeurCarte::new(tch_map, relais(), node(), donnees);
    s.demarrer(json!({})).unwrap();
    s.envoyer(&json!({ "type": "quitter" }));
    assert!(attendre(|| s.adresse().is_none()), "le serveur arrêté est oublié");
    assert!(s.demarrer(json!({})).is_ok(), "et peut être relancé");
}

#[test]
fn erreurs_de_demarrage() {
    let (tch_map, donnees) = preparer("mauvaise");
    let s = ServeurCarte::new(tch_map.clone(), relais(), node(), donnees.clone());
    assert_eq!(s.demarrer(json!({})).unwrap_err(), "Adresse de carte invalide.");
    let pid = std::fs::read_to_string(donnees.join("pid.txt")).unwrap();
    assert!(attendre(|| !vivant(&pid)));
    std::fs::write(donnees.join("mode.txt"), "muet").unwrap();
    let mut s = ServeurCarte::new(tch_map.clone(), relais(), node(), donnees.clone());
    s.delai = Duration::from_millis(800);
    assert_eq!(s.demarrer(json!({})).unwrap_err(), "La carte ne répond pas.");
    let s = ServeurCarte::new(tch_map.join("absent"), relais(), node(), donnees.clone());
    let e = s.demarrer(json!({})).unwrap_err();
    assert!(e.starts_with("La carte ne répond pas."), "server.js absent : le relais s'arrête aussitôt");
    assert!(e.contains("Cannot find module"), "la raison donnée par Node est remontée : {e}");
    let s = ServeurCarte::new(tch_map, relais(), "/nulle/part/node".into(), donnees);
    assert!(s.demarrer(json!({})).unwrap_err().starts_with("Impossible de lancer la carte : node introuvable"));
}

/// Le relais seul : même code de sortie que le programme ; entrée fermée → programme arrêté.
#[test]
fn relais_seul() {
    let (tch_map, donnees) = preparer("ok");
    let mut c = std::process::Command::new(node());
    c.arg(relais()).arg(tch_map.join("server.js")).arg(&donnees).stdin(Stdio::piped()).stdout(Stdio::piped());
    let mut p = c.spawn().unwrap();
    let mut entree = p.stdin.take().unwrap();
    let mut sortie = BufReader::new(p.stdout.take().unwrap());
    let mut l = String::new();
    sortie.read_line(&mut l).unwrap();
    assert!(l.starts_with("@TCH {\"type\":\"ready\""), "{l}");
    writeln!(entree, "pas du json\n\n{{\"type\":\"x\"}}").unwrap();
    l.clear();
    sortie.read_line(&mut l).unwrap();
    assert_eq!(l, "@TCH {\"type\":\"echo\",\"m\":{\"type\":\"x\"}}\n", "ligne invalide ignorée");
    writeln!(entree, "{{\"type\":\"quitter\"}}").unwrap();
    assert_eq!(p.wait().unwrap().code(), Some(3));
    // Entrée fermée
    let mut p = std::process::Command::new(node()).arg(relais()).arg(tch_map.join("server.js")).arg(&donnees)
        .stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let mut sortie = BufReader::new(p.stdout.take().unwrap());
    l.clear();
    sortie.read_line(&mut l).unwrap();
    let pid = std::fs::read_to_string(donnees.join("pid.txt")).unwrap();
    drop(p.stdin.take());
    assert!(p.wait().unwrap().code().is_some());
    assert!(attendre(|| !vivant(&pid)));
    // Sans argument
    let o = std::process::Command::new(node()).arg(relais()).output().unwrap();
    assert_eq!(o.status.code(), Some(2));
}

/// Avec le vrai tch-map/server.js : page servie, villes reçues par le flux d'événements.
#[test]
#[ignore]
fn vrai_serveur_tch_map() {
    use std::io::Read;
    let d = dossier("vrai-serveur");
    let s = ServeurCarte::new(depot().join("tch-map"), relais(), node(), d.clone());
    let url = s.demarrer(json!({ "ets2": [["paris", "Paris", 1, 2]], "ats": [] })).unwrap();
    let (hote, chemin) = url.trim_start_matches("http://").split_once('/').unwrap();
    let get = |p: &str| -> String {
        let mut t = std::net::TcpStream::connect(hote).unwrap();
        t.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        write!(t, "GET /{p} HTTP/1.1\r\nHost: {hote}\r\nConnection: close\r\n\r\n").unwrap();
        let mut r = Vec::new();
        let _ = t.read_to_end(&mut r);
        String::from_utf8_lossy(&r).into_owned()
    };
    assert!(get(chemin).starts_with("HTTP/1.1 200"));
    assert!(get("mauvais-jeton/").starts_with("HTTP/1.1 404"));
    s.envoyer(&json!({ "type": "theme", "bg": "#000000" }));
    std::thread::sleep(Duration::from_millis(200));
    let ev = get(&format!("{chemin}events"));
    assert!(ev.contains("event: cities") && ev.contains("Paris") && ev.contains("event: theme"), "{ev}");
    s.arreter();
}
