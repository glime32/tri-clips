use std::env;
use std::fs;

use crate::analyse::{self, Signaux};
use crate::commun::*;
use crate::lecture::Evenement;

// les signaux sont gardés pour essayer d'autres réglages sans relire les vidéos
fn signaux(rel: &str, frais: bool) -> std::io::Result<(f64, Signaux)> {
    let chemin = donnees().join("signaux").join(format!("{}.tsv", cle(rel)));
    if !frais && let Ok(texte) = fs::read_to_string(&chemin) {
        let mut s = Signaux { son: Vec::new(), choc: Vec::new(), mouvement: Vec::new(), evenements: Vec::new() };
        let mut duree = 0.0;
        let nombres = |v: &str| v.split(' ').filter_map(|x| x.parse().ok()).collect::<Vec<f64>>();
        for ligne in texte.lines() {
            match ligne.split('\t').collect::<Vec<_>>().as_slice() {
                ["duree", v] => duree = v.parse().unwrap_or(0.0),
                ["son", v] => s.son = nombres(v),
                ["choc", v] => s.choc = nombres(v),
                ["mouvement", v] => s.mouvement = nombres(v),
                ["evenement", t, texte] => {
                    s.evenements.push(Evenement { t: t.parse().unwrap_or(0.0), texte: texte.to_string() })
                }
                _ => {}
            }
        }
        return Ok((duree, s));
    }
    let (duree, s) = analyse::signaux(rel)?;
    let ligne = |v: &[f64]| v.iter().map(|x| format!("{x:.2}")).collect::<Vec<_>>().join(" ");
    let mut texte = format!(
        "duree\t{duree}\nson\t{}\nchoc\t{}\nmouvement\t{}\n",
        ligne(&s.son),
        ligne(&s.choc),
        ligne(&s.mouvement)
    );
    for e in &s.evenements {
        texte += &format!("evenement\t{}\t{}\n", e.t, e.texte);
    }
    fs::create_dir_all(chemin.parent().unwrap())?;
    fs::write(chemin, texte)?;
    Ok((duree, s))
}

pub fn mesurer(fichier: &str, frais: bool) -> std::io::Result<()> {
    let texte = fs::read_to_string(fichier)?;
    let lignes: Vec<(&str, Vec<f64>)> = texte
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| l.split_once('\t'))
        .map(|(rel, t)| (rel, t.split(',').filter_map(|x| x.trim().parse().ok()).collect()))
        .collect();
    let (mut n, mut rien, mut son, mut fin, mut premier, mut trois) = (0, 0, 0, 0, 0, 0);
    let (mut evenements, mut couverts, mut proposes, mut justes) = (0, 0, 0, 0);
    for (i, (rel, vrais)) in lignes.iter().enumerate() {
        if let Some(f) = env::var_os("CALCUL_AVANCEMENT") {
            let _ = fs::write(f, format!("{i} {} ? clips mesurés\n", lignes.len()));
        }
        if vrais.is_empty() {
            rien += 1;
            continue;
        }
        let (duree, s) = match signaux(rel, frais) {
            Ok(x) => x,
            Err(e) => {
                eprintln!("{rel} : {e}");
                continue;
            }
        };
        let moments = analyse::choisir(rel, duree, &s);
        let dedans = |m: &Moment| vrais.iter().any(|t| m.debut <= *t && *t <= m.fin);
        let pic = s.son.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).map_or(0.0, |(i, _)| i as f64 * 0.5);
        let (a, b) = (moments.first().is_some_and(dedans), moments.iter().any(dedans));
        let pris = vrais.iter().filter(|t| moments.iter().any(|m| m.debut <= **t && **t <= m.fin)).count();
        n += 1;
        son += vrais.iter().any(|t| (pic - 7.0..=pic + 5.0).contains(t)) as usize;
        fin += vrais.iter().any(|t| *t >= duree - 12.0) as usize;
        premier += a as usize;
        trois += b as usize;
        evenements += vrais.len();
        couverts += pris;
        proposes += moments.len();
        justes += moments.iter().filter(|m| dedans(m)).count();
        println!(
            "{} {rel} : {pris}/{} vrais moments, {} textes lus",
            if a { "1er " } else if b { "oui " } else { "non " },
            vrais.len(),
            s.evenements.len()
        );
    }
    println!("Sur {n} clips avec un vrai moment ({rien} sans, écartés) :");
    println!("  son le plus fort seul : {son}");
    println!("  12 dernières secondes : {fin}");
    println!("  premier moment proposé : {premier}");
    println!("  un des moments proposés : {trois}");
    println!("  vrais moments retrouvés : {couverts} sur {evenements}");
    println!("  moments proposés justes : {justes} sur {proposes}");
    Ok(())
}
