use std::collections::HashSet;
use std::env;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::commun::*;
use crate::lecture::{Evenement, Lecteur, zones};

const PAS: f64 = 0.5;

pub struct Signaux {
    pub son: Vec<f64>,
    pub choc: Vec<f64>,
    pub mouvement: Vec<f64>,
    pub evenements: Vec<Evenement>,
}

fn pseudos() -> Vec<String> {
    env::var("TRI_CLIPS_PSEUDOS")
        .unwrap_or_default()
        .split(',')
        .map(|p| p.trim().to_uppercase())
        .filter(|p| !p.is_empty())
        .collect()
}

fn audio(chemin: &Path) -> std::io::Result<(Vec<f64>, Vec<f64>)> {
    let mut enfant = Command::new("ffmpeg")
        .args(["-v", "error", "-nostdin", "-i"])
        .arg(chemin)
        .args(["-vn", "-map", "0:a:0?", "-ac", "1", "-ar", "8000", "-f", "s16le", "-"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let mut flux = enfant.stdout.take().unwrap();
    let mut bloc = vec![0u8; 8000];
    let (mut son, mut choc) = (Vec::new(), Vec::new());
    loop {
        let mut lu = 0;
        while lu < bloc.len() {
            match flux.read(&mut bloc[lu..])? {
                0 => break,
                n => lu += n,
            }
        }
        if lu < 1600 {
            break;
        }
        let ech: Vec<f64> = bloc[..lu]
            .chunks_exact(2)
            .map(|c| i16::from_le_bytes([c[0], c[1]]) as f64 / 32768.0)
            .collect();
        let energie = |v: &[f64]| v.iter().map(|x| x * x).sum::<f64>() / v.len() as f64;
        son.push(10.0 * (energie(&ech) + 1e-10).log10());
        let tranches: Vec<f64> = ech.chunks(80).map(|t| 10.0 * (energie(t) + 1e-10).log10()).collect();
        let montees: f64 = tranches.windows(2).map(|p| (p[1] - p[0] - 6.0).max(0.0)).sum();
        choc.push(montees);
        if lu < bloc.len() {
            break;
        }
    }
    enfant.wait()?;
    Ok((son, choc))
}

fn cles_rapprochees(chemin: &Path) -> bool {
    let Ok(sortie) = Command::new("ffprobe")
        .args(["-v", "error", "-select_streams", "v:0", "-show_entries", "packet=pts_time,flags"])
        .args(["-read_intervals", "%+20", "-of", "csv=p=0"])
        .arg(chemin)
        .output()
    else {
        return false;
    };
    let cles: Vec<f64> = String::from_utf8_lossy(&sortie.stdout)
        .lines()
        .filter_map(|l| l.split_once(','))
        .filter(|(_, drapeaux)| drapeaux.starts_with('K'))
        .filter_map(|(t, _)| t.parse().ok())
        .collect();
    cles.len() > 1 && cles.windows(2).all(|p| p[1] - p[0] <= 1.2)
}

fn image(chemin: &Path, jeu: &str) -> std::io::Result<(Vec<f64>, Vec<Evenement>)> {
    let z = zones(jeu);
    let large = z.iter().map(|z| z.large).max().unwrap_or(80).max(80);
    let haut = 45 + z.iter().map(|z| z.haut).sum::<usize>();
    // chaque image sort empilée : la vignette du mouvement puis les zones à lire, prises à la résolution d'origine
    let mut graphe = format!("[0:v:0]fps=2,format=gray,split={}[m]", z.len() + 1);
    for i in 0..z.len() {
        graphe += &format!("[z{i}]");
    }
    graphe += &format!(";[m]scale=80:45,pad={large}:45:0:0[p]");
    for (i, z) in z.iter().enumerate() {
        graphe += &format!(
            ";[z{i}]crop=iw*{}:ih*{}:iw*{}:ih*{},scale={}:{},pad={large}:{}:0:0[q{i}]",
            z.x.1 - z.x.0,
            z.y.1 - z.y.0,
            z.x.0,
            z.y.0,
            z.large,
            z.haut,
            z.haut
        );
    }
    if z.is_empty() {
        graphe += ";[p]null[s]";
    } else {
        graphe += ";[p]";
        for i in 0..z.len() {
            graphe += &format!("[q{i}]");
        }
        graphe += &format!("vstack=inputs={}[s]", z.len() + 1);
    }
    let travail = env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(env::temp_dir)
        .join(format!("tri-clips-{}", std::process::id()));
    let mut lecteur = Lecteur::new(travail, pseudos())?;
    // les clips NVIDIA ont une image clé toutes les 0,5 s : ne décoder qu'elles suffit
    let mut commande = Command::new("ffmpeg");
    commande.args(["-v", "error", "-nostdin"]);
    if cles_rapprochees(chemin) {
        commande.args(["-skip_frame", "nokey"]);
    }
    let mut enfant = commande
        .arg("-i")
        .arg(chemin)
        .args(["-an", "-sn", "-filter_complex", &graphe, "-map", "[s]", "-f", "rawvideo", "-"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let mut flux = enfant.stdout.take().unwrap();
    let mut cadre = vec![0u8; large * haut];
    let mut mouvement = Vec::new();
    let mut avant: Vec<u8> = Vec::new();
    let mut n = 0usize;
    while flux.read_exact(&mut cadre).is_ok() {
        let petit: Vec<u8> = (0..45).flat_map(|y| cadre[y * large..y * large + 80].iter().copied()).collect();
        let ecart = if avant.is_empty() {
            0.0
        } else {
            petit.iter().zip(&avant).map(|(a, b)| a.abs_diff(*b) as f64).sum::<f64>() / petit.len() as f64
        };
        mouvement.push(ecart);
        avant = petit;
        if n % 2 == 0 {
            let mut y = 45;
            for zone in z {
                lecteur.ajouter(n as f64 * PAS, zone, &cadre[y * large..], large)?;
                y += zone.haut;
            }
        }
        n += 1;
    }
    enfant.wait()?;
    Ok((mouvement, lecteur.finir()?))
}

fn rangs(v: &[f64]) -> Vec<f64> {
    let mut tri = v.to_vec();
    tri.sort_by(|a, b| a.total_cmp(b));
    v.iter()
        .map(|x| tri.partition_point(|y| y < x) as f64 / v.len().max(1) as f64)
        .collect()
}

fn lisser(v: &[f64], demi: usize) -> Vec<f64> {
    (0..v.len())
        .map(|i| {
            let part = &v[i.saturating_sub(demi)..(i + demi + 1).min(v.len())];
            part.iter().sum::<f64>() / part.len() as f64
        })
        .collect()
}

struct Exploit {
    premier: f64,
    dernier: f64,
    victimes: HashSet<String>,
    victoire: bool,
}

fn exploits(evenements: &[Evenement]) -> Vec<Exploit> {
    let mut groupes: Vec<Exploit> = Vec::new();
    for e in evenements {
        if groupes.last().is_none_or(|g| e.t - g.dernier > 10.0) {
            groupes.push(Exploit { premier: e.t, dernier: e.t, victimes: HashSet::new(), victoire: false });
        }
        let g = groupes.last_mut().unwrap();
        g.dernier = e.t;
        if e.texte == "VICTOIRE" {
            g.victoire = true;
        } else {
            g.victimes.insert(e.texte.clone());
        }
    }
    groupes.sort_by_key(|g| std::cmp::Reverse((g.victoire, g.victimes.len())));
    groupes
}

pub fn choisir(rel: &str, duree: f64, s: &Signaux) -> Vec<Moment> {
    let moment = |debut: f64, fin: f64, raisons: &str| Moment {
        debut: debut.max(0.0),
        fin: fin.min(duree),
        raisons: raisons.to_string(),
    };
    if duree <= 25.0 {
        return vec![moment(0.0, duree, "clip court, en entier")];
    }
    let mut retenus: Vec<Moment> = Vec::new();
    for g in exploits(&s.evenements).iter().take(3) {
        let raison = if g.victoire { "victoire à l'écran" } else { "élimination à l'écran" };
        retenus.push(moment(g.premier - 7.0, g.dernier + 3.0, raison));
    }
    let libre = |retenus: &[Moment], d: f64, f: f64| retenus.iter().all(|m| f <= m.debut + 2.0 || d >= m.fin - 2.0);

    // un clip « DVR » est un enregistrement après coup : l'action est souvent juste avant la fin
    let apres_coup = rel.contains(".DVR.");
    if apres_coup && retenus.len() < 3 && libre(&retenus, duree - 12.0, duree) {
        retenus.push(moment(duree - 12.0, duree, "fin du clip"));
    }

    let n = s.son.len().max(s.mouvement.len());
    let complet = |v: &[f64]| {
        let mut r = rangs(v);
        r.resize(n, 0.0);
        r
    };
    let (son, choc, mouv) = (complet(&s.son), complet(&s.choc), complet(&s.mouvement));
    let brut: Vec<f64> = (0..n).map(|i| 0.4 * son[i] + 0.35 * choc[i] + 0.25 * mouv[i]).collect();
    let score = lisser(&brut, 4);
    let mut ordre: Vec<usize> = (0..n).collect();
    ordre.sort_by(|&a, &b| score[b].total_cmp(&score[a]));
    for i in ordre {
        if retenus.len() >= 3 {
            break;
        }
        let t = i as f64 * PAS;
        let (d, f) = ((t - 7.0).max(0.0), (t + 5.0).min(duree));
        if libre(&retenus, d, f) {
            retenus.push(moment(d, f, "son et mouvement"));
        }
    }
    retenus
}

pub fn signaux(rel: &str) -> std::io::Result<(f64, Signaux)> {
    let chemin = racine().join(rel);
    let duree = duree(&chemin).ok_or_else(|| std::io::Error::other("durée illisible"))?;
    let (son, choc) = audio(&chemin)?;
    let (mouvement, evenements) = if duree <= 25.0 { (Vec::new(), Vec::new()) } else { image(&chemin, jeu(rel))? };
    if duree > 25.0 && mouvement.is_empty() {
        return Err(std::io::Error::other("vidéo illisible"));
    }
    Ok((duree, Signaux { son, choc, mouvement, evenements }))
}

pub fn analyser(rel: &str, bavard: bool) -> std::io::Result<Analyse> {
    let (duree, s) = signaux(rel)?;
    if bavard {
        for e in &s.evenements {
            println!("    {:7.1} s  {}", e.t, e.texte);
        }
    }
    let a = Analyse { clip: rel.to_string(), duree, moments: choisir(rel, duree, &s) };
    ecrire_analyse(&a)?;
    Ok(a)
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn elimination_d_abord_puis_fin() {
        let s = Signaux {
            son: vec![0.0; 200],
            choc: vec![0.0; 200],
            mouvement: vec![0.0; 200],
            evenements: vec![Evenement { t: 30.0, texte: "A".into() }],
        };
        let m = choisir("Valorant/x.DVR.mp4", 100.0, &s);
        assert_eq!(m.len(), 3);
        assert!(m[0].debut < 30.0 && m[0].fin > 30.0);
        assert_eq!(m[1].raisons, "fin du clip");
    }
}
