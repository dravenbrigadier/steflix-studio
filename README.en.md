<p align="center">
  <img src="docs/banner.jpg" alt="Steflix Studio" width="100%">
</p>

<p align="center">
  <a href="https://github.com/dravenbrigadier/steflix-studio/releases/latest"><img src="https://img.shields.io/github/v/release/dravenbrigadier/steflix-studio?style=for-the-badge&color=00f0ff&labelColor=0a0b14&label=release" alt="Release"></a>
  <a href="https://github.com/dravenbrigadier/steflix-studio/releases"><img src="https://img.shields.io/github/downloads/dravenbrigadier/steflix-studio/total?style=for-the-badge&color=ff2bd6&labelColor=0a0b14" alt="Download"></a>
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011-e8b64c?style=for-the-badge&labelColor=0a0b14&logo=windows&logoColor=white" alt="Windows 10 | 11">
  <img src="https://img.shields.io/badge/Rust-Tauri%202-00f0ff?style=for-the-badge&labelColor=0a0b14&logo=rust&logoColor=white" alt="Rust + Tauri 2">
  <a href="LICENSE"><img src="https://img.shields.io/github/license/dravenbrigadier/steflix-studio?style=for-the-badge&color=39ff9c&labelColor=0a0b14" alt="MIT license"></a>
</p>

<p align="center">
  <b>Windows video encoder written in Rust, with NVIDIA / Intel / AMD hardware acceleration</b><br>
  Inspired by StaxRip · 4K HDR → 1080p SDR · queue with result checking · profiles · multiplexer · merge two editions · optional local AI
</p>

<p align="center">
  <a href="https://github.com/dravenbrigadier/steflix-studio/releases/latest"><b>⬇ Download the latest version</b></a> ·
  <a href="#features">Features</a> ·
  <a href="#screenshots">Screenshots</a> ·
  <a href="#building-from-source">Build</a> ·
  🇮🇹 <a href="README.md">Italiano</a>
</p>

---

## At a glance

<table>
<tr>
<td width="50%" valign="top">

### ⚡ Fast on the GPU
NVEncC, QSVEncC and VCEEncC in direct mode: decoding, filtering and encoding stay on the GPU. A 2-hour 4K HDR remux becomes a 1080p HEVC in about 20 minutes on an RTX 5080.

</td>
<td width="50%" valign="top">

### 🎞️ 4K HDR and Dolby Vision
Keeps HDR10, HDR10+ and Dolby Vision, or converts them to SDR with libplacebo tone mapping. Black bars are cropped automatically.

</td>
</tr>
<tr>
<td valign="top">

### ✅ Result checking
Every final file is analysed: if an audio track, a subtitle or part of the movie is missing, the job is marked *"Completed with anomalies"*. If the encoder crashes, the job restarts by itself in safe mode.

</td>
<td valign="top">

### 🧩 Multiplexer and updates
Merges tracks from different files without re-encoding (like MKVToolNix). Updates codecs and plugins with one click and updates itself from GitHub Releases.

</td>
</tr>
</table>

## Screenshots

<table>
<tr>
<td width="50%"><a href="docs/screenshots/en/01-encoder.jpg"><img src="docs/screenshots/en/01-encoder.jpg" alt="Encoder choice"></a><p align="center"><sub><b>Encoder</b> · software, NVIDIA, Intel, AMD or copy</sub></p></td>
<td width="50%"><a href="docs/screenshots/en/04-queue.jpg"><img src="docs/screenshots/en/04-queue.jpg" alt="Queue with anomalies"></a><p align="center"><sub><b>Queue</b> · progress and reported anomalies</sub></p></td>
</tr>
<tr>
<td><a href="docs/screenshots/en/03-filters.jpg"><img src="docs/screenshots/en/03-filters.jpg" alt="Filters and preview"></a><p align="center"><sub><b>Filters and preview</b> · crop, resize, HDR→SDR</sub></p></td>
<td><a href="docs/screenshots/en/05-multiplexer.jpg"><img src="docs/screenshots/en/05-multiplexer.jpg" alt="Multiplexer"></a><p align="center"><sub><b>Multiplexer</b> · tracks from several files, no re-encoding</sub></p></td>
</tr>
<tr>
<td><a href="docs/screenshots/en/02-source.jpg"><img src="docs/screenshots/en/02-source.jpg" alt="Source analysis"></a><p align="center"><sub><b>Source</b> · tracks, HDR, Dolby Vision, chapters</sub></p></td>
<td><a href="docs/screenshots/en/06-profiles.jpg"><img src="docs/screenshots/en/06-profiles.jpg" alt="Profiles"></a><p align="center"><sub><b>Profiles</b> · audio rules, import and export</sub></p></td>
</tr>
<tr>
<td colspan="2"><a href="docs/screenshots/en/07-updates.jpg"><img src="docs/screenshots/en/07-updates.jpg" alt="Updates"></a><p align="center"><sub><b>Updates</b> · program, codecs and plugins with one click</sub></p></td>
</tr>
</table>

