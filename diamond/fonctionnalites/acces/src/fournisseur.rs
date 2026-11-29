//! Fournisseur des accès : là où vivent les rangs, les membres et les clés. Port de `src/acces/fournisseur.js`.
//!
//! Aujourd'hui : aperçu local, AUCUNE protection réelle (S14). Tout est rangé dans `acces-apercu.json` sur ce PC,
//! n'importe qui peut modifier ce fichier ou se mettre Fondateur avec `preview_as`. Sert à préparer l'interface.
//! Demain : SERVEUR (connexion Steam, base en ligne) qui refera TOUTES les vérifications ; `preview_as` et `reset`
//! n'y existeront pas.
//!
//! Chaque méthode renvoie `Result<Value, String>` ; l'appelant enveloppe en `{ok: true, value}` / `{ok: false, error}`.
//! Une modification est appliquée sur une copie, écrite sur le disque (atomique), puis seulement gardée en mémoire :
//! si l'écriture échoue, rien ne change.
use crate::cles::{self, bien_formee, date_iso, lire_date, normaliser_cle, valider_don};
use crate::rangs::{self, a_perm, niveau, perms_de, peut_modifier_rang, rangs_systeme, trier_rangs, FONDATEUR};
use crate::{ecrire_atomique, js_nombre, js_texte};
use chrono::Utc;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub const FICHIER: &str = "acces-apercu.json";

#[derive(Clone)]
struct Donnees {
    rangs: Vec<Value>,
    cles: Vec<Value>,
    rang_id: String,
    perms_en_plus: Vec<String>,
}

impl Donnees {
    fn neuves() -> Self {
        Donnees { rangs: vec![], cles: vec![], rang_id: FONDATEUR.into(), perms_en_plus: vec![] }
    }

    /// Lecture tolérante : fichier absent ou abîmé → aperçu neuf ; éléments mal formés ignorés.
    fn lire(f: &Path) -> Self {
        let Ok(v) = fs::read_to_string(f).map_err(|_| ()).and_then(|t| serde_json::from_str::<Value>(&t).map_err(|_| ())) else {
            return Self::neuves();
        };
        let objets = |l: &Value| -> Vec<Value> { l.as_array().into_iter().flatten().filter(|x| x.is_object()).cloned().collect() };
        let rangs = objets(&v["ranks"]).into_iter().filter(|r| r["id"].is_string()).collect();
        let cles = objets(&v["keys"]).into_iter().filter(|k| k["key"].is_string() && k["grant"].is_object()).collect();
        let mut d = Donnees { rangs, cles, ..Self::neuves() };
        if v["me"].is_object() {
            d.rang_id = js_texte(&v["me"]["rankId"]);
            d.perms_en_plus = v["me"]["extraPerms"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect();
        }
        d
    }

    fn en_json(&self) -> Value {
        json!({ "ranks": self.rangs, "keys": self.cles, "me": { "rankId": self.rang_id, "extraPerms": self.perms_en_plus } })
    }

    fn tous(&self) -> Vec<Value> {
        trier_rangs(rangs_systeme().into_iter().chain(self.rangs.iter().cloned()).collect())
    }

    /// Le rang de cet id, sinon Membre.
    fn rang(&self, id: &str) -> Value {
        self.tous().into_iter().find(|r| r["id"] == id).unwrap_or_else(|| rangs_systeme()[3].clone())
    }

    /// Moi : mon rang, avec ses permissions + celles reçues par des clés.
    fn moi(&self) -> Value {
        let mut m = self.rang(&self.rang_id);
        let mut perms = perms_de(&m);
        for p in self.perms_en_plus.iter().filter(|p| rangs::perm_existe(p)) {
            if !perms.contains(p) {
                perms.push(p.clone());
            }
        }
        m["perms"] = json!(perms);
        m
    }

    fn exiger(&self, perm: &str) -> Result<(), String> {
        if a_perm(&self.moi(), perm) { Ok(()) } else { Err("Ton rang ne le permet pas.".into()) }
    }

    fn session(&self, steam_id: &str) -> Value {
        let rang = self.rang(&self.rang_id);
        json!({ "mode": "apercu", "steamId": steam_id, "rankId": rang["id"], "rank": rang, "perms": self.moi()["perms"], "extraPerms": self.perms_en_plus })
    }
}

/// Aperçu local des accès (un par dossier de données).
pub struct ApercuLocal {
    fichier: PathBuf,
    donnees: Mutex<Donnees>,
}

impl ApercuLocal {
    /// Ouvre l'aperçu rangé dans `dossier/acces-apercu.json`.
    pub fn new(dossier: &Path) -> Self {
        let fichier = dossier.join(FICHIER);
        let donnees = Mutex::new(Donnees::lire(&fichier));
        ApercuLocal { fichier, donnees }
    }

