use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;

#[derive(Debug, Clone)]
pub struct Evenement {
    pub t: f64,
    pub texte: String,
}

pub struct Zone {
    pub nom: &'static str,
    pub x: (f64, f64),
    pub y: (f64, f64),
    pub large: usize,
    pub haut: usize,
    seuil: u8,
}

pub fn zones(jeu: &str) -> &'static [Zone] {
    match jeu {
        "Fortnite" => &[
            // le compteur d'éliminations, sous la carte : deux hauteurs selon la taille de la mini-carte
            Zone { nom: "compteur", x: (0.895, 1.0), y: (0.1645, 0.178), large: 804, haut: 56, seuil: 200 },
            Zone { nom: "compteur bas", x: (0.895, 1.0), y: (0.176, 0.19), large: 804, haut: 56, seuil: 200 },
            Zone { nom: "haut", x: (0.22, 0.78), y: (0.12, 0.40), large: 896, haut: 252, seuil: 215 },
        ],
        "Valorant" => &[Zone { nom: "fil", x: (0.70, 1.0), y: (0.05, 0.30), large: 1536, haut: 720, seuil: 205 }],
        _ => &[],
    }
}

struct Page {
    t: f64,
    zone: &'static str,
    fichier: PathBuf,
}

pub struct Lecteur {
    travail: PathBuf,
    pseudos: Vec<String>,
    pages: Vec<Page>,
    numero: usize,
    compteurs: [Vec<(f64, u32)>; 2],
    evenements: Vec<Evenement>,
}

// garde le troisième groupe de signes en partant de la droite : [temps] [joueurs] [éliminations] [équipe]
fn isoler(noir: &[bool], large: usize, haut: usize) -> Option<(usize, usize, Vec<u8>)> {
    let mut groupes: Vec<(usize, usize)> = Vec::new();
    for x in 0..large {
        if !(0..haut).any(|y| noir[y * large + x]) {
            continue;
        }
        match groupes.last_mut() {
            Some(g) if x - g.1 <= 18 => g.1 = x,
            _ => groupes.push((x, x)),
        }
    }
    groupes.retain(|g| g.1 - g.0 >= 10);
    let &(a, b) = groupes.iter().rev().nth(2)?;
    if b - a > 90 {
        return None;
    }
    let (l, h) = (b - a + 61, haut);
    let mut sortie = vec![255; l * h];
    for y in 0..haut {
        for x in a..=b {
            if noir[y * large + x] {
                sortie[y * l + x - a + 30] = 0;
            }
        }
    }
    Some((l, h, sortie))
}

// les mots sont regroupés par hauteur : tesseract met souvent le pseudo et la victime dans deux blocs
fn lignes_lues(tsv: &str, confiance: f64) -> Vec<(usize, Vec<String>)> {
    let mut lus: Vec<(usize, i32, i32, String)> = Vec::new();
    for l in tsv.lines() {
        let c: Vec<&str> = l.split('\t').collect();
        if c.len() < 12 || c[0] != "5" || c[10].parse::<f64>().map_or(true, |f| f < confiance) {
            continue;
        }
        let n = |i: usize| c[i].parse::<i32>().unwrap_or(0);
        let mot = c[11].trim().to_uppercase();
        if !mot.is_empty() {
            lus.push((n(1) as usize, n(7) + n(9) / 2, n(6), mot));
        }
    }
    lus.sort_by_key(|m| (m.0, m.1));
    let mut lignes: Vec<Vec<&(usize, i32, i32, String)>> = Vec::new();
    for m in &lus {
        match lignes.last_mut() {
            Some(ligne) if ligne[0].0 == m.0 && m.1 - ligne[0].1 <= 20 => ligne.push(m),
            _ => lignes.push(vec![m]),
        }
    }
    lignes
        .into_iter()
        .map(|mut ligne| {
            ligne.sort_by_key(|m| m.2);
            (ligne[0].0, ligne.iter().map(|m| m.3.clone()).collect())
        })
        .collect()
}

