//! Actualités officielles Steam d'ETS2 et d'ATS (annonces de SCS Software), pour la page News.
//! API publique, sans clé : ISteamNews/GetNewsForApp. Port de `src/steam-news.js`.
//! Réponses gardées 30 min par jeu ; texte BBCode/HTML nettoyé en texte simple ; seuls les liens https:// sont gardés.
use crate::http::{self, Obtenir};
use crate::{appid, js_nombre, js_texte, js_vrai};
use regex::Regex;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

pub const DUREE_CACHE: Duration = Duration::from_secs(30 * 60);

/// Cache des actualités : jeu → (moment de la lecture, articles).
#[derive(Default)]
pub struct CacheActus {
    entrees: Mutex<HashMap<String, (Instant, Value)>>,
}

fn regles() -> &'static [(Regex, &'static str)] {
    static R: OnceLock<Vec<(Regex, &'static str)>> = OnceLock::new();
    R.get_or_init(|| {
        [
            (r"\{STEAM_CLAN_IMAGE\}[^\s\]]*", " "),
            (r"(?is)\[img\].*?\[/img\]", " "),
            (r"(?is)\[previewyoutube[^\]]*\].*?\[/previewyoutube\]", " "),
            (r"(?is)\[url=[^\]]*\](.*?)\[/url\]", "${1}"),
            (r"(?i)\[/?[a-z0-9*]+(?:=[^\]]*)?\]", " "),
            (r"<[^>]+>", " "),
            (r"https?://\S+", " "),
        ]
        .iter()
        .map(|(motif, par)| (Regex::new(motif).expect("motif valide"), *par))
        .collect()
    })
}

/// Le contenu Steam est en BBCode avec des images ({STEAM_CLAN_IMAGE}) : on garde du texte simple.
pub fn nettoyer_texte(s: &str) -> String {
    let mut t = s.to_string();
    for (re, par) in regles() {
        t = re.replace_all(&t, *par).into_owned();
    }
    let t = t.replace("&nbsp;", " ").replace("&amp;", "&").replace("&quot;", "\"").replace("&#39;", "'");
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Début du texte (220 caractères maximum), coupé sur un espace, terminé par « … ».
pub fn extrait(s: &str, max: usize) -> String {
    let t: Vec<char> = nettoyer_texte(s).chars().collect();
    if t.len() <= max {
        return t.into_iter().collect();
    }
    let coupe = &t[..max];
    let espace = coupe.iter().rposition(|c| *c == ' ').map(|i| i as isize).unwrap_or(-1);
    let fin = espace.max(max as isize - 30).max(0) as usize;
    let mut debut: String = coupe[..fin].iter().collect();
    while debut.ends_with(|c: char| c.is_whitespace() || ",;:.–-".contains(c)) {
        debut.pop();
    }
    debut + "…"
}

/// Analyse la réponse JSON de GetNewsForApp (même filtre et même forme que `parseNews`).
pub fn analyser_actus(reponse: &Value, jeu: &str) -> Vec<Value> {
    let Some(articles) = reponse.pointer("/appnews/newsitems").and_then(Value::as_array) else { return vec![] };
    articles
        .iter()
        .filter(|n| n.is_object() && js_vrai(&n["title"]) && js_texte(&n["url"]).starts_with("https://"))
        .map(|n| {
            let ms = js_nombre(&n["date"]) * 1000.0;
            let date = if ms.is_finite() && ms != 0.0 { json!(ms as i64) } else { Value::Null };
            json!({
                "game": jeu,
                "title": nettoyer_texte(&js_texte(&n["title"])),
                "text": extrait(&js_texte(&n["contents"]), 220),
                "url": js_texte(&n["url"]),
                "date": date,
            })
        })
        .collect()
}

pub(crate) fn adresse_actus(appid: u32) -> String {
    format!("https://api.steampowered.com/ISteamNews/GetNewsForApp/v2/?appid={appid}&count=8&maxlength=600&feeds=steam_community_announcements&format=json")
}

/// Cœur de `steamNews`, avec cache, requête et horloge fournis (pour les tests).
pub fn actus_avec(jeu: &str, cache: &CacheActus, obtenir: Obtenir, maintenant: Instant) -> Result<Value, String> {
    let id = appid(jeu).ok_or("Jeu inconnu")?;
    if let Some((quand, articles)) = cache.entrees.lock().unwrap_or_else(|e| e.into_inner()).get(jeu) {
        if maintenant.saturating_duration_since(*quand) < DUREE_CACHE {
            return Ok(articles.clone());
        }
    }
    let r = obtenir(&adresse_actus(id)).map_err(|e| e.message("Steam"))?;
    if !(200..300).contains(&r.statut) {
        return Err(format!("Steam a répondu {}", r.statut));
    }
    let v: Value = serde_json::from_str(&r.corps).map_err(|_| "Réponse JSON Steam invalide.".to_string())?;
    let articles = Value::Array(analyser_actus(&v, jeu));
    cache.entrees.lock().unwrap_or_else(|e| e.into_inner()).insert(jeu.to_string(), (maintenant, articles.clone()));
    Ok(articles)
}

/// `steamNews(game)` : articles `[{game, title, text, url, date}]`. L'appelant enveloppe en `{ok, items}` / `{ok:false, error}`.
pub fn steam_news(jeu: &str) -> Result<Value, String> {
    static CACHE: OnceLock<CacheActus> = OnceLock::new();
    actus_avec(jeu, CACHE.get_or_init(CacheActus::default), &http::obtenir, Instant::now())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::{ErreurHttp, Reponse};
    use std::cell::Cell;

    fn exemple() -> Value {
        json!({ "appnews": { "appid": 227300, "newsitems": [
            { "title": "Update [b]1.53[/b]", "url": "https://store.steampowered.com/news/app/227300/view/1",
              "contents": "{STEAM_CLAN_IMAGE}/1234/abc.png [h1]Bonjour[/h1] [url=https://x.fr]le lien[/url] &amp; <b>gras</b> https://exemple.com/a [img]x.png[/img]",
              "date": 1700000000 },
            { "title": "Lien http refusé", "url": "http://exemple.com/", "contents": "x", "date": 1 },
            { "title": "", "url": "https://exemple.com/", "contents": "sans titre" },
            { "title": "Sans date", "url": "https://exemple.com/b", "contents": "" }
        ] } })
    }

    #[test]
    fn nettoie_bbcode_html_et_liens() {
        assert_eq!(nettoyer_texte("{STEAM_CLAN_IMAGE}/a/b.jpg [h1]Titre[/h1] [url=https://a.b]ici[/url] &amp; <i>x</i> https://a.b/c"), "Titre ici & x");
        assert_eq!(nettoyer_texte("[previewyoutube=abc;full][/previewyoutube]Fin"), "Fin");
        assert_eq!(nettoyer_texte("[IMG]a[/IMG] &quot;ok&#39;&nbsp;!"), "\"ok' !");
    }

    #[test]
    fn extrait_coupe_sur_un_espace() {
        let long = "mot ".repeat(100);
        let e = extrait(&long, 220);
        assert!(e.ends_with("mot…"), "{e}");
        assert!(e.chars().count() <= 221);
        assert_eq!(extrait("court", 220), "court");
        // Pas d'espace : coupe à max - 30 (comme le JS).
        assert_eq!(extrait(&"a".repeat(300), 220).chars().count(), 191);
        // Coupe au dernier espace puis retire la ponctuation finale.
        assert_eq!(extrait("abc, def. ghi", 9), "abc…");
    }

    #[test]
    fn analyse_filtre_et_forme() {
        let a = analyser_actus(&exemple(), "ets2");
        assert_eq!(a.len(), 2);
        assert_eq!(a[0]["title"], "Update 1.53");
        assert_eq!(a[0]["text"], "Bonjour le lien & gras");
        assert_eq!(a[0]["date"], 1_700_000_000_000i64);
        assert_eq!(a[0]["game"], "ets2");
        assert_eq!(a[1]["date"], Value::Null);
        assert!(analyser_actus(&json!({"rien": 1}), "ats").is_empty());
    }

    #[test]
    fn cache_trente_minutes_et_erreurs() {
        let appels = Cell::new(0);
        let faux = |url: &str| {
            appels.set(appels.get() + 1);
            assert!(url.starts_with("https://api.steampowered.com/") && url.contains("appid=270880"));
            Ok(Reponse { statut: 200, corps: exemple().to_string() })
        };
        let cache = CacheActus::default();
        let t0 = Instant::now();
        assert_eq!(actus_avec("ats", &cache, &faux, t0).unwrap().as_array().unwrap().len(), 2);
        actus_avec("ats", &cache, &faux, t0 + Duration::from_secs(29 * 60)).unwrap();
        assert_eq!(appels.get(), 1);
        actus_avec("ats", &cache, &faux, t0 + Duration::from_secs(31 * 60)).unwrap();
        assert_eq!(appels.get(), 2);
        assert_eq!(actus_avec("fs22", &cache, &faux, t0), Err("Jeu inconnu".into()));

        let panne = |_: &str| Ok(Reponse { statut: 503, corps: String::new() });
        assert_eq!(actus_avec("ets2", &cache, &panne, t0), Err("Steam a répondu 503".into()));
        let hs = |_: &str| Err(ErreurHttp::Delai);
        assert_eq!(actus_avec("ets2", &cache, &hs, t0), Err("Délai de réponse Steam dépassé.".into()));
        let casse = |_: &str| Ok(Reponse { statut: 200, corps: "<html>".into() });
        assert_eq!(actus_avec("ets2", &cache, &casse, t0), Err("Réponse JSON Steam invalide.".into()));
    }

    #[test]
    #[ignore = "réseau : lit les vraies actualités Steam"]
    fn vraies_actus() {
        let a = steam_news("ets2");
        assert!(a.is_ok(), "{a:?}");
        let a = a.unwrap();
        assert!(a.as_array().unwrap().iter().all(|n| n["url"].as_str().unwrap().starts_with("https://")));
    }
}
