# Whisper Tauri Linux

Desktop voice-to-text app for Linux. Record audio via global shortcut, transcribe with OpenAI Whisper, auto-paste result.

> Fully vibecoded project.

## Stack

- **Tauri 2** — Rust backend (tray icon, audio recording via cpal/hound)
- **React 19 + TypeScript** — frontend UI
- **Vite** — bundler
- **OpenAI Whisper** (Python) — speech-to-text engine
- **pnpm** — package manager

## Prerequisites

- Rust & Cargo
- Node.js & pnpm
- Python 3 + pip
- Linux system dependencies for Tauri: `sudo apt install libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev patchelf`

## Setup

1. Clone the repo
   ```bash
   git clone https://github.com/$(gh api user --jq .login)/whisper_tauri_linux.git
   cd whisper_tauri_linux
   ```
2. Install JS dependencies
   ```bash
   pnpm install
   ```
3. Setup Whisper Python environment
   ```bash
   bash scripts/setup-whisper.sh
   ```

## Build

- **Dev mode**
  ```bash
  pnpm tauri dev
  ```
- **Production build** (generates `.deb` / `.AppImage`)
  ```bash
  pnpm tauri build
  ```
  Output in `src-tauri/target/release/bundle/`.

## Usage

- App lives in the system tray
- Press the global shortcut to start/stop recording
- Transcribed text is automatically pasted to the focused window
