//! Tests de la préparation avec un faux extraire.cjs (petit script Node écrit dans un dossier temporaire).
//! Son comportement dépend du fichier `mode.txt` du faux dossier du jeu.
use crate::essais::{dossier, node};
use crate::jeu::{CarteJeu, Progression};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const FAUX: &str = r#"
const fs = require('fs'), path = require('path');
const [jeu, out] = process.argv.slice(2);
const mode = fs.readFileSync(path.join(jeu, 'mode.txt'), 'utf8').trim();
const simple = process.env.TCH_OUVRIERS === '0';
const dire = (o) => process.stdout.write('@TCH ' + JSON.stringify(o) + '\n');
const reussir = () => {
  dire({ etape: 'lecture', s: 0, mo: 50, fait: 1, total: 2 });
  dire({ etape: 'conversion', s: 1, version: '1.53.2' });
  process.stderr.write('note sur la sortie d erreur\n');
  fs.writeFileSync(path.join(out, 'info.json'), JSON.stringify({ format: __FORMAT__, version: '1.53.2', date: 'd', villes: 12,
    empreinte: [], env: [process.env.TCH_LANGUE, process.env.TCH_RESSOURCES, process.env.TCH_FOND, process.env.TCH_OUVRIERS || null],
    execArgv: process.execArgv }));
  dire({ etape: 'tuiles', s: 2 });
  dire({ etape: 'fini', s: 2, tuiles: 5 });
  process.exit(0);
};
if (mode === 'ok' || (simple && mode !== 'erreur')) reussir();
else if (mode === 'ouvrier') { dire({ etape: 'erreur', message: 'Un ouvrier s est arrêté' }); process.exit(1); }
else if (mode === 'erreur') { dire({ etape: 'erreur', message: 'Fichier abîmé.' }); process.exit(1); }
else { dire({ etape: 'lecture', s: 0 }); setInterval(() => {}, 1000); }   // bloqué ou lent
"#;

struct Banc { racine: PathBuf, donnees: PathBuf, jeu: PathBuf, carte: CarteJeu, recus: Arc<Mutex<Vec<Value>>>, finis: Arc<Mutex<Vec<(String, String)>>> }

fn banc(mode: &str, garde: Duration) -> Banc {
    let racine = dossier("extraction");
    let tch_map = racine.join("tch-map");
    std::fs::create_dir_all(tch_map.join("extraction")).unwrap();
    std::fs::write(tch_map.join("extraction/extraire.cjs"), FAUX.replace("__FORMAT__", &crate::CARTE_FORMAT.to_string())).unwrap();
    let jeu = racine.join("jeu avec espace");
    std::fs::create_dir_all(&jeu).unwrap();
    std::fs::write(jeu.join("mode.txt"), mode).unwrap();
    let donnees = racine.join("TCH Map");
    let carte = CarteJeu::avec_delais(donnees.clone(), tch_map, node(), garde);
    let finis = Arc::new(Mutex::new(Vec::new()));
    let f = finis.clone();
    carte.quand_fini(move |g, rev| f.lock().unwrap().push((g.to_string(), rev.to_string())));
    Banc { racine, donnees, jeu, carte, recus: Arc::new(Mutex::new(Vec::new())), finis }
}

fn progression(b: &Banc) -> Progression { let r = b.recus.clone(); Arc::new(move |m| r.lock().unwrap().push(m)) }