## What it is

**Steflix Studio** is a desktop application for converting movies and TV shows, for example turning a 60 GB 4K HDR remux into a 6–9 GB 1080p HEVC MKV, using the graphics card. It started as a **Rust + Tauri** rewrite of [StaxRip](https://github.com/staxrip/staxrip). It uses the same external tools (NVEncC, x265, ffmpeg, MKVToolNix, VapourSynth…), with a new interface and more automation, especially for choosing audio tracks, removing black bars and checking the result.

The application builds the command lines, runs them in a queue, reads the progress and checks that the final file really contains everything that was requested.

> The interface is in **Italian** (default), **English**, **French**, **German** or **Spanish**: switch it in *Settings* or with the IT · EN · FR · DE · ES switch at the bottom left. System: Windows 10 / 11, 64-bit (WebView2 already included).

## Features

### Video encoding
- **Hardware encoders in direct mode**: **NVEncC** (NVIDIA), **QSVEncC** (Intel), **VCEEncC** (AMD). Decoding, filtering and encoding all stay on the GPU.
- **Hardware encoders through ffmpeg**: NVENC, QSV, AMF.
- **Software encoders**: x265 and x264 (CLI or ffmpeg), SVT-AV1 (CLI or ffmpeg), VP9, ProRes, FFV1, or **stream copy**.
- Rate control: CRF / CQ / QVBR, constant or variable bitrate, **2-pass**, **target size** in MB with minimum and maximum kbps limits.
- **Automatic CRF**: encodes sample clips of the movie and measures quality with **VMAF** or SSIM to find the value that reaches the desired score.
- **Film grain** (SVT-AV1): the encoder removes the grain and the player recreates it, giving a much smaller file at the same quality.
- **Full option set** for every encoder, searchable, grouped, with a count of changed options.
- **Parallel chunks**: the movie is split into pieces that are encoded at the same time and joined back without duplicate or missing frames.
- **Several jobs at once** in the queue.

### HDR
- HDR10 is kept (mastering display, MaxCLL/MaxFALL).
- **Dolby Vision** is kept (RPU converted to profile 8.1 with `dovi_tool`), and so is **HDR10+** (`hdr10plus_tool`), both with x265 and with NVEncC/QSVEncC/VCEEncC.
- High-quality **HDR → SDR tone mapping** with **libplacebo** (BT.2390, perceptual gamut mapping) on the GPU, or with zscale.

### Filters and preview
- Original/filtered preview and thumbnails across the movie.
- **Automatic black-bar cropping**, also when a file is opened or a profile is applied.
- Resizing with presets (2160p, 1440p, 1080p, 720p, 480p), deinterlacing (YADIF, BWDIF), denoising (hqdn3d, NLMeans), debanding, sharpening.
- **NVIDIA RTX AI** (NVEncC): one-click **RTX Video Super Resolution** upscaling and **SDR → HDR10** conversion with RTX Video HDR.
- **VapourSynth** custom scripts with ready-made presets (QTGMC, IVTC, KNLMeansCL, BM3D CUDA, DFTTest, f3kdb, CAS).

### Editor and cuts
- Start/end trimming and **multiple segments** to keep, with precise cuts.

### Audio and subtitles
- For each track: copy or convert (AAC, Opus, AC-3, E-AC-3, FLAC, MP3, Vorbis, PCM).
  - Bitrate and channels (7.1 → 5.1 downmix, never upmix).
  - EBU R128 loudness normalization and delay.
  - Language, title and default flag.
- **Audio rules in profiles**:
  - Languages to keep, in order (e.g. `ita,eng`).
  - **One track per language** (the best one).
  - **Lossless copy** when a track already has the right format and bitrate.
- External audio and subtitle files (drag them onto the window), forced and default subtitles, conversion for MP4.
- **Automatic forced subtitle detection**: tracks that only cover the foreign-language parts are marked as forced (and default, when in the audio language).
- Chapters and attachments (fonts). The cover image can be excluded, because some players show it as a second video track.

### Sources
- Every format ffmpeg can read (MKV, MP4, M2TS, TS, AVI…), including **network shares / NAS**.
- **Blu-ray** (BDMV folder) through the main playlist.
- **Batch mode**: many files at once, with a dedicated profile.

### File names
- **Name template** with {titolo} (title), {anno} (year), {risoluzione}, {codec}, {hdr}, {audio}…: "Sciarada.1963.FULL.HD.ITA.ENG" → `Sciarada (1963) 1080p HEVC ITA ENG.mkv`. Subfolders can be created (Plex/Jellyfin style).

### Profiles
- A profile stores the encoder, quality, options, filters (including VapourSynth), container and audio rules.
- Create, edit, duplicate, **import and export** (`.orprofile.json`). You can also set a default profile and a batch profile.
- Included in the [`profiles`](profiles) folder:
  - **Steflix 4K**: 4K HDR remux → 1080p HEVC 10-bit SDR, NVEncC, 6800 kbps, 2-pass, AC-3 640.
  - **Steflix 1080p**: 1080p H.264 → 1080p HEVC with the same settings.

### Queue and result checking
- **Persistent queue**: it is saved and restored on restart.
  - Reorder, pause/resume, stop after the current job, shut down the PC when the queue ends.
  - Live log, plus a full log for every job.
- **Automatic safe mode**: if NVEncC/QSVEncC/VCEEncC crashes, or misses a track when opening the file, the job restarts by itself. The GPU then only handles the video, while ffmpeg handles audio, subtitles and chapters.
- **Anomalies**: errors and warnings from the tools are reported while the job is running.
- **Final file check**: after each job the output is analysed and compared with what was requested (audio tracks per language, subtitles, chapters, duration). If anything is missing, the job is marked *"Completed with anomalies"*.
- **End-of-queue summary**: lists the successful files, the files with anomalies and the failed files.
- **No PC sleep** while the queue is running, plus a **disk space check**: before each job and during encoding (automatic pause if the disk fills up).
- **🎯 Quality report**: after each job the file is compared with the original (VMAF) at 6 points of the movie, with a score, a chart and bitrate advice.
- **Time and size estimate**: for each job, and for the whole queue with the expected finish time. It learns from the jobs already done on your PC, so it gets more accurate over time.

### 🎬 Version merge
- Rebuilds a film from **two different editions**: the *guide* (e.g. the Italian version, perhaps SD and with extra scenes) provides the cut, audio and subtitles; where the scenes match, the video of the *HD version* is used (e.g. a restored foreign edition, even with a different cut).
- Scenes found only in the guide are cleaned (deblock, BM3D), upscaled (nnedi3) and matched in **colour** and **framing** to the HD, so the transitions don't show.
- Fully automatic: relative speed (same frames, PAL speed-up, real-time 25 fps), geometry, frame-by-frame matching with dynamic programming, transitions aligned to cuts, no freeze frames when the guide stretches a shot, every frame verified.
- **Visual report** with HD percentage, film timeline and thumbnails of guide-only scenes; frame numbering checked in VapourSynth before encoding (NVEncC HEVC 10-bit or x265) and muxing with the guide's audio, subtitles and chapters.
- **🎚 Audio sync (1.2)**: measures the delay of each guide audio track by comparing music and effects with the HD version's audio, even when the language differs; per-track language, delay and default flag, with an **A/B test** to listen to before encoding.
- **🤖 AI second opinion (1.2, optional)**: a model that reads images rechecks the short HD stretches and offers to send the wrong ones back to the guide.

### 🤖 Local AI (optional, new in 1.2)
- Steflix Studio **ships no AI models**: if a compatible service is running on the PC or the network it is detected automatically and used through its API; otherwise everything works as usual.
- Supported services: **[Basalt](https://github.com/jesdga95/basalt) / Strata** (port 8080), **Ollama** (11434), **LM Studio** (1234) and any OpenAI-compatible server for text and images; **[VoiceStudio](https://github.com/debpalash/voicestudio)** (3900) or a Whisper server for audio. Addresses and model can be set in *Settings › Local AI*.
- **Explain with AI** for failed jobs (what went wrong and what to change, in the interface language), **language detection** for audio tracks, **second opinion** in Version merge.

### Multiplexer (mkvmerge)
- Works like the MKVToolNix GUI: it merges tracks taken from **different files into one MKV without re-encoding**. For example, the best video from one source and the Italian audio from another.
- Track options:
  - Selection and **track order**.
  - Language and name.
  - Every flag: default, forced, enabled, hearing impaired, visually impaired, commentary, original language…
  - **Delay in ms** and time stretching (PAL ↔ film).
- **🎯 Automatic audio sync**: compares the music and effects of the track to align with a reference track at three points of the movie. It computes the delay by itself and recognises sources running at a different speed (PAL 25 fps, 24 fps), setting the time stretch too. It works across different languages and tells you how reliable the result is.
- File options:
  - Chapters, tags and attachments for each source file.
  - External chapter files.
  - Splitting by size, duration or chapters.
  - Appending several parts (CD1 + CD2).
- **Warnings before starting**: different durations between files, more than one default track, missing languages. Jobs go through the queue and the final file is checked.

### Codec and plugin updates
- **Updates** page: compares the installed versions with the latest releases. One click updates **NVEncC, QSVEncC, VCEEncC, ffmpeg, MKVToolNix, dovi_tool and hdr10plus_tool**.
- Safety steps:
  - The **SHA-256 checksum** is verified when the source publishes one.
  - A **backup** of the previous version is kept.
  - The new version is checked after installation, with **automatic rollback** if it does not work.
- The check also runs silently once a day.

### Application updates
- On startup, Steflix Studio checks the **GitHub Releases** for a newer version. You can also check by hand on the **Updates** page.
- It shows what's new and downloads only the program (a few MB) with one click. It verifies the SHA-256 checksum and replaces the executable, keeping the old one until you restart.
- Profiles, settings, queue and codecs stay where they are. If a release only has the full installer, the program runs that instead.
- A **private** repository needs a read-only GitHub access token (*Settings › Program update*).

### Themes
- Seven themes to choose from in *Settings*: **Obsidian Neon** (default), **Synthwave '84**, **Matrix**, **Steflix Gold**, **Blood Moon**, **Ocean Abyss** and the light **Arctic** theme.

### Hardware
- Real hardware detection: every GPU encoder is tested with a short encode, so you can see what actually works on your PC.

## Installation

Download `SteflixStudio-Setup-<version>.exe` from **Releases** and run it. No administrator rights are needed.

- The program, codecs and plugins go to `%LOCALAPPDATA%\Programs\Steflix Studio`.
- Profiles, settings, queue and logs go to `%APPDATA%\Steflix Studio`. They are kept even after uninstalling.
- To uninstall, use *Settings › Installed apps* or the Start menu.

## Building from source

Requirements: [Rust](https://rustup.rs) (stable) and WebView2 (already part of Windows 10/11).

```powershell
git clone https://github.com/dravenbrigadier/steflix-studio.git
cd steflix-studio
cargo build --release
```

- `build.bat` builds the program and copies the development executable to `ObsidianRip.exe`.
- `build_setup.bat` builds the program and creates the installer with **Inno Setup 7**. If Inno Setup is missing, it downloads and installs it for the current user, without administrator rights. The installer script is [`installer/SteflixStudio.iss`](installer/SteflixStudio.iss).

### External tools (`tools` folder)

The tools are **not included in the repository** (about 2.8 GB). Put them in a `tools` folder next to the executable; subfolders are fine:

| Tool | Purpose | Source |
|---|---|---|
| ffmpeg + ffprobe | **required** | [BtbN FFmpeg-Builds](https://github.com/BtbN/FFmpeg-Builds/releases) |
| NVEncC / QSVEncC / VCEEncC | GPU encoding | [rigaya](https://github.com/rigaya) |
| x265 / x264 / SvtAv1EncApp | software encoding | see *Settings › Tools* |
| MKVToolNix (mkvmerge) | Multiplexer, Dolby Vision | [mkvtoolnix.download](https://mkvtoolnix.download) |
| dovi_tool / hdr10plus_tool | Dolby Vision / HDR10+ | [quietvoid](https://github.com/quietvoid) |
| Portable VapourSynth + plugins | VapourSynth scripts | `tools\VapourSynth`, `tools\VSPlugins` |

You can also set the paths in **Settings**. After the first installation, the **Updates** page keeps most of the tools up to date.

## Publishing a new version

1. Bump the version in `Cargo.toml` (e.g. `1.0.3`) and add the changes to `CHANGELOG.md`.
2. Run `build_setup.bat`. It creates two files in the project folder:
   - `SteflixStudio-<version>-update.zip`: the program only, used by automatic updates;
   - `SteflixStudio-Setup-<version>.exe`: the full installer with codecs and plugins.
3. On GitHub open **Releases › Draft a new release**, create the tag `v<version>` (e.g. `v1.0.3`), paste the changes and attach both files.
4. Publish. Installed copies offer the update the next time they start.

### Access token (private repository)
On GitHub: *Settings › Developer settings › Personal access tokens › Fine-grained tokens › Generate new token*.
- **Repository access:** *Only select repositories* › `steflix-studio`.
- **Permissions:** *Contents: Read-only*.

Paste the token into *Settings › Program update*. It is stored only on that PC, in `%APPDATA%\Steflix Studio\settings.json`.

## Project layout

```
src/main.rs            Tauri commands (bridge between the interface and the engine)
src/engine/
  cmdbuild.rs          command lines for every encoder
  queue.rs             queue, execution, progress, safe mode, anomalies
  verify.rs            final file check and anomaly detection
  mux.rs               Multiplexer (mkvmerge)
  hybrid/              Version merge: fingerprints, alignment, colour, audio sync, script, report
  ai.rs                optional local AI (Basalt/Strata, Ollama, LM Studio, VoiceStudio)
  updater.rs           codec and plugin updates
  appupdate.rs         program updates from GitHub Releases
  templates.rs         profiles and audio rules
  media.rs             file analysis (ffprobe), Blu-ray
  autoq.rs             automatic CRF (VMAF/SSIM)
  quality.rs           end-of-job quality report (VMAF)
  naming.rs            automatic file names (template)
  forced.rs            forced subtitle detection
  hw.rs                hardware detection
  project.rs, tools.rs, util.rs
ui/                    interface (plain HTML, CSS and JavaScript, no framework)
  i18n.js, i18n-*.js   EN/FR/DE/ES translations (the code stays in Italian; Italian → language dictionaries)
installer/             installer script and images (Inno Setup)
profiles/              Steflix 4K and Steflix 1080p profiles
```

## Roadmap

- [ ] More ready-made profiles, for example TV series and 4K HDR → 4K.

Published versions are described in [CHANGELOG.md](CHANGELOG.md).

## Credits

Steflix Studio relies on tools by other authors, each under its own license:
- [StaxRip](https://github.com/staxrip/staxrip) (inspiration)
- [FFmpeg](https://ffmpeg.org)
- [rigaya's NVEnc / QSVEnc / VCEEnc](https://github.com/rigaya)
- [x265](https://www.videolan.org/developers/x265.html) and [x264](https://www.videolan.org/developers/x264.html)
- [SVT-AV1](https://gitlab.com/AOMediaCodec/SVT-AV1)
- [MKVToolNix](https://mkvtoolnix.download)
- [dovi_tool and hdr10plus_tool](https://github.com/quietvoid)
- [VapourSynth](https://www.vapoursynth.com)
- [libplacebo](https://code.videolan.org/videolan/libplacebo)
- [Tauri](https://tauri.app)

## License

The Steflix Studio source code is released under the [MIT](LICENSE) license. External tools remain under their own licenses (GPL, LGPL, etc.).
