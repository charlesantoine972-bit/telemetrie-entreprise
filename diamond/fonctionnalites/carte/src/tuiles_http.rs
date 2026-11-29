//! Ancienne carte : tuile demandée par la page (`tchmap://<jeu>/<z>/<x>/<y>.png`) → dossier TsMap choisi,
//! sinon cache disque, sinon téléchargement HTTPS depuis l'adresse fixe SCS_Map_Tiles (licence MIT).
//! Taille et effacement du cache (chemin fixe seulement).
use crate::tuiles::{code, dossier_distant, Tuiles};
use regex::Regex;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// En-tête `cache-control` de chaque réponse.
const SANS_CACHE: &str = "no-cache";
const UNE_SEMAINE: &str = "max-age=604800";
const TAILLE_MAX: u64 = 8 * 1024 * 1024;

fn agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        let tls = ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::PlatformVerifier).build();
        ureq::Agent::config_builder()
            .https_only(!cfg!(test))
            .timeout_global(Some(Duration::from_secs(15)))
            .max_redirects(3)
            .user_agent("Truck-and-Coach-Hub")
            .tls_config(tls)
            .build()
            .into()
    })
}

/// Téléchargement d'une tuile (statut 2xx seulement).
fn telecharger(url: &str) -> Result<Vec<u8>, ()> {
    let mut r = agent().get(url).call().map_err(|_| ())?;
    r.body_mut().with_config().limit(TAILLE_MAX).read_to_vec().map_err(|_| ())
}

/// Écrit le cache dans un `.tmp` puis le renomme : jamais de tuile à moitié écrite.
fn ecrire_cache(fichier: &Path, octets: &[u8]) {
    let Some(dir) = fichier.parent() else { return };
    if std::fs::create_dir_all(dir).is_err() { return; }
    let tmp = fichier.with_extension(format!("png.{}.tmp", std::process::id()));
    if std::fs::write(&tmp, octets).is_err() || std::fs::rename(&tmp, fichier).is_err() { let _ = std::fs::remove_file(&tmp); }
}

impl Tuiles {
    /// Tuile `tchmap://<hote><chemin>` : `hote` = jeu (`ets2` | `ats`), `chemin` = `/<z>/<x>/<y>.png`
    /// (sans `?…`). Renvoie les octets PNG et l'en-tête `cache-control`, ou le statut HTTP d'erreur :
    /// 404 (adresse invalide, hors carte, tuile absente du dossier TsMap), 500 (lecture impossible),
    /// 504 (téléchargement raté). Bloquant (lecture disque ou réseau) : à appeler hors du fil principal.
    pub fn tuile(&self, hote: &str, chemin: &str) -> Result<(Vec<u8>, &'static str), u16> {
        static RE: OnceLock<Regex> = OnceLock::new();
        let re = RE.get_or_init(|| Regex::new(r"^/(\d{1,2})/(\d{1,4})/(\d{1,4})\.png$").expect("expression valide"));
        let game = code(&hote.to_ascii_lowercase()).ok_or(404u16)?;
        let m = re.captures(chemin).ok_or(404u16)?;
        let n = |i: usize| m[i].parse::<u64>().unwrap_or(u64::MAX);
        let (z, x, y) = (n(1), n(2), n(3));
        let info = self.info_jeu(game).ok_or(404u16)?;
        let zoom = |k: &str| info.get(k).and_then(Value::as_u64).unwrap_or(0);
        let cote = 1u64 << z.min(63);
        if z < zoom("minZoom") || z > zoom("maxZoom") || x >= cote || y >= cote { return Err(404); }
        let rel = Path::new(&z.to_string()).join(x.to_string()).join(format!("{y}.png"));
        if let Some(racine) = self.dossier_choisi(game) {
            return match std::fs::read(racine.join("Tiles").join(&rel)) {
                Ok(o) => Ok((o, SANS_CACHE)),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(404),
                Err(_) => Err(500),
            };
        }
        let fichier = self.cache.join(game).join(&rel);
        if let Ok(o) = std::fs::read(&fichier) { return Ok((o, UNE_SEMAINE)); }
        // Une seule requête par tuile, même si la carte la demande plusieurs fois en même temps
        let verrou = self.en_vol.lock().map_err(|_| 500u16)?.entry(fichier.clone()).or_default().clone();
        let resultat = self.telecharger_une(&verrou, &fichier, game, z, x, y);
        drop(verrou);
        // On oublie les tuiles qui ne sont plus demandées, sauf un échec de moins d'une seconde
        if let Ok(mut l) = self.en_vol.lock() {
            l.retain(|_, v| Arc::strong_count(v) > 1
                || v.try_lock().map_or(true, |e| e.is_some_and(|t| t.elapsed() < Duration::from_secs(1))));
        }
        resultat
    }

