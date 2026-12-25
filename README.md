# TinyPSPBackupManager

<img alt="TinyPSPBackupManager logo" width="128" src="crates/gui/assets/icon-256x256.png">

A small PSP backup and homebrew manager.

## Features

- Lists `.iso` and `.cso` files in `ISO/` and homebrew or games in `PSP/GAME/`
- Reads titles from ISO files and `EBOOT.PBP`; CSO files show their filename
- Copies your `.iso` and `.cso` files to the Memory Stick
- Browses [GameBrew's PSP homebrew applications](https://www.gamebrew.org/wiki/List_of_PSP_homebrew_applications) and installs them to `PSP/GAME/`
- Browses [GameBrew's PSP plugins](https://www.gamebrew.org/wiki/List_of_PSP_plugins), downloads them to `SEPLUGINS/` and shows how to enable them
- Switches the Themes tab between pspunk and [psp.org.tr](https://psp.org.tr/themes) (opened in your browser)
- Asks which to extract when an archive holds more archives
- Downloads CTF themes from [pspunk](https://www.pspunk.com/psp-ctf-themes/) to `PSP/THEME/`, and adds your own `.ctf` or `.ptf` files
- Shows ARK-5 install steps, summarised from [pspunk](https://www.pspunk.com/psp-cfw/)

## Converting

Pick a format in Settings. Conversion keeps the original file and needs:

- `chdman` for CHD: `sudo apt install mame-tools`
- [`maxcso`](https://github.com/unknownbrackets/maxcso) for ISO, CSO, ZSO and DAX

## Building a .deb

On Debian or Ubuntu, with [Rust](https://rustup.rs) 1.100 or newer:

```sh
sudo apt install build-essential pkg-config libssl-dev dpkg-dev
./build-deb.sh
sudo apt install ./dist/tinypspbackupmanager_*.deb
```

Tests: `cargo test -p backup-core`

## Legal

Use only with backups of games you own. Not affiliated with or endorsed by Sony.

## Credits and license

Based on code by Manuel Quarneti, modified by space-raler. GPL-3.0-only, see [COPYING](COPYING).