/// Attend le message final (`fini` ou `erreur`) : comme en JS, la ligne `@TCH {"etape": "fini"}` est d'abord
/// relayée telle quelle (avec `auto`), puis vient le message final (sans `auto`).
fn attendre_fin(b: &Banc) -> Value {
    let debut = Instant::now();
    loop {
        if let Some(m) = b.recus.lock().unwrap().iter().find(|m| (m["etape"] == "fini" || m["etape"] == "erreur") && m.get("auto").is_none()) { return m.clone(); }
        assert!(debut.elapsed() < Duration::from_secs(30), "pas de fin : {:?}", b.recus.lock().unwrap());
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn lire(p: &Path) -> String { std::fs::read_to_string(p).unwrap_or_default() }

#[test]
fn preparation_reussie() {
    let b = banc("ok", Duration::from_secs(60));
    assert_eq!(b.carte.lancer("ats", None, false, false, progression(&b)), json!({ "ok": false, "error": "Jeu introuvable : indique son dossier dans Paramètres → Jeu." }));
    assert_eq!(b.carte.lancer("ats", Some(&b.jeu), true, true, progression(&b)), json!({ "ok": true }));
    assert!(b.carte.en_cours());
    assert_eq!(b.carte.lancer("ets2", Some(&b.jeu), false, false, progression(&b))["error"], "Une préparation de carte est déjà en cours.");
    assert_eq!(b.carte.statut("ats", Some(&b.jeu))["etat"], "en-cours");
    let fin = attendre_fin(&b);
    assert!(!b.carte.en_cours());
    assert_eq!(fin["game"], "ats");
    assert_eq!(fin["etat"], "a-jour");
    assert_eq!(fin["villes"], 12);
    let recus = b.recus.lock().unwrap().clone();
    assert_eq!(recus[0], json!({ "game": "ats", "etape": "lecture", "s": 0, "mo": 50, "fait": 1, "total": 2, "auto": true }));
    assert_eq!(recus[2], json!({ "game": "ats", "etape": "tuiles", "s": 2, "auto": true, "version": "1.53.2" }), "la version reste");
    let rev = lire(&b.donnees.join("ats/courant.txt"));
    assert_eq!(b.finis.lock().unwrap().as_slice(), [("ats".to_string(), rev.clone())]);
    let info: Value = serde_json::from_str(&lire(&b.donnees.join("ats").join(&rev).join("info.json"))).unwrap();
    assert_eq!(info["env"][0], "fr_fr");
    assert!(info["env"][1].as_str().unwrap().ends_with("extraction"));
    assert!(info["env"][2].as_str().unwrap().ends_with("terres.geojson"));
    assert!(info["env"][3].as_str().unwrap().parse::<u32>().unwrap() >= 1, "jeu en cours : nombre d'ouvriers limité");
    assert_eq!(info["execArgv"], json!(["--max-old-space-size=4096"]));
    let j = lire(&b.donnees.join("ats/journal.txt"));
    assert!(j.contains("jeu avec espace") && j.contains("cœurs") && j.contains(", jeu en cours"), "{j}");
    assert!(j.contains("note sur la sortie d erreur") && j.contains("Fin (code 0)"), "{j}");
    // Une seconde préparation remplace la première, l'ancienne est effacée
    b.recus.lock().unwrap().clear();
    std::thread::sleep(Duration::from_millis(5));
    assert_eq!(b.carte.lancer("ats", Some(&b.jeu), false, false, progression(&b)), json!({ "ok": true }));
    attendre_fin(&b);
    let rev2 = lire(&b.donnees.join("ats/courant.txt"));
    assert_ne!(rev, rev2);
    assert!(!b.donnees.join("ats").join(&rev).exists());
    let _ = std::fs::remove_dir_all(&b.racine);
}

#[test]
fn erreur_d_ouvrier_puis_mode_simple() {
    let b = banc("ouvrier", Duration::from_secs(60));
    b.carte.lancer("ets2", Some(&b.jeu), false, false, progression(&b));
    let fin = attendre_fin(&b);
    assert_eq!(fin["etape"], "fini", "{:?}", b.recus.lock().unwrap());
    let recus = b.recus.lock().unwrap().clone();
    assert!(recus.iter().any(|m| m["message"] == "Nouvel essai en mode simple…"));
    let j = lire(&b.donnees.join("ets2/journal.txt"));
    assert!(j.contains(", mode simple"), "journal de la dernière tentative : {j}");
    assert_eq!(std::fs::read_dir(b.donnees.join("ets2")).unwrap().count(), 3, "courant.txt, journal.txt, la carte");
}

#[test]
fn erreur_sans_nouvel_essai() {
    let b = banc("erreur", Duration::from_secs(60));
    b.carte.lancer("ets2", Some(&b.jeu), false, false, progression(&b));
    let fin = attendre_fin(&b);
    assert_eq!(fin["etape"], "erreur");
    let msg = fin["message"].as_str().unwrap();
    assert!(msg.starts_with("Fichier abîmé. Détails : ") && msg.ends_with("journal.txt"), "{msg}");
    assert!(!b.recus.lock().unwrap().iter().any(|m| m["message"] == "Nouvel essai en mode simple…"));
    assert!(!b.donnees.join("ets2/courant.txt").exists());
    assert_eq!(std::fs::read_dir(b.donnees.join("ets2")).unwrap().count(), 1, "le dossier raté est effacé");
    assert!(b.finis.lock().unwrap().is_empty());
}

#[test]
fn bloquee_puis_mode_simple() {
    let b = banc("bloque", Duration::from_millis(600));
    b.carte.lancer("ets2", Some(&b.jeu), false, false, progression(&b));
    let fin = attendre_fin(&b);
    assert_eq!(fin["etape"], "fini", "{:?}", b.recus.lock().unwrap());
    // Le journal ne garde que la dernière tentative ; la première a bien été arrêtée
    assert!(lire(&b.donnees.join("ets2/journal.txt")).contains("mode simple"));
}

#[test]
fn annulation() {
    let b = banc("lent", Duration::from_secs(60));
    b.carte.lancer("ats", Some(&b.jeu), false, false, progression(&b));
    let debut = Instant::now();
    while b.recus.lock().unwrap().is_empty() && debut.elapsed() < Duration::from_secs(10) { std::thread::sleep(Duration::from_millis(20)); }
    b.carte.annuler();
    let fin = attendre_fin(&b);
    assert_eq!(fin["etape"], "erreur");
    assert!(fin["message"].as_str().unwrap().starts_with("La préparation s'est arrêtée (code "), "{fin}");
    assert!(!b.recus.lock().unwrap().iter().any(|m| m["message"] == "Nouvel essai en mode simple…"), "pas de nouvel essai");
    assert!(!b.carte.en_cours());
    assert!(lire(&b.donnees.join("ats/journal.txt")).contains("Fin (code"));
}

#[test]
fn node_introuvable() {
    let mut b = banc("ok", Duration::from_secs(60));
    b.carte = CarteJeu::new(b.donnees.clone(), b.racine.join("tch-map"), b.racine.join("pas-de-node"));
    assert_eq!(b.carte.lancer("ats", Some(&b.jeu), false, false, progression(&b))["error"], "Impossible de lancer la préparation de la carte.");
    assert!(!b.carte.en_cours());
    assert_eq!(std::fs::read_dir(b.donnees.join("ats")).unwrap().filter(|e| e.as_ref().unwrap().path().is_dir()).count(), 0);
}
