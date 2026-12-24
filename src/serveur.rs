use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use crate::choix;
use crate::commun::*;

pub const PORT: u16 = 47821;
const PAGE: &str = include_str!("page.html");

struct Etat {
    clips: Vec<String>,
    verrou: Mutex<()>,
    vu: AtomicU64,
}

fn json(s: &str) -> String {
    let mut r = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => r.push_str("\\\""),
            '\\' => r.push_str("\\\\"),
            c if (c as u32) < 32 => r.push_str(&format!("\\u{:04x}", c as u32)),
            c => r.push(c),
        }
    }
    r + "\""
}

fn liste(etat: &Etat) -> String {
    let statuts = choix::statuts();
    let mut clips = Vec::new();
    for (id, rel) in etat.clips.iter().enumerate() {
        let Some(a) = lire_analyse(rel) else { continue };
        let statut = statuts.get(rel).map(String::as_str).unwrap_or("");
        if statut != "jeter" && !racine().join(rel).is_file() {
            continue;
        }
        let moments: Vec<String> = a
            .moments
            .iter()
            .map(|m| format!("{{\"d\":{:.2},\"f\":{:.2},\"r\":{}}}", m.debut, m.fin, json(&m.raisons)))
            .collect();
        clips.push(format!(
            "{{\"id\":{id},\"jeu\":{},\"nom\":{},\"duree\":{:.2},\"statut\":{},\"moments\":[{}]}}",
            json(jeu(rel)),
            json(rel.rsplit('/').next().unwrap_or(rel)),
            a.duree,
            json(statut),
            moments.join(",")
        ));
    }
    format!("{{\"total\":{},\"clips\":[{}]}}", etat.clips.len(), clips.join(","))
}

fn repondre(flux: &mut TcpStream, code: &str, genre: &str, corps: &[u8]) -> std::io::Result<()> {
    write!(
        flux,
        "HTTP/1.1 {code}\r\nContent-Type: {genre}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        corps.len()
    )?;
    flux.write_all(corps)
}

fn video(flux: &mut TcpStream, rel: &str, plage: Option<&str>) -> std::io::Result<()> {
    let mut f = File::open(racine().join(rel))?;
    let taille = f.metadata()?.len();
    let mut debut = 0;
    let mut fin = taille.saturating_sub(1);
    if let Some((a, b)) = plage.and_then(|p| p.strip_prefix("bytes=")).and_then(|p| p.split_once('-')) {
        if let Ok(a) = a.parse() {
            debut = a;
            if let Ok(b) = b.parse::<u64>() {
                fin = fin.min(b);
            }
        } else if let Ok(n) = b.parse::<u64>() {
            debut = taille.saturating_sub(n);
        }
    }
    if debut > fin {
        return repondre(flux, "416 Range Not Satisfiable", "text/plain", b"");
    }
    let genre = if rel.to_lowercase().ends_with(".mkv") { "video/x-matroska" } else { "video/mp4" };
    let code = if plage.is_some() { "206 Partial Content" } else { "200 OK" };
    write!(
        flux,
        "HTTP/1.1 {code}\r\nContent-Type: {genre}\r\nAccept-Ranges: bytes\r\nContent-Length: {}\r\nContent-Range: bytes {debut}-{fin}/{taille}\r\nConnection: close\r\n\r\n",
        fin - debut + 1
    )?;
    f.seek(SeekFrom::Start(debut))?;
    std::io::copy(&mut f.take(fin - debut + 1), flux)?;
    Ok(())
}

fn champ<'a>(corps: &'a str, nom: &str) -> Option<&'a str> {
    corps.split('&').filter_map(|p| p.split_once('=')).find(|(k, _)| *k == nom).map(|(_, v)| v)
}