    fn lire<T>(&self, f: impl FnOnce(&Donnees) -> T) -> T {
        f(&self.donnees.lock().unwrap_or_else(|e| e.into_inner()))
    }

    fn modifier(&self, f: impl FnOnce(&mut Donnees) -> Result<Value, String>) -> Result<Value, String> {
        let mut garde = self.donnees.lock().unwrap_or_else(|e| e.into_inner());
        let mut copie = garde.clone();
        let r = f(&mut copie)?;
        let texte = serde_json::to_string_pretty(&copie.en_json()).map_err(|e| e.to_string())?;
        ecrire_atomique(&self.fichier, &texte)?;
        *garde = copie;
        Ok(r)
    }

    /// `acces.session()` : `{mode: 'apercu', steamId, rankId, rank, perms, extraPerms}`. `steam_id` vient des réglages.
    pub fn session(&self, steam_id: &str) -> Result<Value, String> {
        Ok(self.lire(|d| d.session(steam_id)))
    }

    /// `acces.ranks()` : tous les rangs, du plus haut au plus bas.
    pub fn ranks(&self) -> Result<Value, String> {
        Ok(Value::Array(self.lire(Donnees::tous)))
    }

    /// `acces.saveRank(r)` : crée ou modifie un rang.
    pub fn save_rank(&self, saisie: &Value) -> Result<Value, String> {
        self.modifier(|d| {
            let r = rangs::valider_rang(saisie, &d.moi(), &d.tous())?;
            match d.rangs.iter_mut().find(|x| x["id"] == r["id"]) {
                Some(x) => *x = r.clone(),
                None => d.rangs.push(r.clone()),
            }
            Ok(r)
        })
    }

    /// `acces.deleteRank(id)` : supprime un rang créé ; ses clés sont désactivées.
    pub fn delete_rank(&self, id: &Value) -> Result<Value, String> {
        self.modifier(|d| {
            let cible = d.tous().into_iter().find(|x| x["id"] == *id);
            if !cible.is_some_and(|c| peut_modifier_rang(&d.moi(), &c)) {
                return Err("Tu ne peux pas supprimer ce rang.".into());
            }
            d.rangs.retain(|x| x["id"] != *id);
            if *id == d.rang_id.as_str() {
                d.rang_id = "membre".into();
            }
            for k in d.cles.iter_mut().filter(|k| k["grant"]["rank"] == *id) {
                k["revoked"] = json!(true);
            }
            Ok(json!(true))
        })
    }

    /// `acces.keys()` : clés créées, la plus récente d'abord.
    pub fn keys(&self) -> Result<Value, String> {
        self.lire(|d| {
            d.exiger("acces.cles")?;
            Ok(Value::Array(d.cles.iter().rev().cloned().collect()))
        })
    }

