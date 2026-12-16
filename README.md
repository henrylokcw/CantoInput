# CantoInput (廣東話輸入法)

A lightweight, native **Cantonese (Jyutping) Input Method for Windows 11**, built with **Rust** (TSF IME + zero-copy Cantonese engine) and **WinUI 3** (Windows 11 Settings & built-in GitHub updater).

## Highlights

- **Ultra-low RAM Rust Core (`crates/canto-core`)**: 134,000+ Cantonese characters, words, and phrases compiled from `rime-cantonese` into a compact 5.3 MB zero-copy binary dictionary (`canto.dict`). Supports Jyutping, tone digits (`1`–`6`), multi-syllable sentence segmentation, fuzzy Cantonese (`n`/`l`, `ng`/zero, `gw`/`g`, `-n`/`-ng`), user frequency learning, and full-width Cantonese punctuation.
- **Native Windows 11 TSF IME (`crates/canto-tsf`)**:
  - Taskbar & `Win + Space` language switcher icon: **`廣`** (and **`英`** when toggled with `Shift`).
  - Persists in the Windows 11 language switcher across restarts via `InstallLayoutOrTip`.
  - Native Windows 11 Fluent Design candidate popup (rounded corners, Acrylic backdrop, automatic Light/Dark mode, and system Accent Color selection pill).
- **Full WinUI 3 Settings & Updater App (`apps/CantoInput.Settings`)**:
  - Pinned in the **Start Menu** as **CantoInput Settings** with authentic Windows 11 Mica backdrop and Settings cards.
  - Built-in **Check for updates** checks GitHub Releases and updates the entire app in one click.
- **Clean Installer & Zero-Leftover Uninstaller (`installer/CantoInput.iss`)**:
  - Easy one-click install & uninstall via Windows Settings → Apps.
  - Uninstaller unregisters the TSF IME, removes it from the language switcher, deletes COM registry entries, and cleans `%LOCALAPPDATA%\CantoInput` with zero leftovers.

## Installation

1. Download **`CantoInputSetup-x64.exe`** from the [Latest Release](https://github.com/henrylokcw/CantoInput/releases/latest).
2. Run the installer.
3. Press **`Win + Space`** and select **CantoInput (`廣`)**!
4. Open **CantoInput Settings** from the Start Menu to customize typing, fuzzy Cantonese, appearance, or check for updates.

## Keyboard Shortcuts

| Key | Action |
|---|---|
| `a`–`z` | Type Jyutping |
| `1`–`9` | Select candidate on current page |
| `Space` | Commit highlighted candidate |
| `Enter` | Commit raw ASCII letters |
| `←` `→` `↑` `↓` | Move selection |
| `-` / `=` or `PgUp` / `PgDn` | Previous / Next candidate page |
| `Shift` (tap) | Toggle Cantonese (**廣**) / English (**英**) |
| `Esc` | Cancel composition |

## License

MIT. Dictionary data derived from [rime-cantonese](https://github.com/rime/rime-cantonese) (CC-BY-4.0).
