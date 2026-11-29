//! Petit client HTTPS (ureq + rustls) : lecture JSON, HTTPS uniquement, 10 s maximum, 1 Mo maximum.
//! Les adresses sont construites dans cette crate à partir d'identifiants vérifiés, jamais reçues de l'interface.
//! Les messages d'erreur ne contiennent JAMAIS l'adresse (par prudence, comme pour la clé Steam).
use std::sync::OnceLock;
use std::time::Duration;

/// Réponse brute : statut HTTP et texte du corps.
#[derive(Debug, Clone, PartialEq)]
pub struct Reponse {
    pub statut: u16,
    pub corps: String,
}

/// Pourquoi la requête n'a pas abouti.
#[derive(Debug, Clone, PartialEq)]
pub enum ErreurHttp {
    Delai,
    TropGros,
    Reseau,
}

impl ErreurHttp {
    /// Message en français pour le joueur (`service` = « Steam », « TruckersMP »…).
    pub fn message(&self, service: &str) -> String {
        match self {
            ErreurHttp::Delai => format!("Délai de réponse {service} dépassé."),
            ErreurHttp::TropGros => format!("Réponse {service} trop volumineuse."),
            ErreurHttp::Reseau => format!("{service} est injoignable : vérifie la connexion Internet."),
        }
    }
}

/// Fonction qui fait la requête : la vraie (`obtenir`) ou une fausse dans les tests.
pub type Obtenir<'a> = &'a dyn Fn(&str) -> Result<Reponse, ErreurHttp>;

const TAILLE_MAX: u64 = 1024 * 1024;

fn agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        let tls = ureq::tls::TlsConfig::builder()
            .root_certs(ureq::tls::RootCerts::PlatformVerifier)
            .build();
        ureq::Agent::config_builder()
            .https_only(true)
            .timeout_global(Some(Duration::from_secs(10)))
            .http_status_as_error(false)
            .max_redirects(3)
            .user_agent("Truck-and-Coach-Hub")
            .tls_config(tls)
            .build()
            .into()
    })
}

/// GET en HTTPS. Refuse toute adresse qui ne commence pas par `https://`.
pub fn obtenir(url: &str) -> Result<Reponse, ErreurHttp> {
    if !url.starts_with("https://") {
        return Err(ErreurHttp::Reseau);
    }
    let conv = |e: ureq::Error| match e {
        ureq::Error::Timeout(_) => ErreurHttp::Delai,
        ureq::Error::BodyExceedsLimit(_) => ErreurHttp::TropGros,
        _ => ErreurHttp::Reseau,
    };
    let mut r = agent().get(url).header("Accept", "application/json").call().map_err(conv)?;
    let statut = r.status().as_u16();
    let corps = r.body_mut().with_config().limit(TAILLE_MAX).read_to_string().map_err(conv)?;
    Ok(Reponse { statut, corps })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuse_http_simple() {
        assert_eq!(obtenir("http://api.truckersmp.com/v2/player/1"), Err(ErreurHttp::Reseau));
    }

    #[test]
    fn messages_sans_adresse() {
        assert_eq!(ErreurHttp::Delai.message("TruckersMP"), "Délai de réponse TruckersMP dépassé.");
        assert!(!ErreurHttp::Reseau.message("TruckersMP").contains("http"));
    }
}
