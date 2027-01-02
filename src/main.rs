mod analyse;
mod choix;
mod commun;
mod lecture;
mod mesure;
mod serveur;

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::io::Write;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use commun::*;

const AIDE: &str = "tri-clips                 ouvre la page de tri
tri-clips analyser [--refaire | --perimes] [--limite N] [CLIP…]
tri-clips etat            clips analysés et choix faits
tri-clips mesurer VERITE [--frais]  compare les moments proposés aux vrais (tools/verite.tsv)
tri-clips vider [--oui]   efface la corbeille de plus de 30 jours
tri-clips servir          le serveur de la page seul";

fn avancement(fait: usize, total: usize, texte: &str) {
    if let Some(f) = env::var_os("CALCUL_AVANCEMENT") {
        let _ = fs::write(f, format!("{fait} {total} ? {texte}\n"));
    }
}

fn analyser(args: &[String]) -> std::io::Result<()> {
    let (mut refaire, mut perimes, mut limite, mut voulus) = (false, false, usize::MAX, Vec::new());
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--refaire" => refaire = true,
            "--perimes" => perimes = true,
            "--limite" => limite = it.next().and_then(|v| v.parse().ok()).unwrap_or(0),
            clip => voulus.push(clip.to_string()),
        }
    }
    let precis = !voulus.is_empty();
    let mut clips = if precis { voulus } else { lister() };
    if perimes {
        // les jeux dont on lit l'écran, analysés avant cette version du programme ; reprend où il en était
        let version = env::current_exe()?.metadata()?.modified()?;
        clips.retain(|c| {
            !lecture::zones(jeu(c)).is_empty()
                && fichier_analyse(c).metadata().and_then(|m| m.modified()).map_or(true, |m| m < version)
        });
    } else if !refaire && !precis {
        clips.retain(|c| lire_analyse(c).is_none());
    }
    clips.truncate(limite);
    let total = clips.len();
    let mut rates = 0;
    for (i, rel) in clips.iter().enumerate() {
        avancement(i, total, "clips analysés");
        let debut = Instant::now();
        match analyse::analyser(rel, precis) {
            Ok(a) => {
                println!("[{}/{total}] {rel} : {:.0} s, analysé en {:.1} s", i + 1, a.duree, debut.elapsed().as_secs_f64());
                if precis {
                    for m in &a.moments {
                        println!("    {:7.1} → {:7.1}  {}", m.debut, m.fin, m.raisons);
                    }
                }
            }
            Err(e) => {
                rates += 1;
                eprintln!("[{}/{total}] {rel} : {e}", i + 1);
            }
        }
    }
    avancement(total, total, "clips analysés");
    if rates > 0 {
        eprintln!("{rates} clips pas analysés.");
    }
    Ok(())
}

fn etat() {
    let clips = lister();
    let analyses = clips.iter().filter(|c| lire_analyse(c).is_some()).count();
    println!("{analyses} clips analysés sur {}", clips.len());
    let mut compte: BTreeMap<String, usize> = BTreeMap::new();
    for statut in choix::statuts().into_values() {
        *compte.entry(statut).or_default() += 1;
    }
    for (statut, n) in compte {
        println!("  {statut} : {n}");
    }
}

fn joignable() -> bool {
    std::net::TcpStream::connect_timeout(&([127, 0, 0, 1], serveur::PORT).into(), Duration::from_millis(300)).is_ok()
}

// lance sans attendre, et le programme survit à la fermeture du terminal
fn detacher(commande: &mut Command) -> std::io::Result<()> {
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(commande, 0);
    // DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(commande, 0x8 | 0x200);
    commande.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
    Ok(())
}

fn afficher(adresse: &str) -> std::io::Result<()> {
    if cfg!(windows) {
        detacher(Command::new("rundll32").args(["url.dll,FileProtocolHandler", adresse]))
    } else if cfg!(target_os = "macos") {
        detacher(Command::new("open").arg(adresse))
    } else {
        detacher(Command::new("helium-browser").arg(format!("--app={adresse}")))
            .or_else(|_| detacher(Command::new("xdg-open").arg(adresse)))
    }
}

fn ouvrir() -> std::io::Result<()> {
    if !joignable() {
        detacher(Command::new(env::current_exe()?).arg("servir"))?;
        for _ in 0..100 {
            if joignable() {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    afficher(&format!("http://127.0.0.1:{}/", serveur::PORT))
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let resultat = match args.first().map(String::as_str) {
        None => ouvrir(),
        Some("servir") => serveur::lancer(20),
        Some("analyser") => analyser(&args[1..]),
        Some("etat") => {
            etat();
            Ok(())
        }
        Some("mesurer") if args.len() >= 2 => mesure::mesurer(&args[1], args.iter().any(|a| a == "--frais")),
        Some("vider") => choix::vider(args.iter().any(|a| a == "--oui")),
        _ => writeln!(std::io::stdout(), "{AIDE}"),
    };
    if let Err(e) = resultat {
        eprintln!("tri-clips : {e}");
        std::process::exit(1);
    }
}