// efface ce qui est trop grand pour être une lettre (portraits, cadres, armes) et gêne la lecture
fn sans_dessins(noir: &mut [bool], large: usize) {
    let mut vu = vec![false; noir.len()];
    for depart in 0..noir.len() {
        if !noir[depart] || vu[depart] {
            continue;
        }
        let mut tas = vec![depart];
        vu[depart] = true;
        let (mut x0, mut x1, mut y0, mut y1) = (large, 0, usize::MAX, 0);
        let mut i = 0;
        while i < tas.len() {
            let p = tas[i];
            i += 1;
            let (x, y) = (p % large, p / large);
            (x0, x1, y0, y1) = (x0.min(x), x1.max(x), y0.min(y), y1.max(y));
            let voisins = [
                (x > 0).then(|| p - 1),
                (x + 1 < large).then(|| p + 1),
                p.checked_sub(large),
                (p + large < noir.len()).then_some(p + large),
            ];
            for v in voisins.into_iter().flatten() {
                if noir[v] && !vu[v] {
                    vu[v] = true;
                    tas.push(v);
                }
            }
        }
        if y1 - y0 > 50 || x1 - x0 > 90 {
            for p in tas {
                noir[p] = false;
            }
        }
    }
}

fn juger(zone: &str, mots: &[String], pseudos: &[String]) -> Option<String> {
    let phrase = mots.join(" ").replace(['É', 'È', 'Ê'], "E");
    match zone {
        "haut" => ["VICTOIRE ROYALE", "VICTORY ROYALE"]
            .iter()
            .any(|m| phrase.contains(m))
            .then(|| "VICTOIRE".to_string()),
        "fil" => {
            // l'OCR confond l, I, 1 et |
            let pareil = |m: &str| m.replace(['L', '1', '|', '!'], "I");
            let i = mots.iter().position(|m| pseudos.iter().any(|p| pareil(m).contains(&pareil(p))))?;
            mots[i + 1..]
                .iter()
                .rev()
                .map(|m| m.chars().filter(|c| c.is_alphanumeric()).collect::<String>())
                .find(|m| m.chars().count() >= 3)
        }
        _ => None,
    }
}

// une élimination = le compteur monte et la nouvelle valeur se lit deux fois de suite.
// Une valeur lue longtemps est crue telle quelle (nouvelle partie, ou première lecture fausse).
fn montees(lus: &[(f64, u32)]) -> Vec<Evenement> {
    let mut sures: Option<u32> = None;
    let mut suite = 0;
    let mut sortie = Vec::new();
    for paire in lus.windows(2) {
        let [(t, v), (_, suivant)] = [paire[0], paire[1]];
        if v != suivant {
            suite = 0;
            continue;
        }
        suite += 1;
        match sures {
            None => sures = Some(v),
            Some(avant) if v > avant && v - avant <= 3 => {
                sortie.extend((avant + 1..=v).map(|n| Evenement { t, texte: format!("ÉLIMINATION {n} à {t}") }));
                sures = Some(v);
            }
            // « 11 » est parfois lu « 1 » : un bout de la valeur connue ne la remplace pas
            Some(avant) if v != avant && suite >= 4 && (v == 0 || !avant.to_string().contains(&v.to_string())) => {
                sures = Some(v)
            }
            _ => {}
        }
    }
    sortie
}

fn tesseract(pages: &[&Page], travail: &Path, options: &[&str]) -> std::io::Result<Vec<(usize, Vec<String>)>> {
    if pages.is_empty() {
        return Ok(Vec::new());
    }
    let confiance = if options.contains(&"7") { 0.0 } else { 30.0 };
    let fils = thread::available_parallelism().map_or(4, |n| n.get()).min(12);
    let taille = pages.len().div_ceil(fils);
    let resultats: Vec<std::io::Result<Vec<(usize, Vec<String>)>>> = thread::scope(|s| {
        let taches: Vec<_> = pages
            .chunks(taille)
            .enumerate()
            .map(|(i, part)| {
                s.spawn(move || {
                    let liste = travail.join(format!("liste{i}.txt"));
                    let texte: String = part.iter().map(|p| format!("{}\n", p.fichier.display())).collect();
                    fs::write(&liste, texte)?;
                    let sortie = Command::new(crate::commun::tesseract())
                        .arg(&liste)
                        .args(["stdout", "-l", "eng"])
                        .args(options)
                        .arg("tsv")
                        .env("OMP_THREAD_LIMIT", "1")
                        .stderr(Stdio::null())
                        .output()?;
                    Ok(lignes_lues(&String::from_utf8_lossy(&sortie.stdout), confiance)
                        .into_iter()
                        .filter(|(page, _)| (1..=part.len()).contains(page))
                        .map(|(page, mots)| (i * taille + page - 1, mots))
                        .collect())
                })
            })
            .collect();
        taches.into_iter().map(|t| t.join().unwrap()).collect()
    });
    let mut tous = Vec::new();
    for r in resultats {
        tous.extend(r?);
    }
    Ok(tous)
}

