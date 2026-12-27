# tri-clips

Repère les bons moments dans des clips de jeu, puis les trie à une touche. [English version](README.md)

<p align="center"><img src="docs/page.png" width="720" alt="Page de tri, montrée avec des vidéos d'essai générées"></p>

```sh
tri-clips analyser     # analyse les clips neufs, reprend où il s'était arrêté
tri-clips              # ouvre la page de tri (en local seulement)
```

- Trois moments au plus par clip, d'après le son, le mouvement et le texte lu à l'écran.
- À l'écran, il lit le compteur d'éliminations de Fortnite et le fil de Valorant (tes pseudos dans `TRI_CLIPS_PSEUDOS`). Les autres jeux ne sont pas fiables.
- Sur 7 clips jamais vus, un des trois moments était juste pour les 7. C'est un petit essai, Fortnite et Valorant seulement.
- **G** garde le moment (copie sans réencodage), **J** met le clip à la corbeille, **Z** annule. Rien n'est effacé sans `tri-clips vider --oui`. Rien n'est envoyé en ligne.

Les clips sont lus dans `~/Videos/clips`, ou `TRI_CLIPS_RACINE`.

## Installer

**Télécharger :** [dernière version](https://github.com/glime32/tri-clips/releases/latest), déjà compilé pour Linux x86-64.

```sh
git clone https://github.com/glime32/tri-clips
cd tri-clips
cargo build --release && install -Dm755 target/release/tri-clips ~/.local/bin/tri-clips
```

Il faut Linux, Rust, ffmpeg, et tesseract avec l'anglais et le français.
