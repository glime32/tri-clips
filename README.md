# tri-clips

Finds the good moments in game clips, then lets you sort them one key at a time. [Version française](README.fr.md)

<p align="center"><img src="docs/page.png" width="720" alt="Sorting page, shown with generated test videos"></p>

```sh
tri-clips analyser     # analyse new clips, picks up where it stopped
tri-clips              # open the sorting page (local only)
```

- Up to three moments per clip, from sound, picture movement and text read on screen.
- On screen it reads the Fortnite elimination counter and the Valorant kill feed (set your names in `TRI_CLIPS_PSEUDOS`). Other games are not reliable.
- On 7 clips it had never seen, one of the three moments was right for all 7. That is a small test, Fortnite and Valorant only.
- **G** keeps the moment (copied without re-encoding), **J** moves the clip to a bin, **Z** undoes. Nothing is deleted unless you run `tri-clips vider --oui`. Nothing is uploaded.

Clips are read from `~/Videos/clips`, or `TRI_CLIPS_RACINE`. The interface is in French.

## Install

**Download:** [latest release](https://github.com/glime32/tri-clips/releases/latest), for Linux and Windows x86-64. You need ffmpeg (with ffprobe) and tesseract with English data.

From source (Linux or macOS, Rust 1.88 or newer):

```sh
cargo install --git https://github.com/glime32/tri-clips
```

With Nix: `nix run github:glime32/tri-clips`.

On Windows:

```powershell
winget install Gyan.FFmpeg UB-Mannheim.TesseractOCR
```

then unzip the download and run `tri-clips.exe` from a terminal. Clips are read from `Videos\clips` in your user folder.