impl Lecteur {
    pub fn new(travail: PathBuf, pseudos: Vec<String>) -> std::io::Result<Self> {
        fs::create_dir_all(&travail)?;
        Ok(Lecteur { travail, pseudos, pages: Vec::new(), numero: 0, compteurs: Default::default(), evenements: Vec::new() })
    }

    pub fn ajouter(&mut self, t: f64, z: &Zone, image: &[u8], pas: usize) -> std::io::Result<()> {
        let mut noir: Vec<bool> = (0..z.haut)
            .flat_map(|y| image[y * pas..y * pas + z.large].iter().map(|v| *v >= z.seuil))
            .collect();
        if z.nom == "fil" {
            sans_dessins(&mut noir, z.large);
        }
        let (l, h, pixels) = if z.nom.starts_with("compteur") {
            match isoler(&noir, z.large, z.haut) {
                Some(x) => x,
                None => return Ok(()),
            }
        } else {
            (z.large, z.haut, noir.iter().map(|n| if *n { 0 } else { 255 }).collect())
        };
        self.numero += 1;
        let fichier = self.travail.join(format!("{}.pgm", self.numero));
        let mut f = fs::File::create(&fichier)?;
        write!(f, "P5\n{l} {h}\n255\n")?;
        f.write_all(&pixels)?;
        self.pages.push(Page { t, zone: z.nom, fichier });
        if self.pages.len() >= 128 {
            self.lire()?;
        }
        Ok(())
    }

    fn lire(&mut self) -> std::io::Result<()> {
        let (chiffres, textes): (Vec<&Page>, Vec<&Page>) = self.pages.iter().partition(|p| p.zone.starts_with("compteur"));
        for (i, mots) in tesseract(&textes, &self.travail, &["--psm", "11"])? {
            if let Some(texte) = juger(textes[i].zone, &mots, &self.pseudos) {
                self.evenements.push(Evenement { t: textes[i].t, texte });
            }
        }
        for (i, mots) in tesseract(&chiffres, &self.travail, &["--psm", "7", "-c", "tessedit_char_whitelist=0123456789"])? {
            if let Ok(v) = mots.concat().parse::<u32>()
                && v < 60
            {
                self.compteurs[(chiffres[i].zone != "compteur") as usize].push((chiffres[i].t, v));
            }
        }
        for p in &self.pages {
            let _ = fs::remove_file(&p.fichier);
        }
        self.pages.clear();
        Ok(())
    }

    pub fn finir(mut self) -> std::io::Result<Vec<Evenement>> {
        self.lire()?;
        let _ = fs::remove_dir_all(&self.travail);
        for c in &mut self.compteurs {
            c.sort_by(|a, b| a.0.total_cmp(&b.0));
        }
        // le bon emplacement est celui qui relit le plus souvent la même valeur
        let stable = |c: &[(f64, u32)]| c.windows(2).filter(|p| p[0].1 == p[1].1 && p[0].1 < 30).count();
        let [a, b] = std::mem::take(&mut self.compteurs);
        let compteur = if stable(&b) > stable(&a) { b } else { a };
        if std::env::var_os("TRI_CLIPS_VOIR").is_some() {
            println!("    compteur : {}", compteur.iter().map(|(t, v)| format!("{t:.0}={v}")).collect::<Vec<_>>().join(" "));
        }
        self.evenements.extend(montees(&compteur));
        self.evenements.sort_by(|a, b| a.t.total_cmp(&b.t));
        Ok(self.evenements)
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    fn mots(s: &str) -> Vec<String> {
        s.split(' ').map(String::from).collect()
    }

    #[test]
    fn fil_valorant_kill_et_mort() {
        let p = vec!["GLIME".to_string()];
        assert_eq!(juger("fil", &mots("GLIME —= VICTIME"), &p), Some("VICTIME".into()));
        assert_eq!(juger("fil", &mots("VICTIME —= GLIME"), &p), None);
    }

    #[test]
    fn compteur_qui_monte() {
        // 30 lu au début est faux, puis le vrai 8 ; une lecture isolée ne compte pas ; nouvelle partie à 0
        let mut v = vec![30, 30, 8, 8, 8, 8, 8, 9, 9, 7, 11, 11, 0, 0, 0, 0, 0, 1, 1];
        v.push(1);
        let lus: Vec<(f64, u32)> = v.iter().enumerate().map(|(i, v)| (i as f64, *v)).collect();
        let t: Vec<f64> = montees(&lus).iter().map(|e| e.t).collect();
        assert_eq!(t, [7.0, 10.0, 10.0, 17.0]);
    }
}