    /// `acces.createKeys(n, grant)` : 1 à 50 clés qui donnent un rang plus bas que le sien et/ou ses permissions.
    #[allow(clippy::neg_cmp_op_on_partial_ord)] // `!(a > b)` voulu : un niveau illisible (NaN) est refusé, comme en JS
    pub fn create_keys(&self, nombre: &Value, don: &Value) -> Result<Value, String> {
        self.modifier(|d| {
            d.exiger("acces.cles")?;
            let n = js_nombre(nombre);
            if n.fract() != 0.0 || !(1.0..=50.0).contains(&n) {
                return Err("De 1 à 50 clés à la fois.".into());
            }
            let don = valider_don(don)?;
            let moi = d.moi();
            if let Some(id) = don["rank"].as_str() {
                let cible = d.tous().into_iter().find(|r| r["id"] == id).ok_or("Rang inconnu.")?;
                if !(niveau(&moi) > niveau(&cible)) || cible["id"] == FONDATEUR {
                    return Err("Tu ne peux donner qu’un rang plus bas que le tien.".into());
                }
            }
            let miennes = perms_de(&moi);
            if don["perms"].as_array().into_iter().flatten().any(|p| !miennes.iter().any(|m| p == m.as_str())) {
                return Err("Tu ne peux pas donner une permission que tu n’as pas.".into());
            }
            let mut faites = vec![];
            for _ in 0..n as usize {
                let cle = loop {
                    let k = cles::generer_cle()?;
                    if !d.cles.iter().any(|x| x["key"] == k.as_str()) {
                        break k;
                    }
                };
                let k = json!({ "key": cle, "grant": don, "createdAt": date_iso(Utc::now()), "uses": 0, "revoked": false });
                d.cles.push(k.clone());
                faites.push(k);
            }
            Ok(Value::Array(faites))
        })
    }

    /// `acces.revokeKey(k)` : désactive une clé.
    pub fn revoke_key(&self, cle: &Value) -> Result<Value, String> {
        self.modifier(|d| {
            d.exiger("acces.cles")?;
            let voulue = normaliser_cle(&js_texte(cle));
            let k = d.cles.iter_mut().find(|x| voulue.as_deref().is_some_and(|v| x["key"] == v)).ok_or("Clé inconnue.")?;
            k["revoked"] = json!(true);
            Ok(json!(true))
        })
    }

    /// `acces.redeem(k)` : utilise une clé ; ne fait jamais descendre de rang. `{rank, perms}`.
    pub fn redeem(&self, saisie: &Value) -> Result<Value, String> {
        self.modifier(|d| {
            let texte = js_texte(saisie);
            if !bien_formee(&texte) {
                return Err("Cette clé est mal écrite : vérifie chaque caractère.".into());
            }
            let voulue = normaliser_cle(&texte).unwrap_or_default();
            let k = d.cles.iter_mut().find(|x| x["key"] == voulue.as_str())
                .ok_or("Clé inconnue. (Aperçu : seules les clés créées sur ce PC existent.)")?;
            if k["revoked"] == true {
                return Err("Cette clé a été désactivée.".into());
            }
            if k["grant"]["expiresAt"].as_str().and_then(lire_date).is_some_and(|fin| fin < Utc::now()) {
                return Err("Cette clé a expiré.".into());
            }
            if js_nombre(&k["uses"]) >= js_nombre(&k["grant"]["maxUses"]) {
                return Err("Cette clé a déjà été utilisée.".into());
            }
            k["uses"] = json!(js_nombre(&k["uses"]) as i64 + 1);
            let don = k["grant"].clone();
            let actuel = d.rang(&d.rang_id);
            if let Some(cible) = don["rank"].as_str().and_then(|id| d.tous().into_iter().find(|r| r["id"] == id)) {
                if niveau(&cible) > niveau(&actuel) {
                    d.rang_id = js_texte(&cible["id"]); // une clé ne fait jamais descendre
                }
            }
            for p in don["perms"].as_array().into_iter().flatten().filter_map(Value::as_str) {
                if !d.perms_en_plus.iter().any(|x| x == p) {
                    d.perms_en_plus.push(p.to_string());
                }
            }
            Ok(json!({ "rank": d.rang(&d.rang_id), "perms": d.moi()["perms"] }))
        })
    }

    /// `acces.previewAs(id)` — aperçu seulement : se mettre dans la peau d'un rang (inconnu → Membre).
    pub fn preview_as(&self, rang_id: &Value, steam_id: &str) -> Result<Value, String> {
        self.modifier(|d| {
            d.rang_id = js_texte(&d.rang(&js_texte(rang_id))["id"]);
            d.perms_en_plus.clear();
            Ok(d.session(steam_id))
        })
    }

    /// `acces.reset()` : efface tout l'aperçu local (rang actuel → Fondateur).
    pub fn reset(&self) -> Result<Value, String> {
        self.modifier(|d| {
            *d = Donnees::neuves();
            Ok(json!(true))
        })
    }
}

#[cfg(test)]
#[path = "fournisseur_tests.rs"]
mod tests;