fn servir(mut flux: TcpStream, etat: &Etat) -> std::io::Result<()> {
    flux.set_read_timeout(Some(Duration::from_secs(10)))?;
    let mut lecteur = BufReader::new(flux.try_clone()?);
    let mut ligne = String::new();
    lecteur.by_ref().take(4096).read_line(&mut ligne)?;
    let mut mots = ligne.split_whitespace();
    let (methode, chemin) = (mots.next().unwrap_or("").to_string(), mots.next().unwrap_or("").to_string());
    let (mut hote, mut plage, mut longueur, mut de_la_page) = (String::new(), None, 0usize, false);
    for _ in 0..64 {
        let mut l = String::new();
        lecteur.by_ref().take(8192).read_line(&mut l)?;
        let Some((nom, valeur)) = l.trim_end().split_once(':') else { break };
        let valeur = valeur.trim().to_string();
        match nom.to_ascii_lowercase().as_str() {
            "host" => hote = valeur,
            "range" => plage = Some(valeur),
            "content-length" => longueur = valeur.parse().unwrap_or(0),
            "x-tri-clips" => de_la_page = true,
            _ => {}
        }
    }
    // refuse un site web qui viserait ce serveur local
    if hote != format!("127.0.0.1:{PORT}") {
        return repondre(&mut flux, "403 Forbidden", "text/plain", b"");
    }
    etat.vu.store(maintenant(), Ordering::Relaxed);
    let route = chemin.split('?').next().unwrap_or("");
    match (methode.as_str(), route) {
        ("GET", "/") => repondre(&mut flux, "200 OK", "text/html; charset=utf-8", PAGE.as_bytes()),
        ("GET", "/clips") => repondre(&mut flux, "200 OK", "application/json", liste(etat).as_bytes()),
        ("GET", r) if r.starts_with("/video/") => {
            match r[7..].parse::<usize>().ok().and_then(|i| etat.clips.get(i)) {
                Some(rel) if racine().join(rel).is_file() => video(&mut flux, rel, plage.as_deref()),
                _ => repondre(&mut flux, "404 Not Found", "text/plain", b""),
            }
        }
        ("POST", "/choix") if de_la_page => {
            let mut corps = vec![0; longueur.min(1024)];
            lecteur.read_exact(&mut corps)?;
            let corps = String::from_utf8_lossy(&corps).into_owned();
            let _seul = etat.verrou.lock().unwrap_or_else(|e| e.into_inner());
            let action = champ(&corps, "action").unwrap_or("");
            let fait = if action == "annuler" {
                choix::annuler().map(|_| ())
            } else {
                let rel = champ(&corps, "id").and_then(|v| v.parse::<usize>().ok()).and_then(|i| etat.clips.get(i));
                let numero = champ(&corps, "moment").and_then(|v| v.parse().ok()).unwrap_or(0);
                match rel {
                    Some(rel) => choix::faire(action, rel, numero),
                    None => Err(std::io::Error::other("clip inconnu")),
                }
            };
            match fait {
                Ok(()) => repondre(&mut flux, "200 OK", "text/plain", b"ok"),
                Err(e) => repondre(&mut flux, "409 Conflict", "text/plain; charset=utf-8", e.to_string().as_bytes()),
            }
        }
        _ => repondre(&mut flux, "404 Not Found", "text/plain", b""),
    }
}

fn clips_connus() -> Vec<String> {
    let mut clips = lister();
    // les clips jetés restent dans la liste pour pouvoir annuler
    for c in choix::lire() {
        if c.action == "jeter" && !clips.contains(&c.clip) {
            clips.push(c.clip);
        }
    }
    let exploit = |rel: &str| lire_analyse(rel).is_some_and(|a| a.moments.iter().any(|m| m.raisons.ends_with("à l'écran")));
    clips.sort_by_cached_key(|r| (!exploit(r), r.clone()));
    clips
}

pub fn lancer(attente_min: u64) -> std::io::Result<()> {
    let ecoute = TcpListener::bind(("127.0.0.1", PORT))?;
    let etat = Arc::new(Etat { clips: clips_connus(), verrou: Mutex::new(()), vu: AtomicU64::new(maintenant()) });
    println!("Page : http://127.0.0.1:{PORT}/  (s'arrête seule après {attente_min} min sans page ouverte)");
    let garde = etat.clone();
    thread::spawn(move || {
        loop {
            thread::sleep(Duration::from_secs(30));
            if maintenant() - garde.vu.load(Ordering::Relaxed) > attente_min * 60 {
                let _fini = garde.verrou.lock();
                std::process::exit(0);
            }
        }
    });
    for flux in ecoute.incoming().flatten() {
        let etat = etat.clone();
        thread::spawn(move || {
            let _ = servir(flux, &etat);
        });
    }
    Ok(())
}
