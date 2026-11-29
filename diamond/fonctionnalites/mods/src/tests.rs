//! Tests avec un faux analyse.js (petit script Node écrit dans un dossier temporaire) et de faux profils.
use super::*;
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

/// `EN_COURS` est commun à tout le programme de test : les analyses passent une par une.
static UNE_A_LA_FOIS: Mutex<()> = Mutex::new(());

const FAUX: &str = r#"
const fs = require('fs'), path = require('path');
const mode = fs.readFileSync(path.join(__dirname, 'mode.txt'), 'utf8').trim();
const dem = JSON.parse(fs.readFileSync(process.argv[2], 'utf8'));
const sauvegardes = dem.profils.filter(p => p.sauvegarde).map(p => fs.readFileSync(p.sauvegarde, 'utf8'));
fs.writeFileSync(path.join(__dirname, 'vu.json'), JSON.stringify({ dem, fichier: process.argv[2], sauvegardes }));
const dire = (o) => process.stdout.write('@TCH ' + JSON.stringify(o) + '\r\n');
dire({ etape: 'inventaire' });
process.stdout.write('bruit\n');
if (mode === 'erreur') { dire({ etape: 'erreur', message: 'Demande illisible.' }); process.exit(1); }
if (mode === 'muet') process.exit(0);
if (mode === 'lent') setTimeout(() => dire({ etape: 'fini', rapport: { mods: [] } }), 1500);
else dire({ etape: 'fini', rapport: { jeu: dem.jeu, mods: [{ cle: 'promods', statut: 'vert' }], manquants: [], besoins: [] } });
"#;

fn node() -> PathBuf {
    if let Ok(n) = std::env::var("TCH_NODE") { return n.into(); }
    let p = PathBuf::from("/opt/node22/bin/node");
    if p.exists() { p } else { "node".into() }
}

