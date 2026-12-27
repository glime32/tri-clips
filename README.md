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

**Download:** [latest release](https://github.com/glime32/tri-clips/releases/latest), built for Linux x86-64.

```sh
git clone https://github.com/glime32/tri-clips
cd tri-clips
cargo build --release && install -Dm755 target/release/tri-clips ~/.local/bin/tri-clips
```

You need Linux, Rust, ffmpeg, and tesseract with English and French data.
