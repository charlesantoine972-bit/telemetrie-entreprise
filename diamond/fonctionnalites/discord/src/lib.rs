//! Discord Rich Presence : affiche « Euro Truck Simulator 2 · En mission » dans le profil Discord du joueur,
//! par l'IPC local de Discord (rien ne passe par Internet). Port de `src/discord-presence.js`.
//! Bibliothèque sans Tauri. Toutes les méthodes prennent `&self` (verrou interne) : l'appelant peut garder
//! un seul `DiscordPresence` partagé. Aucune n'attend Discord plus de quelques secondes.
//!
//! Contrat : `testDiscordPresence(clientId)` → [`DiscordPresence::test`] (`{ok: true, message}` ou `{ok: false, error}`).
use serde_json::{json, Value};
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub mod ipc;
#[cfg(all(test, unix))]
mod faux;
use ipc::{Connexion, ErreurIpc};

const DELAI: Duration = Duration::from_secs(3);
const DELAI_FERMETURE: Duration = Duration::from_secs(1);
const ATTENTE_RECONNEXION: Duration = Duration::from_secs(15);
const MSG_ID: &str = "Saisis un ID d’application Discord valide (17 à 20 chiffres).";
const MSG_ABSENT: &str = "Discord n’est pas lancé sur cet ordinateur. Ouvre l’application Discord puis relance le test.";
const MSG_ATTENTE: &str = "Discord n’est pas connecté. Relance le test dans quelques secondes.";

type Ouvreur = Box<dyn Fn() -> Result<Connexion, ErreurIpc> + Send + Sync>;

/// Valeur « vraie » au sens de JavaScript (le snapshot est lu comme dans le JS).
fn vrai(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|x| x != 0.0),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

/// `buildActivity(snapshot)` : ce que Discord affiche, ou `None` si le jeu n'envoie rien.
pub fn construire_activite(snapshot: &Value) -> Option<Value> {
    if !vrai(&snapshot["connected"]) || !vrai(&snapshot["live"]) {
        return None;
    }
    let jeu = if snapshot["live"]["game"] == "ats" { "American Truck Simulator" } else { "Euro Truck Simulator 2" };
    Some(json!({ "details": jeu, "state": if vrai(&snapshot["job"]) { "En mission" } else { "En conduite" } }))
}

/// ID d'application Discord : 17 à 20 chiffres.
pub fn client_id_valide(id: &str) -> bool {
    (17..=20).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit())
}

struct Etat {
    client_id: String,
    connexion: Option<Connexion>,
    reessai: Option<Instant>,
    /// Dernière activité envoyée (pour ne pas renvoyer la même toutes les 10 s).
    affichee: Option<Value>,
}

impl Etat {
    fn oublier(&mut self, attendre: bool) {
        self.connexion = None;
        self.affichee = None;
        self.reessai = attendre.then(|| Instant::now() + ATTENTE_RECONNEXION);
    }
}

pub struct DiscordPresence {
    etat: Mutex<Etat>,
    ouvrir: Ouvreur,
}

impl Default for DiscordPresence {
    fn default() -> Self {
        Self::new()
    }
}

impl DiscordPresence {
    pub fn new() -> Self {
        Self::avec_ouvreur(Box::new(Connexion::ouvrir))
    }

    pub(crate) fn avec_ouvreur(ouvrir: Ouvreur) -> Self {
        let etat = Etat { client_id: String::new(), connexion: None, reessai: None, affichee: None };
        DiscordPresence { etat: Mutex::new(etat), ouvrir }
    }

    fn verrou(&self) -> std::sync::MutexGuard<'_, Etat> {
        self.etat.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Change l'ID d'application (celui des réglages). Même ID → rien ; sinon déconnecte d'abord.
    pub fn set_client_id(&self, client_id: &str) {
        let mut e = self.verrou();
        let id = client_id.trim();
        if id == e.client_id {
            return;
        }
        fermer(&mut e);
        e.client_id = id.to_string();
    }

