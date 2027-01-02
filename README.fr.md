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

**Télécharger :** [dernière version](https://github.com/glime32/tri-clips/releases/latest), pour Linux et Windows x86-64. Il faut ffmpeg (avec ffprobe) et tesseract avec les données anglaises.

Depuis les sources (Linux ou macOS, Rust 1.88 ou plus) :

```sh
cargo install --git https://github.com/glime32/tri-clips
```

Avec Nix : `nix run github:glime32/tri-clips`.

Sous Windows :

```powershell
winget install Gyan.FFmpeg UB-Mannheim.TesseractOCR
```

puis décompresse le téléchargement et lance `tri-clips.exe` dans un terminal. Les clips sont lus dans `Videos\clips` de ton dossier utilisateur.
