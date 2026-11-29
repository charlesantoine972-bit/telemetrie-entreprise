//! Motifs de noms d'attributs de `src/coach.js`, écrits à la main (sans moteur d'expressions
//! régulières). Chaque fonction reproduit exactement une expression de coach.js, citée en commentaire.

/// Un motif de `pick()` : nom exact, ou test d'un nom.
pub enum Motif { Exact(&'static str), Test(fn(&str) -> bool) }

impl Motif {
    pub fn accepte(&self, nom: &str) -> bool {
        match self { Motif::Exact(e) => nom == *e, Motif::Test(f) => f(nom) }
    }
}

/// `a.*b.*c` : chaque étape (une des variantes) trouvée après la précédente.
fn suite(nom: &str, etapes: &[&[&str]]) -> bool {
    let mut depuis = 0;
    for variantes in etapes {
        let fin = variantes.iter().filter_map(|v| nom[depuis..].find(v).map(|p| depuis + p + v.len())).min();
        match fin { Some(f) => depuis = f, None => return false }
    }
    true
}
fn contient(nom: &str, mots: &[&str]) -> bool { mots.iter().any(|m| nom.contains(m)) }

/// `prefixe(sep)(mot)$` pour toutes les combinaisons (un mot vide = rien après le séparateur).
fn finit_par(nom: &str, prefixes: &[&str], seps: &[&str], mots: &[&str]) -> bool {
    prefixes.iter().any(|p| seps.iter().any(|s| mots.iter().any(|m| nom.ends_with(&format!("{p}{s}{m}")))))
}
fn contient_combi(nom: &str, prefixes: &[&str], seps: &[&str], mots: &[&str]) -> bool {
    prefixes.iter().any(|p| seps.iter().any(|s| mots.iter().any(|m| nom.contains(&format!("{p}{s}{m}")))))
}
/// `^(bus\.)?base(\.|_)(mot…)` (le mot peut être suivi d'autre chose).
fn debut(nom: &str, base: &str, mots: &[&str]) -> bool {
    [Some(nom), nom.strip_prefix("bus.")].into_iter().flatten().any(|r| {
        r.strip_prefix(base).and_then(|r| r.strip_prefix('.').or_else(|| r.strip_prefix('_')))
            .is_some_and(|r| mots.iter().any(|m| r.starts_with(m)))
    })
}
const SEP: &[&str] = &[".", "_"];
const PASSAGER: &[&str] = &["passenger", "passengers"];
const SIEGE: &[&str] = &["seat", "seats"];

// --- parseBusJob ---
pub const NOM_ARRIVEE: &[Motif] = &[
    Motif::Exact("destination_stop.name"),
    Motif::Test(|n| n == "destination_stop.name" || n == "destination_stop.city"), // /^destination_stop\.(name|city)$/
    Motif::Test(|n| n == "stop.name" || n == "stops.name"),                         // /^(stop|stops)\.name$/
    Motif::Test(|n| suite(n, &[&["dest"], &["stop"], &["name"]])),                 // /dest.*stop.*name/
];
pub const NOM_DEPART: &[Motif] = &[
    Motif::Exact("source_stop.name"),
    Motif::Test(|n| n == "source_stop.name" || n == "source_stop.city"),
    Motif::Test(|n| suite(n, &[&["source"], &["stop"], &["name"]])),
];
pub const NB_ETAPES: &[Motif] = &[
    Motif::Exact("bus.stages.count"),
    Motif::Test(|n| n.ends_with("stage.count") || n.ends_with("stages.count")), // /stages?\.count$/
    Motif::Test(|n| n.ends_with("stop.count") || n.ends_with("stops.count")),   // /stops?\.count$/
];
pub const ETAPE: &[Motif] = &[
    Motif::Exact("bus.stages.current"),
    Motif::Test(|n| n.ends_with("stage.current") || n.ends_with("stages.current")),
    Motif::Test(|n| n.ends_with("stop.current") || n.ends_with("stops.current")),
    Motif::Test(|n| suite(n, &[&["current"], &["stage", "stop"]])), // /current.*(stage|stop)/
];
pub const LIGNE_NUMERO: &[Motif] = &[
    Motif::Test(|n| debut(n, "line", &["number", "no", "num", "code", "short"])),
    Motif::Test(|n| debut(n, "route", &["number", "no", "num", "code"])),
    Motif::Test(|n| matches!(n.strip_prefix("bus.").unwrap_or(n), "line.id" | "line_id")), // /^(bus\.)?line(\.|_)id$/
    Motif::Test(|n| n == "line" || n == "bus.line"),                                        // /^(bus\.)?line$/
];
pub const LIGNE_NOM: &[Motif] = &[
    Motif::Test(|n| debut(n, "line", &["name", "title", "destination", "terminus"])),
    Motif::Test(|n| debut(n, "route", &["name", "title"])),
    Motif::Test(|n| n.contains("terminus")),
];
pub const A_BORD: &[Motif] = &[
    // /passengers?(\.|_)(count|current|on_?board|inside|now)$/
    Motif::Test(|n| finit_par(n, PASSAGER, SEP, &["count", "current", "onboard", "on_board", "inside", "now"])),
    Motif::Test(|n| n == "passenger" || n == "passengers"), // /^passengers?$/
    Motif::Test(|n| contient(n, &["onboard", "on_board"])),  // /on_?board/
];
pub const CAPACITE: &[Motif] = &[
    Motif::Test(|n| finit_par(n, PASSAGER, SEP, &["capacity", "max", "limit", "seats"])),
    Motif::Test(|n| finit_par(n, SIEGE, SEP, &["", "count", "total"])), // /seats?(\.|_)(count|total)?$/
    Motif::Test(|n| n.ends_with("capacity")),
];
pub const HEURE_ARRET: &[Motif] = &[
    // /destination_stop\.(arrival|planned|scheduled|time)/
    Motif::Test(|n| contient_combi(n, &["destination_stop"], &["."], &["arrival", "planned", "scheduled", "time"])),
    Motif::Test(|n| suite(n, &[&["arrival", "schedule", "planned"], &["time"]])), // /(arrival|schedule|planned).*time/
    Motif::Test(|n| n == "stop.time" || n == "stops.time"),                        // /^stops?\.time$/
];
pub const FIN_SERVICE: &[Motif] = &[
    Motif::Exact("delivery.time"),
    Motif::Test(|n| n.ends_with("delivery.time")),
    Motif::Test(|n| n.contains("deadline")),
];
pub const SATISFACTION: &[Motif] = &[
    Motif::Test(|n| n.contains("satisf")),
    Motif::Test(|n| n.contains("comfort")),
    Motif::Test(|n| n.contains("happiness")),
    Motif::Test(|n| finit_par(n, &["passenger", "passengers", "bus"], &["."], &["rating", "mood"])),
    Motif::Test(|n| n == "rating"),
];

// --- describeCoach ---
pub const CAPACITE_VEHICULE: &[Motif] = &[
    Motif::Test(|n| contient_combi(n, PASSAGER, SEP, &["capacity", "max", "seats"])), // /passengers?(\.|_)(capacity|max|seats)/
    Motif::Test(|n| finit_par(n, SIEGE, &["", ".", "_"], &["", "count"])),            // /seats?(\.|_)?(count)?$/
];
pub const RESERVOIR: &[Motif] = &[Motif::Exact("fuel.capacity")];
pub const REVENU: &[Motif] = &[Motif::Exact("income")];
pub const DISTANCE_PREVUE: &[Motif] = &[Motif::Exact("planned_distance.km")];

/// /temp.*(out|ext|ambient|air)|(out|ext|ambient|air).*temp/i
pub const TEMP_EXTERIEURE: &[Motif] = &[Motif::Test(|n| {
    let n = n.to_ascii_lowercase();
    let mots: &[&str] = &["out", "ext", "ambient", "air"];
    suite(&n, &[&["temp"], mots]) || suite(&n, &[mots, &["temp"]])
})];
/// /temp.*(cabin|cab|inside|interior)|(cabin|interior).*temp/i
pub const TEMP_CABINE: &[Motif] = &[Motif::Test(|n| {
    let n = n.to_ascii_lowercase();
    suite(&n, &[&["temp"], &["cabin", "cab", "inside", "interior"]]) || suite(&n, &[&["cabin", "interior"], &["temp"]])
})];

/// /passeng|seats?(\.|$)/i : clé d'un véhicule qui transporte des voyageurs.
pub fn cle_de_places(nom: &str) -> bool {
    let n = nom.to_ascii_lowercase();
    n.contains("passeng") || n.contains("seat.") || n.contains("seats.") || n.ends_with("seat") || n.ends_with("seats")
}

const MOTS_CAR: &[&str] = &[
    "bus", "coach", "coaches", "autocar", "autobus", "touring", "tourismo", "travego", "intouro", "citaro", "setra",
    "neoplan", "irizar", "cityliner", "skyliner", "tourliner", "interliner", "crossway", "evadys", "lion's", "lions",
    "lion_coach", "lioncoach", "lions_coach", "lionscoach", "9700", "9700dd", "9900", "8900", "7900", "futura",
    "marcopolo", "temsa", "otokar", "van_hool", "vanhool",
];

/// COACH_WORDS de coach.js : un des mots, entouré de caractères qui ne sont ni lettre ni chiffre
/// (ou du début / de la fin), sans tenir compte des majuscules. `s5\d\d` compris.
pub fn mot_de_car(libelle: &str) -> bool {
    let b = libelle.to_ascii_lowercase().into_bytes();
    let separe = |i: usize| i >= b.len() || !b[i].is_ascii_alphanumeric();
    (0..b.len()).filter(|&i| i == 0 || separe(i - 1)).any(|i| {
        let r = &b[i..];
        MOTS_CAR.iter().any(|m| r.starts_with(m.as_bytes()) && separe(i + m.len()))
            || (r.len() >= 4 && r[0] == b's' && r[1] == b'5' && r[2].is_ascii_digit() && r[3].is_ascii_digit() && separe(i + 4))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn premier(motifs: &[Motif], nom: &str) -> bool { motifs.iter().any(|m| m.accepte(nom)) }

    #[test]
    fn mots_de_car() {
        assert!(mot_de_car("vehicle volvo 9700"));
        assert!(mot_de_car("Setra S 516"));
        assert!(mot_de_car("vehicle setra s516"));
        assert!(mot_de_car("VanHool"));
        assert!(mot_de_car("x_lion's"));
        assert!(!mot_de_car("busy road"));
        assert!(!mot_de_car("vehicle scania s_2016 Scania S"));
        assert!(!mot_de_car("s5123"));
        assert!(mot_de_car("é9900é"), "un caractère non ASCII sépare les mots");
    }

    #[test]
    fn motifs_de_bus_job() {
        assert!(premier(NOM_ARRIVEE, "next_destination_stop_name"));
        assert!(!premier(NOM_ARRIVEE, "name_stop_dest"));
        assert!(premier(NB_ETAPES, "x.stages.count") && !premier(NB_ETAPES, "stages.count.x"));
        assert!(premier(LIGNE_NUMERO, "bus.line_numberX") && premier(LIGNE_NUMERO, "line_id"));
        assert!(!premier(LIGNE_NUMERO, "bus.line_id.x"));
        assert!(premier(A_BORD, "bus.passengers_on_board") && premier(A_BORD, "passenger"));
        assert!(premier(CAPACITE, "seats.") && !premier(CAPACITE, "seats"));
        assert!(premier(CAPACITE_VEHICULE, "seats") && premier(CAPACITE_VEHICULE, "seatcount"));
        assert!(premier(HEURE_ARRET, "planned_arrival_time"));
        assert!(premier(TEMP_EXTERIEURE, "AirTemperature") && premier(TEMP_CABINE, "temp.cab"));
        assert!(!premier(TEMP_CABINE, "cab"));
        assert!(cle_de_places("Passengers") && cle_de_places("seat") && !cle_de_places("seatbelt"));
    }
}
