use std::collections::HashMap;
use std::fs;
use std::io::{Error, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::commun::*;

pub struct Choix {
    pub date: u64,
    pub action: String,
    pub clip: String,
    pub extrait: String,
    pub corbeille: String,
}

fn journal() -> PathBuf {
    donnees().join("choix.tsv")
}

pub fn lire() -> Vec<Choix> {
    let Ok(texte) = fs::read_to_string(journal()) else { return Vec::new() };
    let mut pile: Vec<Choix> = Vec::new();
    for ligne in texte.lines() {
        let c: Vec<&str> = ligne.split('\t').collect();
        let [date, action, clip, extrait, corbeille] = c.as_slice() else { continue };
        if *action == "annule" {
            pile.pop();
        } else {
            pile.push(Choix {
                date: date.parse().unwrap_or(0),
                action: action.to_string(),
                clip: clip.to_string(),
                extrait: extrait.to_string(),
                corbeille: corbeille.to_string(),
            });
        }
    }
    pile
}

pub fn statuts() -> HashMap<String, String> {
    lire().into_iter().map(|c| (c.clip, c.action)).collect()
}

fn noter(action: &str, clip: &str, extrait: &str, corbeille: &str) -> std::io::Result<()> {
    fs::create_dir_all(donnees())?;
    let mut f = fs::OpenOptions::new().create(true).append(true).open(journal())?;
    writeln!(f, "{}\t{action}\t{clip}\t{extrait}\t{corbeille}", maintenant())
}

fn libre(chemin: PathBuf) -> PathBuf {
    if !chemin.exists() {
        return chemin;
    }
    let tige = chemin.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let ext = chemin.extension().unwrap_or_default().to_string_lossy().into_owned();
    (2..)
        .map(|n| chemin.with_file_name(format!("{tige} ({n}).{ext}")))
        .find(|p| !p.exists())
        .unwrap()
}

fn relatif(p: &Path) -> String {
    p.strip_prefix(racine()).unwrap_or(p).to_string_lossy().into_owned()
}

fn extraire(rel: &str, m: &Moment) -> std::io::Result<PathBuf> {
    let source = racine().join(rel);
    let tige = source.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let ext = source.extension().unwrap_or_default().to_string_lossy().into_owned();
    let dossier = racine().join(GARDES).join(jeu(rel));
    fs::create_dir_all(&dossier)?;
    let s = m.debut as u64;
    let cible = libre(dossier.join(format!("{tige} - {}m{:02}.{ext}", s / 60, s % 60)));
    let fait = Command::new("ffmpeg")
        .args(["-v", "error", "-nostdin", "-n", "-ss"])
        .arg(format!("{:.2}", m.debut))
        .arg("-i")
        .arg(&source)
        .arg("-t")
        .arg(format!("{:.2}", m.fin - m.debut))
        .args(["-map", "0:v", "-map", "0:a?", "-c", "copy", "-avoid_negative_ts", "make_zero"])
        .arg(&cible)
        .status()?;
    if !fait.success() {
        return Err(Error::other("ffmpeg n'a pas pu copier le moment"));
    }
    Ok(cible)
}

fn jeter_fichier(rel: &str) -> std::io::Result<PathBuf> {
    let dossier = racine().join(CORBEILLE);
    fs::create_dir_all(&dossier)?;
    let source = racine().join(rel);
    let nom = source.file_name().ok_or_else(|| Error::other("nom vide"))?.to_string_lossy().into_owned();
    let cible = libre(dossier.join(format!("{}-{nom}", maintenant())));
    // renommer seulement : échoue plutôt que de copier vers un autre disque
    fs::rename(&source, &cible)?;
    Ok(cible)
}

pub fn faire(action: &str, rel: &str, numero: usize) -> std::io::Result<()> {
    if !racine().join(rel).is_file() {
        return Err(Error::other("ce clip n'est plus là"));
    }
    match action {
        "garder" => {
            let a = lire_analyse(rel).ok_or_else(|| Error::other("clip pas analysé"))?;
            let m = a.moments.get(numero).ok_or_else(|| Error::other("moment inconnu"))?;
            let extrait = extraire(rel, m)?;
            noter("garder", rel, &relatif(&extrait), "")
        }
        "jeter" => {
            let dans = jeter_fichier(rel)?;
            noter("jeter", rel, "", &relatif(&dans))
        }
        "plustard" => noter("plustard", rel, "", ""),
        _ => Err(Error::other("action inconnue")),
    }
}

pub fn annuler() -> std::io::Result<Option<String>> {
    let Some(dernier) = lire().pop() else { return Ok(None) };
    if !dernier.corbeille.is_empty() {
        let de = racine().join(&dernier.corbeille);
        let vers = racine().join(&dernier.clip);
        if vers.exists() {
            return Err(Error::other("un fichier a repris sa place"));
        }
        fs::rename(de, vers)?;
    }
    if !dernier.extrait.is_empty() {
        let extrait = racine().join(&dernier.extrait);
        if extrait.starts_with(racine().join(GARDES)) && extrait.is_file() {
            fs::remove_file(extrait)?;
        }
    }
    noter("annule", &dernier.clip, "", "")?;
    Ok(Some(dernier.clip))
}

fn vieux() -> Vec<PathBuf> {
    let limite = maintenant().saturating_sub(JOURS_CORBEILLE * 86400);
    lire()
        .into_iter()
        .filter(|c| c.action == "jeter" && c.date < limite && c.corbeille.starts_with(CORBEILLE))
        .map(|c| racine().join(c.corbeille))
        .filter(|p| p.is_file())
        .collect()
}

pub fn vider(vraiment: bool) -> std::io::Result<()> {
    let liste = vieux();
    let total: u64 = liste.iter().filter_map(|p| p.metadata().ok()).map(|m| m.len()).sum();
    for p in &liste {
        println!("{}", p.display());
        if vraiment {
            fs::remove_file(p)?;
        }
    }
    let go = total as f64 / 1e9;
    if vraiment {
        println!("{} clips effacés, {go:.1} Go rendus.", liste.len());
    } else {
        println!("{} clips jetés depuis plus de {JOURS_CORBEILLE} jours, {go:.1} Go.", liste.len());
        println!("Rien d'effacé. Pour les effacer : tri-clips vider --oui");
    }
    Ok(())
}