    fn connecter(&self, e: &mut Etat) -> Result<(), String> {
        if e.connexion.is_some() {
            return Ok(());
        }
        if e.reessai.is_some_and(|t| Instant::now() < t) {
            return Err(MSG_ATTENTE.into());
        }
        let resultat = (self.ouvrir)().and_then(|mut c| c.poignee_de_main(&e.client_id, DELAI).map(|_| c));
        match resultat {
            Ok(c) => {
                e.connexion = Some(c);
                e.reessai = None;
                Ok(())
            }
            Err(err) => {
                e.oublier(true);
                Err(match err {
                    ErreurIpc::Absent | ErreurIpc::Io(_) => MSG_ABSENT.into(),
                    ErreurIpc::Delai => "Connexion Discord impossible : Discord ne répond pas.".into(),
                    ErreurIpc::Ferme(m) | ErreurIpc::Refus(m) => format!("Connexion Discord impossible : {m}"),
                })
            }
        }
    }

    /// Envoie (ou efface) l'activité. Discord fermé entre-temps → on oublie la connexion, nouvel essai dans 15 s.
    fn envoyer(e: &mut Etat, activite: Option<&Value>) -> Result<(), ErreurIpc> {
        let Some(c) = e.connexion.as_mut() else { return Err(ErreurIpc::Absent) };
        match c.definir_activite(activite, DELAI) {
            Ok(()) => {
                e.affichee = activite.cloned();
                Ok(())
            }
            Err(ErreurIpc::Refus(m)) => Err(ErreurIpc::Refus(m)),
            Err(autre) => {
                e.oublier(true);
                Err(autre)
            }
        }
    }

    /// `test(clientId)` : se connecte avec cet ID (sans l'enregistrer) et affiche un statut de test.
    pub fn test(&self, client_id: &str) -> Value {
        self.set_client_id(client_id);
        let mut e = self.verrou();
        if !client_id_valide(&e.client_id) {
            return json!({ "ok": false, "error": MSG_ID });
        }
        if let Err(m) = self.connecter(&mut e) {
            return json!({ "ok": false, "error": m });
        }
        let essai = json!({ "details": "Truck & Coach Hub", "state": "Connexion Rich Presence vérifiée" });
        match Self::envoyer(&mut e, Some(&essai)) {
            Ok(()) => json!({ "ok": true, "message": "Discord est connecté. Le test disparaît à la prochaine mise à jour de présence." }),
            Err(err) => json!({ "ok": false, "error": format!("Discord n’a pas accepté la présence : {}", message(&err)) }),
        }
    }

    /// `update(snapshot)` : à appeler régulièrement (toutes les 10 s dans la version classique).
    /// Ne renvoie l'activité que si elle a changé ; l'efface quand le jeu ne roule plus.
    pub fn update(&self, snapshot: &Value) -> Result<(), String> {
        let mut e = self.verrou();
        if e.client_id.is_empty() {
            return Ok(());
        }
        let Some(activite) = construire_activite(snapshot) else {
            if e.connexion.is_some() && e.affichee.is_some() {
                Self::envoyer(&mut e, None).map_err(|x| message(&x))?;
            }
            return Ok(());
        };
        if self.connecter(&mut e).is_err() {
            return Ok(()); // comme le JS : Discord absent n'est pas une erreur, on réessaiera
        }
        if e.affichee.as_ref() != Some(&activite) {
            Self::envoyer(&mut e, Some(&activite)).map_err(|x| message(&x))?;
        }
        Ok(())
    }

    /// Efface la présence (au mieux, 1 s maximum) et ferme la connexion.
    pub fn disconnect(&self) {
        fermer(&mut self.verrou());
    }
}

impl Drop for DiscordPresence {
    fn drop(&mut self) {
        self.disconnect();
    }
}

