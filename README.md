# Zelauncher 2.0

**Start *Journey* exactly where you want, with the robe you want.**

Zelauncher 2.0 is a small launcher for *Journey* (2012, Steam) on **Windows** and **Linux**. Pick a level, a robe colour
and tier, a scarf length and a wayfarer symbol, press **Launch**, and the game starts with that save. It can also
dress your traveller in custom robes, and always keeps a way back to the game's original robe.

It is the successor of the original [Zelauncher](https://github.com/Zelollipop/Zelauncher/releases#release-v1.2). Instead of shipping a
pre-made save for every combination, it builds the exact save you ask for. Its look and save editor come from
**arckoor**'s [JourneySaveParserHtml](https://github.com/arckoor/JourneySaveParserHtml) (see [Credits](#credits)).

---

## Contents
- [What it can do](#what-it-can-do)
- [Download and install](#download-and-install)
- [First start](#first-start)
- [How to use it](#how-to-use-it)
- [Custom robes](#custom-robes)
- [Settings](#settings)
- [Your saves and game files are safe](#your-saves-and-game-files-are-safe)
- [Uninstalling](#uninstalling)
- [Troubleshooting](#troubleshooting)
- [Credits](#credits)
- [For developers](#for-developers)

---

## What it can do
- **Start at any level:** from Broken Bridge to the Snow, with some extra levels too ;)
- **Choose your robe:** red (tiers 1–4) or white (tiers 2–4).
- **Choose your scarf length:** the launcher suggests the longest scarf you can really have when you enter that level.
- **Choose your wayfarer symbol**, or let it pick one at random.
- **Custom robes:** two community robes are included (**Zelo Nebula** and **Zelo Pink**), and you can add your own.
- **Several Steam accounts:** choose which account the save goes to.
- **Safety first:** your current save is backed up before it is replaced, and the game's original robe textures are
  backed up before a custom robe is installed. Both can be restored from Settings.
- **Background:** day or night desert art that follows your system's light/dark theme, or your own picture.

## Download and install
You need *Journey* installed through **Steam**. On Linux, Steam runs it with Proton (Steam's built-in Windows
compatibility layer), which is the normal way to play it there.

Download the file for your system from the **[Releases page](../../releases/latest)**:

| Your system | File to download |
|---|---|
| Windows 10 or 11 | `Zelauncher_2.1.2_x64-setup.exe` |
| Linux (any distribution) | `Zelauncher_2.1.2_amd64.AppImage` |
| Arch Linux, CachyOS, Manjaro… | build it with the PKGBUILD (see below), or use the AppImage |

### Windows
1. Download `Zelauncher_2.1.2_x64-setup.exe` and double-click it.
2. Windows may show a blue **"Windows protected your PC"** window. This appears because the launcher is made by a
   hobbyist and is not paid-signed, not because something is wrong. Click **More info**, then **Run anyway**.
3. Follow the installer. It installs for your user only and does not need administrator rights.
4. Start **Zelauncher 2.0** from the Start menu.

### Linux (AppImage, works on any distribution)
1. Download `Zelauncher_2.1.2_amd64.AppImage`.
2. Allow it to run: right-click the file → **Properties** → **Permissions** → tick **Allow executing file as
   program** (the wording changes a little between desktops). Or in a terminal:
   `chmod +x Zelauncher_2.1.2_amd64.AppImage`
3. Double-click it to start.

Steam installed from Flatpak or Snap is detected too.

### Arch Linux and derivatives (PKGBUILD)
This builds the launcher from source and installs it like any other package, with a menu entry:
```sh
git clone https://github.com/Zelollipop/Zelauncher.git
cd Zelauncher/packaging/arch
makepkg -si
```
It needs `rust`, `cargo` and `deno` to build (makepkg tells you if any is missing). Details are in
[`docs/PACKAGING.md`](docs/PACKAGING.md).

## First start
The first time, a short setup finds Journey and your saves for you:
1. **Journey folder:** found automatically from your Steam libraries. If it is not, click **Browse…** and choose the
   folder that contains `Journey.exe` (usually `steamapps/common/Journey`).
2. **Save targets:** every Steam account that has played Journey on this computer is listed. Keep the ones you want.
3. Click **Finish setup**.

Setup only *looks* at the game and save folders and changes nothing there. You can change everything later in
**Settings**.

## How to use it
The main screen shows four blocks. Click one to change it, and click **Back** to return to the overview.

| Block | What it does |
|---|---|
| **Level Select** | The chapter you start in. Earlier symbols count as collected. |
| **Robe Select** | Robe tier, and **Toggle Color** to switch between red and white. The robe grid below shows your custom robes (see [Custom robes](#custom-robes)). When a robe replaces that tier's robe, the banner shows it. |
| **Scarf Length** | Drag the slider. The mark on it is the longest scarf possible when you enter that level, and **Use the longest** jumps there. You can go higher, but this would break the vanilla experience, be mindful of that. |
| **Symbol Select** | Your wayfarer symbol. **Random Symbol** picks one for you. |

Your choices are remembered for next time.

### Launch
Click **Launch**. Four steps light up one after another:
1. **Check:** Journey and Steam are found, the game is not already open, and Steam uses the account you chose. If it is a different account, the launcher stops *before changing anything* and offers
   **Launch anyway**.
2. **Robe:** installs the robe you picked for this colour, or puts the original robe back.
3. **Save:** backs up your current save, then writes the new one.
4. **Journey:** starts the game through Steam. Once it has started, the launcher closes itself.

If a step fails, it shows why, and **Try again** runs it again.

**More than one account?** A small **✦ account name** marker appears under the buttons. Click it to choose on which
account the change is being made. With only one account it stays hidden.

### Export
**Export** saves the `SAVE.BIN` file wherever you like instead of launching, for example to share it or to install it
by hand. Nothing in the game folder is changed.

## Custom robes
Open **Robe Select**. The grid lists **Original** (the game's own robe), the included robes and any you have added,
for both colours. Click one to choose it. Red and white each remember their own choice, and the robe is
installed when you press **Launch**. A robe made for the other colour can still be chosen: it keeps the game's own
robe for this colour but brings its scarf, face or other changes. When a robe changes the scarf, the **Scarf Length**
slider shows it (an approximation of the look in game).

### Add your own robe
1. Click the **+** tile (**Add robe**).
2. Click **Choose a mod folder…** (a downloaded robe mod) or **Choose .dds files…** (loose textures).
3. The launcher compares every file with the game's original textures and lists which ones it will use. Files
   identical to the original are skipped.
4. Give the robe a name (and the author, if you know it), then click **Add robe**.

The first time you add or use a custom robe, the launcher asks to **back up** the game's original robe textures. This
takes a moment, happens only once per game version, and lets it put the original robe back at any time.
If you had already installed a robe mod by hand, the launcher offers to **keep it**: it saves your robe, asks you to
let Steam restore the original files once, then adds your robe to the list and puts it back in the game.

### Robe icons
Each robe gets an icon drawn from its own textures. To use your own picture instead, open the robe's menu (the
**⋯** button, or right-click the robe) → **Change icon…**, or use **Use my own picture…** while adding it. For best results:
- a square PNG, JPEG or WebP, 256×256 recommended (64–1024 px accepted), at most 2 MB;
- a transparent background, with the robe centred and a small margin;
- no fine detail or text, as it is shown quite small.

For robes you added, the same menu can **Rename…** and **Delete** (click twice to confirm). The included robes stay.

## Settings
Open **Settings** from the menu at the top (the bouncing arrow).

| Section | What you can do |
|---|---|
| **Appearance** | **Day or night:** *Follow system* (matches your computer's light/dark theme), *Day* or *Night*. **Background:** the *Journey art* or *My picture*. Use **Choose a picture…** to pick a PNG, JPEG or WebP (up to 12 MB, 1920×1080 or larger looks best). It is copied into the launcher's own folder, so you can move or delete the original. **Remove picture** goes back to the Journey art. |
| **Journey folder** | Change the game folder if you moved the game. |
| **Save targets** | Rename, add or remove accounts and the folders their save is written to. Removing one only removes it from the launcher. No file is deleted. |
| **Save backups** | Every save the launcher replaced, by date and account. **Restore** puts one back (your current save is backed up first). The newest 20 per account are kept. |
| **Original robe textures** | Check the backup of the game's original robe, make it now, or restore the original robe. |
| **Advanced** | How saves are written. Keep **Full (recommended)** unless you know you need **Editor-identical**, which writes exactly what arckoor's web editor writes. |

## Your saves and game files are safe
- **Saves:** before any save is replaced, the old one is copied to the launcher's backup folder. The newest 20 per
  account are kept and can be restored from **Settings → Save backups**.
- **Robe textures:** the original textures are backed up, and checked with fingerprints (SHA-256), before any custom
  robe is installed. Choosing **Original**, or **Settings → Original robe textures → Restore**, puts back the exact
  original files.
- **No half-written files:** every file is written to a temporary copy first and only then swapped in, so a crash or
  power cut cannot leave a broken save or texture behind.

Where the launcher keeps its files (also shown in **About**):

| | Windows | Linux |
|---|---|---|
| Settings | `%APPDATA%\Zelauncher_v2` | `~/.config/zelauncher_v2` |
| Backups, robes, background picture | `%LOCALAPPDATA%\Zelauncher_v2` | `~/.local/share/zelauncher_v2` |

## Uninstalling
1. **First, if you used a custom robe,** choose **Original** in Robe Select and launch once, or use
   **Settings → Original robe textures → Restore**. Otherwise the custom robe stays in the game.
   (Steam's *Properties → Installed Files → Verify integrity of game files* also restores the original files.)
2. **Windows:** *Settings → Apps → Installed apps → Zelauncher → Uninstall*.
   **Linux AppImage:** delete the file. **Arch package:** `sudo pacman -Rns zelauncher`.
3. To remove your settings and backups as well, delete the two folders listed above. Keep them if you might want
   an old save back.

## Troubleshooting
| Problem | What to do |
|---|---|
| Windows says "Windows protected your PC" | Click **More info** → **Run anyway** (see [Windows](#windows)). |
| Journey is not found | **Settings → Journey folder → Browse…**, and choose the folder that contains `Journey.exe`. |
| Launch stops at **Check** saying it is a different account | Steam is logged into another account than the one you picked. Pick the right account with the **✦** marker, switch accounts in Steam, or click **Launch anyway**. |
| Launch stops because Journey is running | Close Journey and try again. The launcher never changes files while the game is open. |
| The robe step says the robe files were changed by something else | Another mod or tool changed them. **Replace them** lets the launcher install its robe anyway (the original backup is not affected). |
| "The game's robe files are not the original ones: another robe mod seems to be installed" | A robe mod was installed by hand before Zelauncher, so the original textures are not there to back up. Click **Keep my robe**: the launcher saves your robe, you run Steam's *Journey → Properties → Installed Files → Verify integrity of game files* once, then **Finish** adds your robe to the robe list and installs it again. |
| I want my old save back | **Settings → Save backups → Restore**. |
| A custom robe looks wrong in game | Choose **Original** and launch, or use **Settings → Original robe textures → Restore**. |
| The AppImage does not start | Make sure it is allowed to run as a program (see [Linux](#linux-appimage-works-on-any-distribution)). |

Still stuck, or have an idea? Tag **Zelollipop** in the [Journey community Discord](https://discord.gg/Dbgr6EurFb).

## Credits
Zelauncher 2.0 is made by **Zelollipop**, and would not exist without:

- **[arckoor](https://github.com/arckoor)**, for [JourneySaveParserHtml](https://github.com/arckoor/JourneySaveParserHtml).
  A large part of this launcher comes from that project:
  - the research into Journey's `SAVE.BIN` format and the save-editing logic, which the launcher's save engine is
    ported from and tested against byte for byte;
  - the whole editor design: the overview blocks and selectors, the styling, fonts and animations (the waving cloth
    robe, the hand-drawn arrows, the bouncing navbar arrow, the symbol fade);
  - the level art, robe and scarf images, the Journey glyph font, and the day and night *Chasing Mother Across The
    World* backgrounds.

  Thank you, arckoor!
- **Sleepymothhh**, for the hand-drawn level and robe icons of the original Zelauncher, shown on the overview blocks; the Pink Desert one is also the app icon.
- **Coldknife2** (the original JourneySaveParser), **zackmichaels5** (Journey-Save-Editor), **nathanj** (scarf length
  tables), and JourneySaveParserHtml contributors **Peksa, Banj, Lovely Flight, Paleologos and aravshetikolava**.
- Included robes: **Zelo Nebula** by **Alastor** and **Zelo Pink** by **Purplemist4**, both re-edited by
  **TofuRabbit**.
- Libraries: Tauri, Vue, Vite, curtains.js (Martin Laxenaire), simplex noise by Ashima Arts / Stefan Gustavson, and
  lzma-rust2.

Full details and licences: [`NOTICE.md`](NOTICE.md). Zelauncher 2.0 is free software under the
[GPL-3.0](LICENSE) licence, like the JourneySaveParserHtml code it builds on.

*Journey is © thatgamecompany / Annapurna Interactive. Zelauncher is an unofficial fan project, not affiliated with
them.*

## For developers
| Document | Contents |
|---|---|
| [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) | How the program is built: components, files, security model, launch pipeline, UI |
| [`docs/SAVE_FORMAT.md`](docs/SAVE_FORMAT.md) | The `SAVE.BIN` format and how saves are generated |
| [`docs/STEAM.md`](docs/STEAM.md) | How Steam, the game, accounts and save folders are found, and how the game is started |
| [`docs/ROBES.md`](docs/ROBES.md) | Robe textures, the original-texture backup, robe packages, import and installation |
| [`docs/DEVELOPMENT.md`](docs/DEVELOPMENT.md) | Building from source and running the tests |
| [`docs/PACKAGING.md`](docs/PACKAGING.md) | How the Windows installer, AppImage and Arch package are built |
