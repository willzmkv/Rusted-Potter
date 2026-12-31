<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/rusted-potter-dark.svg">
  <img src="docs/assets/rusted-potter-light.svg" alt="Rusted Potter" width="520" />
</picture>

### Harry Potter and the Chamber of Secrets (Xbox, 2002) as a native Linux game

[![Platform](https://img.shields.io/badge/Linux-x86--64-e6bf62?style=for-the-badge&labelColor=181425&logo=linux&logoColor=white)](#-build-and-play)
[![Host](https://img.shields.io/badge/Host-Rust-ce7a3c?style=for-the-badge&labelColor=181425&logo=rust&logoColor=white)](rust/)
[![Renderer](https://img.shields.io/badge/Renderer-Vulkan-7f86d9?style=for-the-badge&labelColor=181425&logo=vulkan&logoColor=white)](rust/crates/hp2-gpu)
[![License: MIT](https://img.shields.io/badge/License-MIT-8e6524?style=for-the-badge&labelColor=181425)](LICENSE)
[![Support via LivePix](https://img.shields.io/badge/LivePix-Support_the_Project-32bcad?style=for-the-badge&labelColor=181425&logo=pix&logoColor=white)](https://livepix.gg/willzmkv)

[Build and Play](#-build-and-play) ·
[What This Fork Adds](#-what-this-fork-adds) ·
[Translate the Game](#-translate-the-game) ·
[Core Features](#-core-features) ·
[Keys](#%EF%B8%8F-keys) ·
[Troubleshooting](#%EF%B8%8F-troubleshooting) ·
[Credits](#-credits-and-licences)

</div>

---

**Rusted Potter** runs the original Xbox game on a Linux PC without an emulator. The game's x86 code is translated to
C and compiled (static recompilation), and a host written in Rust stands in for the console: window, Vulkan picture,
sound, pads and menus.

It is a fork of [Barthes-Recompiled/HP2-Recompiled](https://github.com/Barthes-Recompiled/HP2-Recompiled), the Windows
port, which is itself built on [MiddleDucky's port](#thank-you-middleducky). **On Windows, use theirs:** its launcher
and releases install that project, not this one.

> [!IMPORTANT]
> **No game code or game data is in this repository**, and there is no ready-made download. You need the files of your
> own Xbox disc; the build makes the game's code from your `default.xbe` on your own PC.

---

## 🏰 Build and Play

| | |
|---|---|
| **System** | 64-bit Linux, X11 or Wayland. Written and tested on Arch-based CachyOS only |
| **Graphics** | A card with a Vulkan driver |
| **Disc** | The Xbox files of the **USA** disc. The PAL disc is untested here |
| **Tools** | Git, GCC, CMake, Ninja, Python 3.11 or newer, Rust (stable) |
| **Libraries** | SDL2, libepoxy, OpenSSL, ALSA and udev, with their headers |

On Arch and its relatives:

```bash
sudo pacman -S --needed git gcc cmake ninja pkgconf python rustup sdl2-compat libepoxy openssl alsa-lib vulkan-icd-loader
rustup default stable
```

**1. Get the source, and put your disc's files in `game/`**, so that `game/default.xbe` exists. An `.iso` has to be
unpacked first, for example with [extract-xiso](https://github.com/XboxDev/extract-xiso).

```bash
git clone -b rust-linux https://github.com/willzmkv/Rusted-Potter.git
cd Rusted-Potter
```

**2. Make the game's code from your `default.xbe`.** About a minute.

```bash
python3 -m venv .venv && . .venv/bin/activate
pip install capstone
bash port/regen.sh
```

**3. Build.**

```bash
cmake -S . -B build-linux -G Ninja -DCMAKE_BUILD_TYPE=Release && ninja -C build-linux
cmake -S port/linux -B build-linux-gen -G Ninja -DCMAKE_BUILD_TYPE=Release && ninja -C build-linux-gen
(cd rust && cargo build --release -p hp2-bin --features link-xboxrecomp)
```

**4. Play.**

```bash
rust/target/release/hp2-bin
```

Settings are kept in `hpcos.toml` beside the program, saved games in `~/.local/share/xboxrecomp`. After a `git pull`,
repeat steps 2 and 3.

---

## ✨ What This Fork Adds

<table>
<tr>
<td width="50%" valign="top">

### 🌙 Menus of its own
- The title, the pause menu, the settings and the game's own pages share one look: midnight, gilt lines and parchment.
- Behind the title, Hogwarts at night with mist and a storm, and the Ford Anglia flying past. The models and sounds are
  read from your disc.
- The game's flags still wave in the language page.
- Everything works with keyboard, mouse and pad.

</td>
<td width="50%" valign="top">

### 🪄 Spells at hand
- The left button casts; **1** to **0** choose a spell, or what to throw.
- Spell and item signs redrawn as vectors, sharp at any size, in the game's own colours.
- The other flat pictures too: Remembrall, crests, coins, match and challenge pieces, drawn by us. The foes' and people's pictures are painted anew after the game's own. The one still missing, Harry on the map, is read from your copy and restored to four times its size when the game starts, by a small neural network that comes with the port.
- Prompts show the key or button of whichever you last used.
- The HUD, the map and the inventory keep their shape in 16:9 and 21:9.

</td>
</tr>
<tr>
<td width="50%" valign="top">

### 🖼️ Picture
- Up to 4K and ultrawide, with MSAA, SMAA, FSR 1.0 and anisotropic filtering.
- Bloom, vignette, grain, warmth and other colour controls, all optional.
- **Natural textures** hides the repeating pattern of grass and stone.
- Made to hold sixty frames a second. The game moves one step a frame, so a PC that cannot keep up shows it in slow
  motion.

</td>
<td width="50%" valign="top">

### 📜 Words
- Subtitles and game texts in **Brazilian Portuguese**, when your disc's files have the `_BRA` folder: choose
  Brazil's flag on the game's page of languages. Or in [your own words](#-translate-the-game).
- Accents that the disc's font lacks are drawn all the same.
- The menus speak English and Portuguese.
- At the Burrow, Harry wears a jumper of his own.

</td>
</tr>
</table>

---

## 📖 Translate the Game

```bash
python3 tools/texts/edit.py
```

opens the game's 3,827 texts in your browser: **who speaks on the left, the line on the right**, with the English and
Portuguese of your own files above the box for yours. Search them, pick one speaker, or show only what is still
missing.

What you type is saved to `textos.toml`, beside the settings. Set **Settings → System → Game texts** to **Yours**,
and the game follows the file while it runs. A text left blank stays in Portuguese, or in English where
your files have none. The voices do not change.

Most speakers come from the names of the game's voice files. Some are guesses, marked as such, and can be corrected in
the page.

---

## 🎮 Core Features

- **Screen:** windowed, borderless or fullscreen; 4:3, 16:9, 21:9, 32:9 or stretched; field of view.
- **Sound:** stereo or 5.1, through PipeWire or ALSA.
- **Controls:** every key can be changed, and pad buttons too; deadzones, sensitivity, vibration, mouse camera.
- **Accessibility:** colour-blind filters, larger menus, button hints.
- **Quicker play:** skip the opening logos, and hold a key to run through a cutscene.

---

## ⌨️ Keys

| Key | Action |
|---|---|
| **W A S D** | Walk |
| **Mouse** | Camera |
| **Left button** | Cast the chosen spell |
| **1** to **0** | Choose a spell, Stink Pellets or Balloons |
| **Space** | Talk, use, confirm |
| **Tab** | Remembrall: map, tasks and inventory |
| **Esc** | Pause; hold it to skip a cutscene |
| **F10** | Settings, at any time |

These are the defaults; change them in **Settings → Controls**.

---

## 🛠️ Troubleshooting

<details>
<summary><b>Common problems</b></summary>

<br />

| Problem | What to do |
|---|---|
| `no default.xbe at …` | Your disc's files are not in `game/`, or are still inside the `.iso`. |
| `No module named 'capstone'` | Run `. .venv/bin/activate` in this terminal, then `bash port/regen.sh` again. |
| It stops and lists SHA-1s | Your `default.xbe` is neither the USA nor the PAL one. |
| A wrong picture or a crash | Start it with `RUST_LOG=info rust/target/release/hp2-bin 2> log.txt` and send `log.txt` with your report. |
| Portuguese is chosen, but the game is in English | Your files have no `_BRA` folder. |

Problems with this fork go to [its own issues](https://github.com/willzmkv/Rusted-Potter/issues), not to the projects it comes from.

</details>

---

## 🧑‍💻 For Developers

| Where | What |
|---|---|
| `rust/crates/hp2-bin` | Window, main loop, bridge to the game |
| `rust/crates/hp2-gpu` | The Xbox graphics chip on Vulkan (wgpu), effects, the title's scene |
| `rust/crates/hp2-ui` | Menus, HUD, prompts |
| `rust/crates/hp2-audio`, `hp2-input`, `hp2-config` | Sound, pads and keys, settings |
| `port/linux` | The hand-written C that takes over parts of the game on Linux |
| `src`, `tools` | The recompilation toolkit, [xboxrecomp](README.xboxrecomp.md) |

Tests: `(cd rust && cargo test)` and `python3 -m unittest discover tools/texts`. How the port works inside is in
[port/HOW_IT_WORKS.txt](port/HOW_IT_WORKS.txt), and how the code is regenerated in
[port/DEVELOPING.md](port/DEVELOPING.md); both were written for the Windows port.

---

## ☕ Support the Project

This fork is made in free time. If it brought you good memories, you can support it through **LivePix**:

<div align="center">

[![Support via LivePix](https://img.shields.io/badge/Support_via_LivePix-PIX-32bcad?style=for-the-badge&labelColor=181425&logo=pix&logoColor=white)](https://livepix.gg/willzmkv)

</div>

---

## Thank you, MiddleDucky

The Windows port this fork starts from exists only because of **[MiddleDucky](https://github.com/MiddleDucky)**, who
made the port itself: the recompilation, the renderer work, the launcher, and every fix and option in
[HP-COS-Xbox-Recomp](https://github.com/MiddleDucky/HP-COS-Xbox-Recomp). Everything here is built on that work,
and each upstream release (v0.2.0 most recently, with its open Hogwarts grounds and broom landing) is merged in
with gratitude. Thank you, MiddleDucky, for bringing this game to the PC and for sharing it so generously. Barthes
Recompiled's fork adds a few things on top (the PAL disc, settings pages inside the game, cutscene and logo skips, and
soon Archipelago). If you enjoy this port, go and star MiddleDucky's repositories: it is their work you are playing.

## 💖 Credits and Licences

The port's own code is MIT licensed, © 2026 MiddleDucky ([LICENSE](LICENSE)). The parts below keep their own
licences and copyright.

* **Rusted Potter**, the Linux host in Rust, its menus, HUD and translation page: [willzmkv](https://github.com/willzmkv).
* **[HP2-Recompiled](https://github.com/Barthes-Recompiled/HP2-Recompiled)** by Barthes Recompiled — the port this is a
  fork of: the PAL disc, the settings pages, and the cutscene and logo skips.
* **xboxrecomp** — the static recompilation toolkit this port is built on (runtime, kernel layer, pipeline),
  MIT, by sp00nz. Its own readme: [README.xboxrecomp.md](README.xboxrecomp.md); licence
  [LICENSES/xboxrecomp-MIT.txt](LICENSES/xboxrecomp-MIT.txt); third-party parts (including LGPL code from xemu) in
  [NOTICE](NOTICE) and [LICENSES/](LICENSES/).
* **The Direct3D 12 renderer** by TGP482 and Joshhhuaaa — the D3D8-to-Direct3D 12 renderer the port's graphics
  are based on, MIT ([port/src/renderer/LICENSE](port/src/renderer/LICENSE), [port/NOTICE](port/NOTICE)).
* **Cinzel** and **Crimson Text**, the menus' fonts, under the SIL Open Font License
  ([OFL.txt](rust/crates/hp2-ui/assets/fonts/OFL.txt)).
* **[Qwen-Image-Edit](https://huggingface.co/Qwen/Qwen-Image-Edit-2511)** and ChatGPT, which willzmkv used to paint the foes and people
  (`foe-*.png`, `dumbledore.png`, `hooch.png`, `merlin.png`).
* **[Real-ESRGAN](https://github.com/xinntao/Real-ESRGAN)**'s `realesr-general-x4v3` weights, which restore the game's small
  picture of Harry on the map, BSD 3-Clause, by Xintao Wang ([licence](LICENSES/Real-ESRGAN-BSD-3-Clause.txt)).
* **The lion and the eagle** of the crests are from
  [Coat of arms of Hogwarts](https://commons.wikimedia.org/wiki/File:Coat_of_arms_of_Hogwarts.svg) by Peeperman, taken out
  of the arms and recoloured, CC BY-SA 4.0 ([licence](LICENSES/CC-BY-SA-4.0.txt)). So are the drawings with them in:
  `lion.svg` and `eagle*.svg` in `tools/icons/mascots`; the Gryffindor and Ravenclaw shields, Ravenclaw's
  medal and coin, `two-houses.svg` and `hogwarts.svg` in `rust/crates/hp2-ui/assets/art`. The school's arms, the badger
  and the snake are willzmkv's, and so is the model of the Snitch that `racing-snitch.png`, `snitch.png` and `cup.png` are drawn from.
* **Uncial Antiqua** by Astigmatic, the letters on the Sickle (`sickle.png`), SIL Open Font License.
* **Dear ImGui** (MIT, port/third_party/imgui) and **SMAA** (MIT, Jorge Jimenez et al.).

### Thanks

These projects were references for hardware behaviour, XDK details or fixes
(no code taken unless listed above):

* [xemu](https://github.com/xemu-project/xemu) — Xbox hardware behaviour; the APU code listed in NOTICE
* [XbSymbolDatabase](https://github.com/Cxbx-Reloaded/XbSymbolDatabase) — XDK function addresses
* [Cxbx-Reloaded](https://github.com/Cxbx-Reloaded/Cxbx-Reloaded) and [xboxdevwiki](https://xboxdevwiki.net) — kernel and hardware reference
* [DefJamFFNY-recomp](https://github.com/vyanhursky/DefJamFFNY-recomp) — single-core guest thread pinning
* [Unicorn Engine](https://github.com/unicorn-engine/unicorn) — the debug-only difftest build

*Harry Potter* and all related names and artwork are trademarks of and © Warner Bros. Entertainment Inc. The game
is © Electronic Arts. This is an unofficial fan project, not affiliated with or endorsed by Warner Bros.,
Electronic Arts or Microsoft.

This project has been aided by Claude Code.