    fn telecharger_une(&self, verrou: &Arc<Mutex<Option<Instant>>>, fichier: &PathBuf, game: &str, z: u64, x: u64, y: u64)
        -> Result<(Vec<u8>, &'static str), u16> {
        let mut echec = verrou.lock().map_err(|_| 500u16)?;
        // Une demande précédente l'a peut-être déjà mise en cache, ou vient d'échouer (moins d'1 s)
        if let Ok(o) = std::fs::read(fichier) { return Ok((o, UNE_SEMAINE)); }
        if echec.is_some_and(|t| t.elapsed() < Duration::from_secs(1)) { return Err(504); }
        match telecharger(&format!("{}/{}/Tiles/{z}/{x}/{y}.png", self.source, dossier_distant(game))) {
            Ok(o) => { ecrire_cache(fichier, &o); *echec = None; Ok((o, UNE_SEMAINE)) }
            Err(()) => { *echec = Some(Instant::now()); Err(504) }
        }
    }

    /// Même chose à partir de l'adresse complète demandée par la page : `tchmap://ets2/5/17/10.png`, ou la
    /// forme que WebView2 (Windows) donne aux protocoles de Tauri : `http://tchmap.localhost/ets2/5/17/10.png`.
    pub fn tuile_depuis_adresse(&self, adresse: &str) -> Result<(Vec<u8>, &'static str), u16> {
        let sans_suite = adresse.split(['?', '#']).next().unwrap_or("");
        let reste = sans_suite.strip_prefix("tchmap://")
            .or_else(|| sans_suite.strip_prefix("http://tchmap.localhost/"))
            .or_else(|| sans_suite.strip_prefix("https://tchmap.localhost/"))
            .ok_or(404u16)?;
        let i = reste.find('/').ok_or(404u16)?;
        self.tuile(&reste[..i], &reste[i..])
    }

    /// `map.cache()` : `{bytes, files}` du cache des tuiles téléchargées.
    pub fn cache_taille(&self) -> Value {
        fn parcourir(d: &Path, octets: &mut u64, fichiers: &mut u64) {
            let Ok(l) = std::fs::read_dir(d) else { return };
            for e in l.flatten() {
                let Ok(t) = e.file_type() else { continue };
                if t.is_dir() { parcourir(&e.path(), octets, fichiers); }
                else if let Ok(m) = std::fs::metadata(e.path()) { *octets += m.len(); *fichiers += 1; }
            }
        }
        let (mut octets, mut fichiers) = (0, 0);
        parcourir(&self.cache, &mut octets, &mut fichiers);
        json!({ "bytes": octets, "files": fichiers })
    }

    /// `map.clearCache()` : supprime le dossier du cache (chemin fixe donné à `new`), renvoie `{bytes, files}`.
    pub fn vider_cache(&self) -> Result<Value, String> {
        match std::fs::remove_dir_all(&self.cache) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => return Err("Impossible de vider le cache de la carte.".into()),
        }
        Ok(self.cache_taille())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::essais::dossier;
    use crate::tuiles::faux_tsmap;
    use std::io::{Read, Write};
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// Petit serveur HTTP local : répond PNG<chemin> pour /…/Tiles/…, 404 sinon. Compte les requêtes.
    fn faux_serveur() -> (String, Arc<AtomicUsize>) {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let adresse = format!("http://{}", l.local_addr().unwrap());
        let compte = Arc::new(AtomicUsize::new(0));
        let c = compte.clone();
        std::thread::spawn(move || {
            for s in l.incoming().flatten() {
                let c = c.clone();
                std::thread::spawn(move || {
                    let mut s = s;
                    let mut buf = [0u8; 2048];
                    let n = s.read(&mut buf).unwrap_or(0);
                    let req = String::from_utf8_lossy(&buf[..n]).to_string();
                    let chemin = req.split(' ').nth(1).unwrap_or("").to_string();
                    c.fetch_add(1, Ordering::SeqCst);
                    std::thread::sleep(Duration::from_millis(150));
                    let r = if chemin.contains("/Tiles/") && !chemin.contains("/9/") {
                        let corps = format!("PNG{chemin}");
                        format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{corps}", corps.len())
                    } else { "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".into() };
                    let _ = s.write_all(r.as_bytes());
                });
            }
        });
        (adresse, compte)
    }