fn dossier(nom: &str) -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let d = std::env::temp_dir().join(format!("tch-mods-test-{}-{nom}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Faux profil ETS2 : profile.sii en clair (mods actifs), une sauvegarde automatique ; `age` en secondes.
fn profil(docs: &Path, nom: &str, mods: &[&str], age: u64) {
    let dir = docs.join("Euro Truck Simulator 2/profiles").join(nom.bytes().map(|b| format!("{b:02X}")).collect::<String>());
    std::fs::create_dir_all(dir.join("save/autosave")).unwrap();
    let actifs: String = mods.iter().enumerate().map(|(i, m)| format!(" active_mods[{i}]: \"{m}|Nom de {m}\"\n")).collect();
    std::fs::write(dir.join("profile.sii"), format!("SiiNunit\n{{\nuser_profile : _nameless.1 {{\n profile_name: {nom}\n active_mods: {}\n{actifs}}}\n}}\n", mods.len())).unwrap();
    std::fs::write(dir.join("save/autosave/game.sii"), format!("SiiNunit\n{{\n// sauvegarde de {nom}\n}}\n")).unwrap();
    let t = SystemTime::now() - Duration::from_secs(age);
    std::fs::File::options().write(true).open(dir.join("profile.sii")).unwrap().set_modified(t).unwrap();
}

struct Banc { docs: PathBuf, tch_mods: PathBuf, atelier: Atelier, jeu: PathBuf }

fn banc(mode: &str) -> Banc {
    let r = dossier("banc");
    let (docs, tch_mods) = (r.join("Documents"), r.join("tch-mods"));
    std::fs::create_dir_all(&tch_mods).unwrap();
    std::fs::write(tch_mods.join("analyse.js"), FAUX).unwrap();
    std::fs::write(tch_mods.join("mode.txt"), mode).unwrap();
    for (i, n) in ["Anna", "Bob", "Chloé", "Dan"].iter().enumerate() { profil(&docs, n, &["promods", "mod_workshop_package.0000000000BC614E"], i as u64 * 100); }
    let jeu = r.join("steamapps/common/Euro Truck Simulator 2");
    std::fs::create_dir_all(&jeu).unwrap();
    let atelier = Atelier::new(docs.clone(), r.join("copies"));
    Banc { docs, tch_mods, atelier, jeu }
}

fn vu(b: &Banc) -> Value { serde_json::from_str(&std::fs::read_to_string(b.tch_mods.join("vu.json")).unwrap()).unwrap() }

#[test]
fn analyse_complete() {
    let _g = UNE_A_LA_FOIS.lock().unwrap_or_else(|e| e.into_inner());
    let b = banc("ok");
    let etapes = Mutex::new(Vec::new());
    let r = analyser("autre", &b.atelier, &b.docs, Some(&b.jeu), &b.tch_mods, &node(), &|m| etapes.lock().unwrap().push(m)).unwrap();
    assert_eq!(r["jeu"], "ets2");
    assert_eq!(r["mods"][0]["cle"], "promods");
    assert_eq!(*etapes.lock().unwrap(), [json!({ "game": "ets2", "etape": "profils" }), json!({ "game": "ets2", "etape": "inventaire" })]);
    let v = vu(&b);
    let dem = &v["dem"];
    assert_eq!(dem["jeu"], "ets2");
    let fin = |k: &str, f: &str| Path::new(dem[k].as_str().unwrap()).ends_with(f);
    assert!(fin("documents", "Documents/Euro Truck Simulator 2"));
    assert!(fin("workshop", "steamapps/workshop/content/227300"));
    assert!(fin("jeuDossier", "common/Euro Truck Simulator 2"));
    let p = dem["profils"].as_array().unwrap();
    let noms: Vec<&str> = p.iter().map(|x| x["nom"].as_str().unwrap()).collect();
    assert_eq!(noms, ["Anna", "Bob", "Chloé", "Dan"], "du plus récent au plus ancien");
    assert_eq!(p[0]["actifs"], json!(["promods", "mod_workshop_package.0000000000BC614E"]));
    assert_eq!(p[0]["sauvegardeNom"], "Sauvegarde automatique");
    assert!(p[2]["sauvegarde"].is_string());
    assert!(p[3].get("sauvegarde").is_none(), "3 profils seulement");
    assert_eq!(v["sauvegardes"][1], "SiiNunit\n{\n// sauvegarde de Bob\n}\n");
    let tmp = Path::new(v["fichier"].as_str().unwrap()).parent().unwrap().to_path_buf();
    assert!(!tmp.exists(), "dossier temporaire effacé");
    // Sans jeu installé, et pour ATS (aucun profil)
    analyser("ats", &b.atelier, &b.docs, None, &b.tch_mods, &node(), &|_| {}).unwrap();
    let v = vu(&b);
    assert_eq!(v["dem"]["jeuDossier"], Value::Null);
    assert_eq!(v["dem"]["workshop"], Value::Null);
    assert_eq!(v["dem"]["profils"], json!([]));
}

#[test]
fn erreurs_de_l_analyse() {
    let _g = UNE_A_LA_FOIS.lock().unwrap_or_else(|e| e.into_inner());
    let b = banc("erreur");
    assert_eq!(analyser("ets2", &b.atelier, &b.docs, None, &b.tch_mods, &node(), &|_| {}).unwrap_err(), "Demande illisible.");
    let tmp = PathBuf::from(vu(&b)["fichier"].as_str().unwrap()).parent().unwrap().to_path_buf();
    assert!(!tmp.exists(), "effacé même en cas d'erreur");
    std::fs::write(b.tch_mods.join("mode.txt"), "muet").unwrap();
    assert_eq!(analyser("ets2", &b.atelier, &b.docs, None, &b.tch_mods, &node(), &|_| {}).unwrap_err(), "L’analyse s’est arrêtée.");
    assert_eq!(analyser("ets2", &b.atelier, &b.docs, None, &b.tch_mods, Path::new("/nulle/part/node"), &|_| {}).unwrap_err(), "Impossible de lancer l’analyse.");
    assert!(!EN_COURS.load(Ordering::SeqCst));
}

#[test]
fn une_seule_analyse_a_la_fois() {
    let _g = UNE_A_LA_FOIS.lock().unwrap_or_else(|e| e.into_inner());
    let b = std::sync::Arc::new(banc("lent"));
    let b2 = b.clone();
    let f = std::thread::spawn(move || analyser("ets2", &b2.atelier, &b2.docs, None, &b2.tch_mods, &node(), &|_| {}));
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(analyser("ets2", &b.atelier, &b.docs, None, &b.tch_mods, &node(), &|_| {}).unwrap_err(), "Une analyse est déjà en cours.");
    assert!(f.join().unwrap().is_ok());
    assert!(analyser("ets2", &b.atelier, &b.docs, None, &b.tch_mods, &node(), &|_| {}).is_ok(), "de nouveau possible");
}

#[test]
fn cible_a_ouvrir() {
    let d = dossier("ouvrir");
    let mods = d.join("American Truck Simulator/mod");
    std::fs::create_dir_all(&mods).unwrap();
    std::fs::write(mods.join("carte.scs"), b"x").unwrap();
    let url = "https://steamcommunity.com/sharedfiles/filedetails/?id=123456";
    assert_eq!(ouvrir_cible(&json!({ "workshopId": "123456" }), &d), Cible::Url(url.into()));
    assert_eq!(ouvrir_cible(&json!({ "workshopId": 123456, "game": "ats" }), &d), Cible::Url(url.into()));
    assert_eq!(ouvrir_cible(&json!({ "workshopId": "12a", "game": "ats" }), &d), Cible::Dossier(mods.clone()));
    assert_eq!(ouvrir_cible(&json!({ "workshopId": "1".repeat(21), "game": "ats" }), &d), Cible::Dossier(mods.clone()));
    assert_eq!(ouvrir_cible(&json!({ "game": "ats", "fichier": "carte.scs" }), &d), Cible::Montrer(mods.join("carte.scs")));
    assert_eq!(ouvrir_cible(&json!({ "game": "ats", "fichier": "C:\\x\\..\\carte.scs" }), &d), Cible::Montrer(mods.join("carte.scs")));
    assert_eq!(ouvrir_cible(&json!({ "game": "ats", "fichier": "../../American Truck Simulator/mod/carte.scs/" }), &d), Cible::Montrer(mods.join("carte.scs")));
    assert_eq!(ouvrir_cible(&json!({ "game": "ats", "fichier": ".." }), &d), Cible::Dossier(mods.clone()));
    assert_eq!(ouvrir_cible(&json!({ "game": "ats", "fichier": "absent.scs" }), &d), Cible::Dossier(mods));
    assert_eq!(ouvrir_cible(&json!(null), &d), Cible::Dossier(d.join("Euro Truck Simulator 2/mod")));
}

/// Avec le vrai tch-mods/analyse.js du dépôt (dossiers vides) : le rapport a la forme attendue.
#[test]
#[ignore]
fn vraie_analyse() {
    let _g = UNE_A_LA_FOIS.lock().unwrap_or_else(|e| e.into_inner());
    let b = banc("ok");
    let depot = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let r = analyser("ets2", &b.atelier, &b.docs, Some(&b.jeu), &depot.join("tch-mods"), &node(), &|_| {}).unwrap();
    assert_eq!(r["jeu"], "ets2");
    assert_eq!(r["manquants"].as_array().unwrap().len(), 8, "2 mods actifs absents × 4 profils : {r}");
}
