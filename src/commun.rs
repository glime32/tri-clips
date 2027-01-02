use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const CORBEILLE: &str = ".corbeille-tri-clips";
pub const GARDES: &str = "Bons moments";
pub const JOURS_CORBEILLE: u64 = 30;

const EXCLUS: &[&str] = &[
    "$RECYCLE.BIN",
    "System Volume Information",
    "SteamLibrary",
    "journaux",
    "projet",
    "anglais",
    "replay_cache",
    "depuis-ssd",
    CORBEILLE,
    GARDES,
];

fn maison() -> PathBuf {
    PathBuf::from(env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap_or_default())
}

pub fn racine() -> PathBuf {
    env::var_os("TRI_CLIPS_RACINE").map(PathBuf::from).unwrap_or_else(|| maison().join("Videos").join("clips"))
}

pub fn donnees() -> PathBuf {
    env::var_os("TRI_CLIPS_DONNEES").map(PathBuf::from).unwrap_or_else(|| {
        match env::var_os("LOCALAPPDATA").filter(|_| cfg!(windows)) {
            Some(d) => PathBuf::from(d).join("tri-clips"),
            None => maison().join(".local/share/tri-clips"),
        }
    })
}

// les noms de clips gardent des « / », sous Windows aussi
pub fn en_barres(chemin: &str) -> String {
    if cfg!(windows) { chemin.replace('\\', "/") } else { chemin.to_string() }
}

// l'installeur Windows de tesseract ne l'ajoute pas au PATH
pub fn tesseract() -> PathBuf {
    env::var_os("ProgramFiles")
        .map(|d| PathBuf::from(d).join("Tesseract-OCR").join("tesseract.exe"))
        .filter(|p| cfg!(windows) && p.is_file())
        .unwrap_or_else(|| "tesseract".into())
}

pub fn maintenant() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn lister() -> Vec<String> {
    let base = racine();
    let mut clips = Vec::new();
    parcourir(&base, &base, &mut clips);
    clips.sort();
    clips
}

fn parcourir(base: &Path, dossier: &Path, clips: &mut Vec<String>) {
    let Ok(entrees) = fs::read_dir(dossier) else { return };
    for e in entrees.flatten() {
        let nom = e.file_name().to_string_lossy().into_owned();
        let Ok(genre) = e.file_type() else { continue };
        if genre.is_dir() {
            if !EXCLUS.contains(&nom.as_str()) && !nom.starts_with("sauvegarde-") {
                parcourir(base, &e.path(), clips);
            }
        } else if genre.is_file() {
            let bas = nom.to_lowercase();
            if [".mp4", ".mkv", ".mov"].iter().any(|x| bas.ends_with(x))
                && let Ok(rel) = e.path().strip_prefix(base)
                && let Some(rel) = rel.to_str()
                && !rel.contains(['\t', '\n'])
            {
                clips.push(en_barres(rel));
            }
        }
    }
}

pub fn jeu(rel: &str) -> &str {
    match rel.split_once('/') {
        Some((dossier, _)) => dossier,
        None => "Sans dossier",
    }
}

pub fn cle(rel: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for o in rel.bytes() {
        h = (h ^ o as u64).wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

#[derive(Clone)]
pub struct Moment {
    pub debut: f64,
    pub fin: f64,
    pub raisons: String,
}

pub struct Analyse {
    pub clip: String,
    pub duree: f64,
    pub moments: Vec<Moment>,
}

pub fn fichier_analyse(rel: &str) -> PathBuf {
    donnees().join("analyses").join(format!("{}.tsv", cle(rel)))
}

pub fn lire_analyse(rel: &str) -> Option<Analyse> {
    let texte = fs::read_to_string(fichier_analyse(rel)).ok()?;
    let mut a = Analyse { clip: rel.to_string(), duree: 0.0, moments: Vec::new() };
    for ligne in texte.lines() {
        let c: Vec<&str> = ligne.split('\t').collect();
        match c.as_slice() {
            ["clip", _, duree] => a.duree = duree.parse().ok()?,
            ["moment", d, f, raisons] => a.moments.push(Moment {
                debut: d.parse().ok()?,
                fin: f.parse().ok()?,
                raisons: raisons.to_string(),
            }),
            _ => {}
        }
    }
    Some(a)
}

pub fn ecrire_analyse(a: &Analyse) -> std::io::Result<()> {
    let chemin = fichier_analyse(&a.clip);
    fs::create_dir_all(chemin.parent().unwrap())?;
    let mut texte = format!("clip\t{}\t{:.2}\n", a.clip, a.duree);
    for m in &a.moments {
        texte += &format!("moment\t{:.2}\t{:.2}\t{}\n", m.debut, m.fin, m.raisons);
    }
    let tmp = chemin.with_extension("tmp");
    fs::write(&tmp, texte)?;
    fs::rename(tmp, chemin)
}

pub fn duree(chemin: &Path) -> Option<f64> {
    let sortie = Command::new("ffprobe")
        .args(["-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0"])
        .arg(chemin)
        .output()
        .ok()?;
    String::from_utf8_lossy(&sortie.stdout).trim().parse().ok()
}