    #[test]
    fn adresses_refusees() {
        let t = Tuiles::new(dossier("cache-ko"));
        for (h, c) in [("gta", "/1/0/0.png"), ("ets2", "/1/0/0.jpg"), ("ets2", "/../0/0.png"), ("ets2", "/9/0/0.png"),
            ("ets2", "/2/4/0.png"), ("ets2", "/2/0/4.png"), ("ats", "/123/0/0.png"), ("ats", "/1/0/0.png/x")] {
            assert_eq!(t.tuile(h, c).unwrap_err(), 404, "{h}{c}");
        }
        assert_eq!(t.tuile_depuis_adresse("file:///etc/passwd").unwrap_err(), 404);
        assert_eq!(t.tuile_depuis_adresse("tchmap://ets2").unwrap_err(), 404);
    }

    #[test]
    fn telechargement_cache_et_tsmap() {
        let cache = dossier("cache");
        let (source, compte) = faux_serveur();
        let mut t = Tuiles::new(cache.clone());
        t.source = source;
        let t = Arc::new(t);
        // 4 demandes en même temps de la même tuile → une seule requête
        let fils: Vec<_> = (0..4).map(|_| { let t = t.clone(); std::thread::spawn(move || t.tuile("ETS2", "/3/1/2.png")) }).collect();
        for f in fils { let (o, cc) = f.join().unwrap().unwrap(); assert_eq!(o, b"PNG/ets2/latest/Tiles/3/1/2.png"); assert_eq!(cc, UNE_SEMAINE); }
        assert_eq!(compte.load(Ordering::SeqCst), 1);
        assert_eq!(std::fs::read(cache.join("ets2/3/1/2.png")).unwrap(), b"PNG/ets2/latest/Tiles/3/1/2.png");
        assert_eq!(std::fs::read_dir(cache.join("ets2/3/1")).unwrap().count(), 1, "aucun .tmp ne reste");
        // Deuxième fois : depuis le cache, sans requête
        assert!(t.tuile_depuis_adresse("http://tchmap.localhost/ets2/3/1/2.png?v=1").is_ok());
        assert_eq!(compte.load(Ordering::SeqCst), 1);
        assert_eq!(t.cache_taille(), json!({ "bytes": 31, "files": 1 }));
        assert_eq!(t.tuile("ats", "/0/0/0.png").unwrap(), (b"PNG/ats/latest/Tiles/0/0/0.png".to_vec(), UNE_SEMAINE));
        assert!(t.en_vol.lock().unwrap().is_empty());
        // Dossier TsMap choisi : servi tel quel, sans cache
        let ts = dossier("tsmap-http");
        faux_tsmap(&ts, r#"{"x1": 0, "x2": 1, "y1": 0, "y2": 1, "minZoom": 2, "maxZoom": 9}"#);
        t.choisir_dossier("ets2", &ts).unwrap();
        assert_eq!(t.tuile("ets2", "/2/0/0.png").unwrap(), (b"PNG0".to_vec(), SANS_CACHE));
        assert_eq!(t.tuile("ets2", "/2/1/0.png").unwrap_err(), 404);
        assert_eq!(t.tuile("ets2", "/1/0/0.png").unwrap_err(), 404, "sous le zoom minimum du dossier");
        t.oublier("ets2").unwrap();
        // Vider le cache
        assert_eq!(t.vider_cache().unwrap(), json!({ "bytes": 0, "files": 0 }));
        assert!(!cache.exists());
        assert_eq!(t.vider_cache().unwrap(), json!({ "bytes": 0, "files": 0 }));
    }

    #[test]
    fn echec_retenu_une_seconde() {
        let (source, compte) = faux_serveur();
        let mut t = Tuiles::new(dossier("cache-504"));
        t.source = format!("{source}/x/9"); // le faux serveur répond 404 à toute adresse qui contient « /9/ »
        assert_eq!(t.tuile("ats", "/1/0/1.png").unwrap_err(), 504);
        assert_eq!(t.tuile("ats", "/1/0/1.png").unwrap_err(), 504);
        assert_eq!(compte.load(Ordering::SeqCst), 1, "pas de nouvel essai dans la seconde");
        std::thread::sleep(Duration::from_millis(1100));
        assert_eq!(t.tuile("ats", "/1/0/1.png").unwrap_err(), 504);
        assert_eq!(compte.load(Ordering::SeqCst), 2);
    }
}