fn fermer(e: &mut Etat) {
    if let Some(c) = e.connexion.as_mut() {
        if e.affichee.is_some() {
            let _ = c.definir_activite(None, DELAI_FERMETURE);
        }
    }
    e.oublier(false);
}

fn message(e: &ErreurIpc) -> String {
    match e {
        ErreurIpc::Absent => "Discord n’est pas connecté.".into(),
        ErreurIpc::Delai => "Discord ne répond pas.".into(),
        ErreurIpc::Ferme(m) | ErreurIpc::Refus(m) | ErreurIpc::Io(m) => m.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "123456789012345678";

    #[test]
    fn activite_comme_le_js() {
        assert_eq!(construire_activite(&json!({})), None);
        assert_eq!(construire_activite(&json!({"connected": true, "live": null})), None);
        assert_eq!(construire_activite(&json!({"connected": false, "live": {"game": "ets2"}})), None);
        assert_eq!(construire_activite(&json!({"connected": true, "live": {"game": "ats"}, "job": null})),
            Some(json!({"details": "American Truck Simulator", "state": "En conduite"})));
        assert_eq!(construire_activite(&json!({"connected": true, "live": {}, "job": {"cargo": "x"}})),
            Some(json!({"details": "Euro Truck Simulator 2", "state": "En mission"})));
    }

    #[test]
    fn id_et_discord_absent() {
        let p = DiscordPresence::avec_ouvreur(Box::new(|| Err(ErreurIpc::Absent)));
        assert_eq!(p.test("abc"), json!({"ok": false, "error": MSG_ID}));
        assert_eq!(p.test("12345"), json!({"ok": false, "error": MSG_ID}));
        assert_eq!(p.test(ID), json!({"ok": false, "error": MSG_ABSENT}));
        assert_eq!(p.test(ID), json!({"ok": false, "error": MSG_ATTENTE})); // nouvel essai dans 15 s
        assert!(p.update(&json!({"connected": true, "live": {"game": "ets2"}})).is_ok());
    }

    #[cfg(unix)]
    #[test]
    fn test_puis_mises_a_jour() {
        use std::sync::{Arc, Mutex};
        let recus: Arc<Mutex<Option<crate::faux::Recus>>> = Arc::default();
        let r = recus.clone();
        let p = DiscordPresence::avec_ouvreur(Box::new(move || {
            let (c, rec) = crate::faux::lancer(crate::faux::normal);
            *r.lock().unwrap() = Some(rec);
            Ok(c)
        }));
        let v = p.test(&format!(" {ID} "));
        assert_eq!(v["ok"], true, "{v}");
        let roule = json!({"connected": true, "live": {"game": "ets2"}, "job": null});
        p.update(&roule).unwrap();
        p.update(&roule).unwrap(); // identique : pas renvoyé
        p.update(&json!({"connected": false})).unwrap(); // efface
        p.update(&json!({"connected": false})).unwrap(); // déjà effacé : rien
        let liste = recus.lock().unwrap().clone().unwrap();
        let liste = liste.lock().unwrap();
        let activites: Vec<Value> = liste.iter().skip(1).map(|(_, v)| v["args"]["activity"].clone()).collect();
        assert_eq!(liste[0].1["client_id"], ID);
        assert_eq!(activites, vec![
            json!({"details": "Truck & Coach Hub", "state": "Connexion Rich Presence vérifiée"}),
            json!({"details": "Euro Truck Simulator 2", "state": "En conduite"}),
            Value::Null,
        ]);
    }

    #[cfg(unix)]
    #[test]
    fn id_refuse_par_discord() {
        let p = DiscordPresence::avec_ouvreur(Box::new(|| {
            Ok(crate::faux::lancer(|_, _| vec![(ipc::OP_CLOSE, json!({"code": 4000, "message": "Invalid Client ID"}))]).0)
        }));
        assert_eq!(p.test(ID), json!({"ok": false, "error": "Connexion Discord impossible : Invalid Client ID"}));
    }
}
