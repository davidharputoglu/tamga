# TAMGA — CLI

[🇬🇧 English](#tamga-command-line) · [🇫🇷 Français](#tamga-en-ligne-de-commande) · [🇹🇷 Türkçe](#komut-satırında-tamga)

## TAMGA command line

Everything TAMGA does in its window can also be done in a terminal, with the `tamga` command (installed with TAMGA). Warnings and errors are shown in your terminal's language, the other messages in French and English. `tamga help <command>` explains one command in your language, and `man tamga` shows this guide.

### Commands

| | |
|---|---|
| [`tamga convert`](#convert-en) | Converts one or more packages (or a build folder) to another format. |
| [`tamga analyze`](#analyze-en) | Shows what a package contains: name, version, architecture, files, programs, libraries used, minimum glibc, declared dependencies. |
| [`tamga deps`](#deps-en) | Lists the dependencies the converted package will need, and which ones are installed, available or missing. |
| [`tamga install`](#install-en) | Installs several packages at once, with a single command of the package manager (apt, dnf, zypper, pacman), which takes care of their order and of the dependencies between them. |
| [`tamga installed`](#installed-en) | Lists the software installed on this computer: from the package manager (dpkg, rpm, pacman) and from TAMGA .sh installers (★: in the applications menu). |
| [`tamga repack`](#repack-en) | Rebuilds the installation file of installed software from its files on disk (changed settings included), its information and its scripts. |
| [`tamga folder`](#folder-en) | Makes a package from a program that lives entirely in one folder (an unpacked game or program). |
| [`tamga capture`](#capture-en) | Captured installation, like checkinstall. |
| [`tamga port`](#port-en) | Windows only. |
| [`tamga repair`](#repair-en) | Repairs a package that forgot some of its dependencies ("reparer" also works): its program uses a library, but the package does not ask for it, so the program does not start (for example a .deb that needs libasound2 without declaring it). |
| [`tamga appimages`](#appimages-en) | Updates your AppImages (the French words also work: "liste", "verifier", "maj"…). |
| [`tamga disc`](#disque-en) | Burn and copy (the French words also work: "tamga disque", "--nom"…). |
| [`tamga usb`](#cle-en) | Put an image on a USB stick, to start a computer with it (the French words also work: "tamga cle ecrire", "--effacer"…). |
| [`tamga follow`](#suivre-en) | Follows software its publisher only releases for some distributions (the French words also work: "tamga suivre ajouter", "--paquet"…). |
| [`tamga installer`](#installer-en) | Builds all the installers of a Java program at once: Linux packages, Windows setup.exe and portable version. |
| [`tamga windows`](#windows-en) | Makes a Windows installer (setup.exe: 7 languages, license, shortcuts, uninstaller in Windows "Apps") and a portable version from a Windows program (.exe or its folder). |
| [`tamga jar`](#jar-en) | Extracts the Java program of a package or an installer as one runnable .jar (java -jar). |
| [`tamga system`](#system-en) | What TAMGA knows about this computer (distribution, family, processor, glibc, tools), in JSON. |
| [`tamga update`](#update-en) | Looks for a new version of TAMGA on GitHub (file checked with SHA-256) and installs it the same way TAMGA was installed. |

<a id="convert-en"></a>
#### `tamga convert`

Converts one or more packages (or a build folder) to another format. Dependencies are translated for the target distribution. Also works on Windows (choose the distribution with --distro); there, the package cannot be installed (--install), the build folder (--folder) is not available and an AppImage gets no libraries: TAMGA explains this before converting.

```
tamga convert <package>… --to <format> [options]
```

| Options | |
|---|---|
| `--to <format>` | format to create: deb, rpm, arch, sh, appimage, snap, flatpak, slack, tar, slp |
| `--out <folder\|file>` | where to save (several packages: always a folder) |
| `--distro <auto\|debian\|fedora\|suse\|arch\|any>` | target distribution for dependency names (auto: this computer) |
| `--arch <arch>` | architecture of the created package: x86_64, aarch64 (Raspberry Pi 64-bit), armv7 (32-bit), i686, riscv64, ppc64le, s390x, noarch |
| `--name N, --version V, --release R` | change the package name, version or release |
| `--bump` | release + 1 |
| `--compress <gz\|xz\|bz2\|zst\|none>` | compression of tar and Slackware packages |
| `--scripts` | keep the installation scripts of the original package |
| `--online` | look up dependencies online and bundle the libraries the target lacks |
| `--no-bundle` | do not bundle missing libraries |
| `--no-usrmerge` | keep /bin, /lib… as they are (no move to /usr) |
| `--fixperms` | clean file permissions and owners |
| `--folder` | write an editable build folder instead of the package |
| `--test` | check the created package (TAMGA, then lintian, rpmlint or namcap) |
| `--snap-strict` | Snap: a strict snap (in its sandbox, on the core24 base: the same on every distribution) instead of a classic one; its libraries come from Ubuntu 24.04 |
| `--with-java` | Java program: include Java (Eclipse Temurin) in the package |
| `--allow-installer` | allow TAMGA to run an install4j or IzPack installer unattended (temporary folder, no admin rights) |
| `--install` | install the created package right away (sudo) |

Examples:

```sh
tamga convert app.rpm --to deb    # an .rpm for Debian, Ubuntu, Linux Mint
tamga convert app.deb --to rpm --install    # convert, then install
tamga convert a.deb b.deb c.deb --to arch --out packages/    # several packages at once
tamga convert app.deb --to appimage    # one file that runs everywhere
tamga convert app.deb --to snap    # a Snap (classic)
tamga convert app.deb --to snap --snap-strict    # a strict Snap, the same on every distribution
tamga convert app.rpm --to flatpak    # a Flatpak (needs the flatpak program)
tamga convert script-tools.rpm --to deb --arch aarch64    # for a Raspberry Pi in 64-bit mode (programs without compiled code)
tamga convert my-folder/ --to deb    # a build folder converts back
```

<a id="analyze-en"></a>
#### `tamga analyze`

Shows what a package contains: name, version, architecture, files, programs, libraries used, minimum glibc, declared dependencies.

```
tamga analyze <package> [--json]
```

Examples:

```sh
tamga analyze app.AppImage    # also works for AppImages, without running them
```

<a id="deps-en"></a>
#### `tamga deps`

Lists the dependencies the converted package will need, and which ones are installed, available or missing.

```
tamga deps <package> --to <format> [--distro …] [--online] [--json]
```

| Options | |
|---|---|
| `--to <format>` | format to create: deb, rpm, arch, sh, appimage, snap, flatpak, slack, tar, slp |
| `--distro <auto\|debian\|fedora\|suse\|arch\|any>` | target distribution for dependency names (auto: this computer) |
| `--online` | look up dependencies online and bundle the libraries the target lacks |

Examples:

```sh
tamga deps app.rpm --to deb --online
```

<a id="install-en"></a>
#### `tamga install`

Installs several packages at once, with a single command of the package manager (apt, dnf, zypper, pacman), which takes care of their order and of the dependencies between them. Give a folder (sub-folders included), files, or directly a .tar.gz / .zip archive that contains packages. Packages that are not in this system's format are converted first.

```
tamga install <packages|folder|archive>… [--yes]
```

| Options | |
|---|---|
| `--yes, -y` | do not ask before installing |

Examples:

```sh
tamga install LibreOffice_25.8_Linux_x86-64_deb/DEBS/    # every .deb of a folder
tamga install LibreOffice_25.8_Linux_x86-64_deb.tar.gz    # directly from the downloaded archive
tamga install *.rpm    # on Linux Mint: converted to .deb, then installed together
```

<a id="installed-en"></a>
#### `tamga installed`

Lists the software installed on this computer: from the package manager (dpkg, rpm, pacman) and from TAMGA .sh installers (★: in the applications menu). On Windows: the "Apps" list, with each program's folder.

```
tamga installed [text] [--json]
```

Examples:

```sh
tamga installed office    # only those whose name or summary contains « office »
```

<a id="repack-en"></a>
#### `tamga repack`

Rebuilds the installation file of installed software from its files on disk (changed settings included), its information and its scripts. By default in its own format (.deb on Debian, Ubuntu, Linux Mint; .rpm on Fedora, openSUSE…), or another one with --to. Nothing is changed on the computer. Programs installed with `make install` or another script are not known to the system: use `tamga capture`.

```
tamga repack <software> [--to <format>] [--out …] [convert options]
```

| Options | |
|---|---|
| `--to <format>` | format to create: deb, rpm, arch, sh, appimage, snap, flatpak, slack, tar, slp |
| `--out <folder\|file>` | where to save (several packages: always a folder) |
| `--arch <arch>` | architecture of the created package: x86_64, aarch64 (Raspberry Pi 64-bit), armv7 (32-bit), i686, riscv64, ppc64le, s390x, noarch |

Examples:

```sh
tamga repack gimp    # gimp_….deb in the Downloads folder
tamga repack gimp --to appimage    # the same program as an AppImage
tamga repack tamga:monappli --to deb    # a program installed by a TAMGA .sh
```

<a id="folder-en"></a>
#### `tamga folder`

Makes a package from a program that lives entirely in one folder (an unpacked game or program). Installed, it goes back to the same place if it was already in /opt or /usr/local, otherwise to /opt/<name> (or where --dest says), with a command in /usr/bin and its menu entry with its icon.

```
tamga folder <program folder> [--to <format>] [--name N] [--version V] [--exe program] [--title T] [--dest /path] [--out …]
```

| Options | |
|---|---|
| `--to <format>` | format to create: deb, rpm, arch, sh, appimage, snap, flatpak, slack, tar, slp |
| `--out <folder\|file>` | where to save (several packages: always a folder) |
| `--exe <program>` | program to start (relative to the folder) |
| `--title T` | name shown in the menu |
| `--dest <folder>` | where the program goes once installed (default: same place, or /opt/<name>) |

Examples:

```sh
tamga folder ~/Jeux/SuperJeu-2.1    # superjeu_2.1-1_amd64.deb (version read from the folder name)
```

<a id="capture-en"></a>
#### `tamga capture`

Captured installation, like checkinstall. The build command (--build, e.g. `./configure --prefix=/usr && make`) runs as you. The install command (--run, e.g. `make install` or `sh ./install.sh`) runs as administrator in a copy of the system set aside (overlayfs): nothing is really installed. TAMGA keeps the NEW files it would have added and makes a real package of them, which can be installed and removed cleanly. Files already on the system (e.g. /etc/hosts) are never taken. TAMGA reads the project's own files to find the commands, its name and its version: autotools (configure, configure.ac, autogen.sh), CMake, Meson, Makefile, Python (pyproject.toml, setup.py, requirements.txt), npm (package.json with "bin"), Electron (electron-builder), Cargo (Rust), Go, qmake (Qt), SCons, install.sh; Gradle and Maven build a .jar that TAMGA then packages like any Java program. For other projects, it takes the commands written in INSTALL, README or BUILDING (following the "cd" between them). It says which build tools are missing, and which system packages the documentation asks for.

```
tamga capture <source folder|script.sh|link> [--install] [--build "command"] [--run "command"] [--to <format>] [--name N] [--version V] [--out …]
```

| Options | |
|---|---|
| `--to <format>` | format to create: deb, rpm, arch, sh, appimage, snap, flatpak, slack, tar, slp |
| `--out <folder\|file>` | where to save (several packages: always a folder) |
| `--build "…"` | build command (run as you) |
| `--run "…"` | install command (captured) |
| `--install` | install right away, all in one go and with one password: missing tools, build, package for this computer (kept in Downloads), installation |
| `--json` | only show what TAMGA understood of the project (commands, name, version, missing tools, documentation), without running anything |

Examples:

```sh
tamga capture ~/src/hello-2.12.1    # configure, make, then make install captured → hello_2.12.1-1_amd64.deb
tamga capture monappli-1.4-installer.sh --to rpm    # a home-made installer script
tamga capture https://github.com/junegunn/fzf --install    # a link: TAMGA downloads the latest published version, installs Go, builds fzf, makes the package and installs it (one password)
tamga capture ~/src/hexyl    # a Rust program (Cargo.toml): cargo build, then its programs installed in /usr/bin
```

<a id="port-en"></a>
#### `tamga port`

Windows only. TamgaPort: makes a Windows program portable, on a USB drive. "start" notes the state of Windows; you then install the program as usual; "finish" finds what changed (its folder, its main program, its settings, its registry keys) and, with --out, puts it on the drive with the TamgaPort.exe menu. On any PC, the menu (or TamgaPort.exe "<program>") starts the program: its settings come from the drive and go back there when it closes, and the PC gets back what it had before. Programs that need a driver, a Windows service or an activation tied to the PC cannot become portable.

```
tamga port start | finish [--out E:\] [--name N] [--exe X.exe] | list E:\
```

| Options | |
|---|---|
| `--out E:\` | the USB drive (or a folder): TamgaPort\<program> and TamgaPort.exe are written there |
| `--name N` | name of the portable program (default: the one Windows shows) |
| `--exe X.exe` | program to start, if not the one of its shortcut |

Examples:

```sh
tamga port start    # then install the program as usual
tamga port finish --out E:\    # → E:\TamgaPort\Notepad++\ and E:\TamgaPort.exe
```

<a id="repair-en"></a>
#### `tamga repair`

Repairs a package that forgot some of its dependencies ("reparer" also works): its program uses a library, but the package does not ask for it, so the program does not start (for example a .deb that needs libasound2 without declaring it). TAMGA reads the libraries the programs really use, keeps the package's own dependencies, and adds only the missing ones; on Debian, Ubuntu or Kali it asks apt which packages the declared dependencies already bring in. The package keeps its format, its files and its scripts; its revision goes up by one so that it replaces the damaged one already installed. Only .deb, .rpm and Arch packages declare dependencies.

```
tamga repair <package.deb|.rpm|.pkg.tar.zst> … [--distro D] [--out folder] [--online] [--install]
```

| Options | |
|---|---|
| `--out <folder\|file>` | where to save (several packages: always a folder) |
| `--distro <auto\|debian\|fedora\|suse\|arch\|any>` | target distribution for dependency names (auto: this computer) |
| `--online` | look up dependencies online and bundle the libraries the target lacks |
| `--install` | install the created package right away (sudo) |

Examples:

```sh
tamga repair Freebuff-0_0_211-linux-amd64.deb    # adds libasound2t64, libgbm1… → freebuff_0.0.211-1_amd64.deb
tamga repair monappli.rpm --install    # repair, then install with dnf or zypper
```

<a id="appimages-en"></a>
#### `tamga appimages`

Updates your AppImages (the French words also work: "liste", "verifier", "maj"…). TAMGA looks in AppImageLauncher's folder (and the folders it watches, read in ~/.config/appimagelauncher.cfg), ~/Applications, ~/AppImages, Downloads, Desktop, ~/.local/bin, ~/bin, /opt and the folders you add. Many AppImages say where their new versions appear (zsync or GitHub releases); for the others, give the GitHub project with "source". TAMGA compares the file's checksum with the latest version's, downloads the new one, checks it, and puts it in place of the old one — same folder, same name, so menu shortcuts keep working. The old version is kept aside: "restore" brings it back, "remove-old" sends it to the Trash.

```
tamga appimages [list | check | update [FILE…] | restore FILE | remove-old FILE | source FILE https://github.com/… | folder PATH] [--json]
```

| Options | |
|---|---|
| `--json` | with list and check: machine-readable result |

Examples:

```sh
tamga appimages check    # which AppImages have a new version
tamga appimages update    # update all of them (the old versions are kept aside)
tamga appimages source Obsidian-1.7.7.AppImage https://github.com/obsidianmd/obsidian-releases    # tell TAMGA where an AppImage's updates appear
```

<a id="disque-en"></a>
#### `tamga disc`

Burn and copy (the French words also work: "tamga disque", "--nom"…). "iso" makes an ISO image of a folder: one .iso file holding the whole folder, to burn later, put on a USB drive or open in a virtual machine; the folder is not changed. Linux: ISO 9660 level 3 (files over 4 GB), Rock Ridge and Joliet, made by xorriso (installed with --yes if missing). Windows: ISO 9660 and UDF, made by IMAPI2, which comes with Windows. TAMGA says the smallest disc the image fits on (CD, DVD, Blu-ray…). "drives" lists the CD, DVD and Blu-ray burners and the disc in each. "burn" burns files and folders to a data disc (CD, DVD, Blu-ray) readable by every computer, then ejects it; without --drive, TAMGA takes the burner holding a blank disc. A rewritable disc that already holds files is only erased with --erase. The disc is closed at the end (nothing more can be added, it reads everywhere), unless --no-close: it then stays open, and --add later adds files to it (those already burned stay). "burn-image" (or "burn-iso") burns a disc image as it is: .iso (a Linux distribution, a backup…), and the images of other programs: .cue/.bin (CDRWIN, ImgBurn), .nrg (Nero), .ccd/.img (CloneCD), .toc (cdrdao), .mds/.mdf (Alcohol 120%), .cdi (DiscJuggler), .isz (UltraISO), .daa (PowerISO), .gbi (gBurner), .uif (MagicISO), .mdx (DAEMON Tools, Alcohol 2.0) — --password for a protected one —, .ecm, .chd (MAME), .c2d (Roxio), .cif (Easy CD Creator), .b5t/.b6t (BlindWrite), .cso (PSP), and the same images compressed in .gz or .xz (.iso.gz, .bin.xz…). A disc of files is burned like an ISO image; an audio CD, a mixed CD, a Video CD or a game disc is burned onto a CD in one go, sector by sector (Linux: cdrdao, installed with --yes if missing; Windows: audio CDs only, with IMAPI2). Burn options, like Nero: --speed ("speeds" lists those the burner accepts with the disc in it), --test (a test first with the laser off, nothing written; Linux, CD-R/RW and DVD-R/RW), --verify (the disc read back and compared after burning), --copies N (TAMGA waits for each blank disc by itself); protection against write interruptions (Burn-Proof and others) is always on when the burner has it. "audio-cd" (or "music") makes an audio CD that plays everywhere (hi-fi, car): music tracks of every kind (MP3, FLAC, WAV, OGG, Opus, AAC/M4A, ALAC, WMA, AIFF, APE…) or the sound of videos, converted to CD music by ffmpeg (installed with --yes if missing; Windows: with winget), in the order given (a folder gives its tracks in name order); --pause N puts N seconds of silence between tracks (0 to 10, 2 by default); the titles are written on the CD (CD-TEXT, Linux) from the tags of the files, --title and --artist name the CD; --list only shows the tracks and the total time. Copy-protected tracks (DRM) are refused clearly. "dvd-video" (Linux) turns videos of every kind into a DVD for a living-room player: PAL by default (--ntsc for North America and Japan), one title playing every video in turn, a chapter at the start of each video and every 5 minutes (--chapters N; 0: one per video only); TAMGA picks the picture size and the quality by itself and fills the whole disc (as DeVeDe does) up to the highest quality a DVD allows, --normal-quality keeps a normal quality; black bars when needed, never a cut or stretched picture; a silent video gets silence. Every sound track of the videos is kept (8 at most: French, English…), and their text subtitles (inside the video, or .srt, .ass, .ssa, .vtt files next to it with the same name, such as film.fr.srt), grouped by language into the tracks of the DVD; --subtitles-on shows the first subtitles from the start. ffmpeg, dvdauthor and genisoimage are installed with --yes if missing. --iso FILE.iso only saves the disc image; --list shows the videos and what TAMGA will choose. "vcd", "svcd" and "cvd" (Linux) put the videos on a CD for a living-room player (old DVD players read them too): VCD (352×288, about 80 minutes, a fixed quality set by its standard), SVCD (480×576, nicer, 35 to 60 minutes) or CVD (352×576, in between); SVCD and CVD fill the whole CD as well, --normal-quality keeps a normal quality. ffmpeg, vcdimager and cdrdao are installed with --yes if missing. --image FILE.cue only saves the disc image (.cue + .bin). "divx", "mkv", "hevc" and "mp4" (Linux and Windows) turn the videos into files that DivX DVD players, TVs, consoles and computers read, burned on a data disc (CD, DVD, Blu-ray): DivX in AVI (Xvid marked DX50, MP3 sound, up to 720×576, at most 30 frames per second), MKV H.264, MKV HEVC (H.265) or MP4 H.264 (AAC sound, up to 1920×1080, never enlarged); TAMGA picks the picture size and the quality of each video by itself and fills the whole disc (the inserted disc, or a 4.7 GB DVD), up to the highest quality of the format; --normal-quality keeps a normal quality. --folder FOLDER only saves the converted videos (for a USB stick). ffmpeg is installed with --yes if missing; on Fedora and openSUSE, whose ffmpeg has no H.264 nor HEVC, --yes adds RPM Fusion or Packman and installs the complete ffmpeg. "image" says what an image holds. "convert" turns an image into a .iso (disc of files), or into .bin + .cue when there is music (one .bin per track); the original image is not changed, the result goes next to it. "erase" empties a rewritable disc (CD-RW, DVD±RW, BD-RE) to use it again; --full rewrites every sector (longer, for a disc that causes trouble). "copy" copies a data CD, DVD or Blu-ray into an ISO image (Downloads, named after the disc); a disc burned in one go is copied sector by sector (a startable disc stays startable). Store-bought discs protected against copying and audio CDs are not copied.

```
tamga disc drives | speeds [--drive ID] | burn <files or folders…> [--drive ID] [--name NAME] [--add | --erase] [--no-close] [--speed 16x] [--test | --test-only] [--verify] [--copies N] [--yes] | burn-image <image> [--drive ID] [--erase] [--no-close] [--speed 16x] [--test | --test-only] [--verify] [--copies N] [--yes] | audio-cd <tracks or folders…> [--pause N] [--title T] [--artist A] [--no-cd-text] [--list] [--drive ID] [--erase] [--speed 16x] [--test] [--copies N] [--yes] | dvd-video <videos or folders…> [--ntsc] [--normal-quality] [--chapters N] [--title T] [--subtitles-on] [--iso FILE.iso] [--list] [--drive ID] [--erase] [--speed 8x] [--test] [--verify] [--copies N] [--yes] | vcd | svcd | cvd <videos or folders…> [--ntsc] [--normal-quality] [--title T] [--image FILE.cue] [--list] [--drive ID] [--erase] [--speed 16x] [--test] [--copies N] [--yes] | divx | mkv | hevc | mp4 <videos or folders…> [--normal-quality] [--title T] [--folder FOLDER] [--list] [--drive ID] [--erase] [--speed 16x] [--test] [--verify] [--copies N] [--yes] | erase [--drive ID] [--full] [--yes] | copy [--drive ID] [--out FILE.iso] | image <image> | convert <image> [--out FILE] | iso <folder> [--name NAME] [--out FILE.iso] [--yes]
```

| Options | |
|---|---|
| `--name NAME` | name of the disc (capitals, digits and _, 32 at most); without it: from the folder's name |
| `--out FILE.iso` | where to save the image; without it: next to the folder |
| `--drive ID` | the burner or drive (as shown by "drives": /dev/sr0 on Linux) |
| `--add` | with burn: add the files to a disc left open (those already burned stay) |
| `--password WORD` | the password of a protected image (.isz, .daa, .gbi, .uif, .mdx), chosen when it was made |
| `--no-close` | leave the disc open, to add files later (without it: closed, readable everywhere) |
| `--erase` | with burn: erase a rewritable disc that already holds files |
| `--speed 16x` | burn speed: 16 or 16x (times), 4234k (kB/s), max (the fastest, without it); "speeds" lists those the burner accepts with the disc in it |
| `--test` | a test first, laser off (nothing is written), then the real burn (Linux; CD-R/RW and DVD-R/RW only); --test-only: the test alone |
| `--verify` | read the disc back after burning and compare it (a damaged disc is found) |
| `--copies N` | burn N discs one after the other: TAMGA waits for the next blank disc by itself |
| `--pause N` | with audio-cd: seconds of silence between tracks (0 to 10; without it: 2) |
| `--title T / --artist A` | with audio-cd: title and artist of the CD (CD-TEXT); --no-cd-text: no titles on the CD |
| `--list` | with audio-cd: only show the tracks and the total time |
| `--ntsc` | with dvd-video, vcd, svcd, cvd: NTSC (North America, Japan); without it: PAL |
| `--normal-quality` | with dvd-video, svcd, cvd, divx, mkv, hevc, mp4: normal quality instead of filling the whole disc |
| `--chapters N` | with dvd-video: a chapter every N minutes (0: one per video only; without it: 5) |
| `--subtitles-on` | with dvd-video: the first subtitles shown from the start |
| `--iso FILE.iso` | with dvd-video: only save the DVD image |
| `--folder FOLDER` | with divx, mkv, hevc, mp4: only save the converted videos in this folder |
| `--image FILE.cue` | with vcd, svcd, cvd: only save the CD image (.cue + .bin) |
| `--full` | with erase: full erase (every sector) |
| `--yes` | do not ask (erase without asking; install xorriso if it is missing on Linux) |

Examples:

```sh
tamga disc burn ~/Pictures/Holidays ~/Documents/letter.pdf    # a folder and a file burned to the blank disc
tamga disc burn ~/Documents --no-close    # disc left open…
tamga disc burn ~/Pictures/New --add    # …and files added to it later
tamga disc burn-iso debian-13.2.0-amd64-netinst.iso    # a Linux installation disc
tamga disc burn ~/Music --speed 8x --test --verify    # at 8x, a test first, checked afterwards
tamga disc burn-image party.iso --copies 5    # five discs of the same image
tamga disc audio-cd ~/Music/Album    # an album on an audio CD, titles included
tamga disc audio-cd *.mp3 --pause 0 --title "Party" --list    # tracks run on; total time shown before burning
tamga disc dvd-video ~/Videos/Holidays    # holiday videos on a DVD for the TV (PAL, the whole disc filled)
tamga disc dvd-video film.mkv --ntsc --iso film.iso    # only the NTSC DVD image, to burn later
tamga disc speeds    # the speeds of the burner with the disc in it
tamga disc erase    # empty the rewritable disc in the burner
tamga disc copy    # the disc in the drive copied into an ISO image
tamga disc drives    # the burners and their discs
tamga disc iso ~/Pictures/Holidays    # Holidays.iso next to the folder
tamga disc iso ./site --name MY_SITE --out /tmp/site.iso    # chosen name and place
```

<a id="cle-en"></a>
#### `tamga usb`

Put an image on a USB stick, to start a computer with it (the French words also work: "tamga cle ecrire", "--effacer"…). A Linux .iso (Ubuntu, Fedora, Mint, Debian…) or a disk .img (Raspberry Pi…) is copied as it is to the stick, then read back and compared with the image. Everything on the stick is erased, so --erase is needed. Only USB drives are offered, never the system disk; with several sticks, --stick chooses one. Just before writing, TAMGA checks again that it is the same stick (size, serial number). The administrator password is asked (Linux: sudo; Windows: the "Do you want to allow…" window). A Windows installation .iso (10, 11), or another .iso that starts UEFI computers without being a copy of a disk, is prepared differently: the stick is formatted in FAT32 and the files are copied; install.wim, too big for FAT32, is split into install.swm, install2.swm… (Windows Setup reads them). Such a stick starts UEFI computers (nearly all since 2012). Linux needs dosfstools and wimlib for this: --yes installs them.

```
tamga usb list | image <image> | write <image> [--stick ID] --erase [--yes]
```

| Options | |
|---|---|
| `--stick ID` | the stick (as shown by "list": /dev/sdb on Linux, disk:2 on Windows) |
| `--yes` | Linux: install what is missing without asking (dosfstools, wimlib, for a Windows installation stick) |
| `--erase` | with write: you agree that everything on the stick is erased (without it, nothing is written) |

Examples:

```sh
tamga usb list    # the USB sticks plugged in
tamga usb image ubuntu-24.04.3-desktop-amd64.iso    # does this image start from a stick?
tamga usb write ubuntu-24.04.3-desktop-amd64.iso --erase    # a stick that starts Ubuntu
tamga usb write Fedora-Workstation-Live-43.iso --stick /dev/sdc --erase    # on the chosen stick
tamga usb write Win11_25H2_French_x64.iso --erase --yes    # a Windows 11 installation stick
```

<a id="suivre-en"></a>
#### `tamga follow`

Follows software its publisher only releases for some distributions (the French words also work: "tamga suivre ajouter", "--paquet"…). The source can be an APT line ("deb [signed-by=…] https://… stable main"), a .repo file (content or address; its "gpgkey=" key is imported), a GitHub project, an Electron update file (latest-linux.yml) or a plain link. TAMGA imports the publisher's key and checks the signature of the repository (InRelease, repomd.xml.asc), then the checksum of every package; without a key it checks the published checksum, otherwise only HTTPS protects the download, and TAMGA says so. When the repository itself is not signed, an .rpm package signed by the publisher is checked with the key. The package is converted for this computer if needed, then installed. A background check (systemd user timer: 10 minutes after start-up, then every 12 hours) sends a desktop notification when a new version is out; with the "install automatically" setting it also starts the installation (administrator password requested). The software stays a normal package of the system. "system <name>" hands it over to the system's update manager (Software, Discover, Mint's Update Manager, apt, dnf, zypper, pacman): when the publisher's repository suits this system and their key was imported, TAMGA adds that repository to the system with the key; otherwise it keeps a local repository (/var/lib/tamga/depot) that an unprivileged system service (tamga-depot) fills with new versions, checked and converted. "take-back <name>" removes what TAMGA added; the software stays installed. On GitHub, TAMGA also checks the signature and checksum lists published next to the file (.asc, .sig, SHA256SUMS, .DIGEST…). A GitHub token in GITHUB_TOKEN (or GH_TOKEN) is used if present: more than 60 checks per hour.

```
tamga follow add <source> [--package NAME] [--key FILE|URL] [--name NAME] [--code] [--yes] | list [--json] | check [--install] [--notify] | install <name> | system [<name>] | take-back <name> | remove <name>
```

| Options | |
|---|---|
| `--package NAME` | package to follow in an APT or RPM repository (without it: the one named in the source, or the only one) |
| `--key FILE\|URL` | publisher key (.asc, .gpg), file or https:// address (without it: TAMGA looks for the key that signed the repository — keyserver, repository website — and keeps it only if the signature verifies) |
| `--name NAME` | short name of the followed software |
| `--code` | follow the project's source code (GitHub, GitLab, Codeberg): TAMGA builds and installs it at each new published version (one password) |
| `--yes` | install right away without asking |
| `--install` | with check: also install the new versions |
| `--notify` | with check: desktop notification (used by the background check) |

Examples:

```sh
tamga follow add "deb [arch=amd64] https://packages.microsoft.com/repos/code stable main"    # VS Code: TAMGA picks the code package and finds Microsoft's key by itself
tamga follow add "deb [arch=amd64] https://packages.microsoft.com/repos/code stable main" --package code --key https://packages.microsoft.com/keys/microsoft.asc    # VS Code from Microsoft's signed APT repository, converted to .rpm on Fedora
tamga follow add https://github.com/sharkdp/bat    # latest release of a GitHub project
tamga follow add https://codeberg.org/nsxiv/nsxiv --code    # a project published only as source code: rebuilt at each new version
tamga follow check    # look for new versions now
tamga follow system bat    # its updates now come with the system's (dnf upgrade, Software…)
tamga follow take-back bat    # TAMGA takes it back and removes what it added to the system
```

<a id="installer-en"></a>
#### `tamga installer`

Builds all the installers of a Java program at once: Linux packages, Windows setup.exe and portable version. With --with-java, Java is included; --arch chooses the machine for Linux (aarch64: Raspberry Pi 64-bit, with the ARM Java).

```
tamga installer <program.jar> [--for deb,rpm,rpm-suse,arch,sh,tar,win-setup,win-portable] [--with-java] [--arch A] [--out folder] [--title T] [--name N] [--version V] [--icon image.png] [--category C] [--license file] [--languages fr,en,tr] [--publisher P] [--summary S] [--url U]
```

Examples:

```sh
tamga installer Jeu.jar --for deb,rpm,win-setup --with-java
tamga installer Jeu.jar --for deb --with-java --arch aarch64    # for a Raspberry Pi 4 or 5 in 64-bit mode
```

<a id="windows-en"></a>
#### `tamga windows`

Makes a Windows installer (setup.exe: 7 languages, license, shortcuts, uninstaller in Windows "Apps") and a portable version from a Windows program (.exe or its folder). Works from Linux and from Windows. For 64-bit Windows 10 and 11.

```
tamga windows <program.exe|folder> [--exe main.exe] [--for win-setup,win-portable] [--out folder] [--title T] [--version V] [--publisher P] [--icon image.png] [--license file] [--languages fr,en]
```

Examples:

```sh
tamga windows "C:\Program Files\7-Zip" --for win-portable    # from the folder of an installed program (see `tamga installed` on Windows)
```

<a id="jar-en"></a>
#### `tamga jar`

Extracts the Java program of a package or an installer as one runnable .jar (java -jar).

```
tamga jar <package|installer> [--out folder|file.jar] [--allow-installer]
```

<a id="system-en"></a>
#### `tamga system`

What TAMGA knows about this computer (distribution, family, processor, glibc, tools), in JSON.

```
tamga system
```

<a id="update-en"></a>
#### `tamga update`

Looks for a new version of TAMGA on GitHub (file checked with SHA-256) and installs it the same way TAMGA was installed.

```
tamga update [--check] [--yes] [--json]
```

| Options | |
|---|---|
| `--check` | only look |
| `--yes, -y` | install without asking |

### Options for every command

| | |
|---|---|
| `--verbose, -v` | show everything TAMGA does (also written to ~/.cache/tamga/journal.log) |
| `--json` | machine-readable output (analyze, deps, installed, system, update) |
| `--version` | TAMGA's version |
| `help [command]` | general help, or help for one command |

### Formats

Read: .deb, .rpm, Arch (.pkg.tar.zst…), TAMGA .sh, AppImage, Snap, Flatpak (with the flatpak program), Slackware (.txz .tgz…), tar archives, Stampede .slp, Solaris .pkg, Java programs (.jar), install4j and IzPack installers (with `--allow-installer`).

Written (`--to`): `deb`, `rpm`, `arch`, `sh`, `appimage`, `snap`, `flatpak`, `slack`, `tar`, `slp`.

Snap: « classic » by default (installed with `sudo snap install --dangerous --classic`), or « strict » with `--snap-strict` (installed with `sudo snap install --dangerous`). Flatpak: needs the flatpak program; its base (Freedesktop 25.08, or GNOME 50 for GTK programs, KDE for Qt programs) comes from Flathub when it is installed (`flatpak install --user`).

### Files

`~/.config/tamga/settings.json`: settings shared with the window. `~/.cache/tamga/journal.log`: detailed log (`--verbose`).


---

## TAMGA en ligne de commande

Tout ce que TAMGA fait dans sa fenêtre peut aussi se faire dans un terminal, avec la commande `tamga` (installée avec TAMGA). Les avertissements et les erreurs s'affichent dans la langue du terminal, les autres messages en français et en anglais. `tamga help <commande>` explique une commande dans votre langue, et `man tamga` affiche ce guide.

### Commandes

| | |
|---|---|
| [`tamga convert`](#convert-fr) | Convertit un ou plusieurs paquets (ou un dossier de construction) vers un autre format. |
| [`tamga analyze`](#analyze-fr) | Montre ce que contient un paquet : nom, version, architecture, fichiers, programmes, bibliothèques utilisées, glibc minimale, dépendances déclarées. |
| [`tamga deps`](#deps-fr) | Liste les dépendances dont le paquet converti aura besoin, et lesquelles sont installées, disponibles ou introuvables. |
| [`tamga install`](#install-fr) | Installe plusieurs paquets d'un coup, avec une seule commande du gestionnaire de paquets (apt, dnf, zypper, pacman), qui s'occupe de leur ordre et des dépendances entre eux. |
| [`tamga installed`](#installed-fr) | Liste les logiciels installés sur cet ordinateur : ceux du gestionnaire de paquets (dpkg, rpm, pacman) et ceux des installateurs .sh de TAMGA (★ : dans le menu des applications). |
| [`tamga repack`](#repack-fr) | Refait le fichier d'installation d'un logiciel installé à partir de ses fichiers sur le disque (réglages modifiés compris), de ses informations et de ses scripts. |
| [`tamga folder`](#folder-fr) | Fait un paquet d'un programme rangé tout entier dans un dossier (un jeu ou un logiciel décompressé). |
| [`tamga capture`](#capture-fr) | Installation capturée, comme checkinstall. |
| [`tamga port`](#port-fr) | Windows seulement. |
| [`tamga repair`](#repair-fr) | Répare un paquet qui a oublié certaines de ses dépendances (« reparer » marche aussi) : son programme utilise une bibliothèque que le paquet ne demande pas, et ne démarre pas (par exemple un .deb qui a besoin de libasound2 sans le dire). |
| [`tamga appimages`](#appimages-fr) | Met à jour vos AppImage (les mots anglais marchent aussi : « list », « check », « update »…). |
| [`tamga disque`](#disque-fr) | Graver et copier (les mots anglais marchent aussi : « tamga disc », « --name »…). |
| [`tamga cle`](#cle-fr) | Mettre une image sur une clé USB, pour démarrer un ordinateur avec (les mots anglais marchent aussi : « tamga usb write », « --erase »…). |
| [`tamga suivre`](#suivre-fr) | Suit un logiciel que son éditeur ne publie que pour certaines distributions (les mots anglais marchent aussi : « tamga follow add », « --package »…). |
| [`tamga installer`](#installer-fr) | Crée d'un coup tous les installateurs d'un programme Java : paquets Linux, setup.exe et version portable pour Windows. |
| [`tamga windows`](#windows-fr) | Fait un installateur Windows (setup.exe : 7 langues, licence, raccourcis, désinstallation dans « Applications ») et une version portable à partir d'un programme Windows (.exe ou son dossier). |
| [`tamga jar`](#jar-fr) | Récupère le programme Java d'un paquet ou d'un installateur en un seul .jar qui se lance (java -jar). |
| [`tamga system`](#system-fr) | Ce que TAMGA sait de cet ordinateur (distribution, famille, processeur, glibc, outils), en JSON. |
| [`tamga update`](#update-fr) | Cherche une nouvelle version de TAMGA sur GitHub (fichier vérifié par SHA-256) et l'installe de la même façon que TAMGA a été installé. |

<a id="convert-fr"></a>
#### `tamga convert`

Convertit un ou plusieurs paquets (ou un dossier de construction) vers un autre format. Les dépendances sont traduites pour la distribution visée. Marche aussi sous Windows (choisissez la distribution avec --distro) ; là, le paquet ne peut pas être installé (--install), le dossier de construction (--folder) n'est pas disponible et une AppImage n'a pas de bibliothèques : TAMGA l'explique avant de convertir.

```
tamga convert <paquet>… --to <format> [options]
```

| Options | |
|---|---|
| `--to <format>` | format à créer : deb, rpm, arch, sh, appimage, snap, flatpak, slack, tar, slp |
| `--out <dossier\|fichier>` | où enregistrer (plusieurs paquets : toujours un dossier) |
| `--distro <auto\|debian\|fedora\|suse\|arch\|any>` | distribution visée pour les noms des dépendances (auto : cet ordinateur) |
| `--arch <architecture>` | architecture du paquet créé : x86_64, aarch64 (Raspberry Pi 64 bits), armv7 (32 bits), i686, riscv64, ppc64le, s390x, noarch |
| `--name N, --version V, --release R` | change le nom, la version ou la révision du paquet |
| `--bump` | révision + 1 |
| `--compress <gz\|xz\|bz2\|zst\|none>` | compression des archives tar et paquets Slackware |
| `--scripts` | garde les scripts d'installation du paquet d'origine |
| `--online` | cherche les dépendances en ligne et fournit les bibliothèques absentes de la cible |
| `--no-bundle` | ne fournit pas les bibliothèques manquantes |
| `--no-usrmerge` | garde /bin, /lib… tels quels (pas de passage vers /usr) |
| `--fixperms` | remet des droits et propriétaires « propres » |
| `--folder` | écrit un dossier de construction modifiable au lieu du paquet |
| `--test` | vérifie le paquet créé (TAMGA, puis lintian, rpmlint ou namcap) |
| `--snap-strict` | Snap : un snap fermé (dans son bac à sable, sur la base core24 : pareil sur toutes les distributions) au lieu d'un classique ; ses bibliothèques viennent d'Ubuntu 24.04 |
| `--with-java` | programme Java : inclut Java (Eclipse Temurin) dans le paquet |
| `--allow-installer` | autorise TAMGA à lancer un installateur install4j ou IzPack en mode silencieux (dossier temporaire, sans droits administrateur) |
| `--install` | installe aussitôt le paquet créé (sudo) |

Exemples :

```sh
tamga convert app.rpm --to deb    # un .rpm pour Debian, Ubuntu, Linux Mint
tamga convert app.deb --to rpm --install    # convertit, puis installe
tamga convert a.deb b.deb c.deb --to arch --out packages/    # plusieurs paquets d'un coup
tamga convert app.deb --to appimage    # un seul fichier qui se lance partout
tamga convert app.deb --to snap    # un Snap (classique)
tamga convert app.deb --to snap --snap-strict    # un Snap fermé, pareil sur toutes les distributions
tamga convert app.rpm --to flatpak    # un Flatpak (il faut le programme flatpak)
tamga convert script-tools.rpm --to deb --arch aarch64    # pour un Raspberry Pi en 64 bits (programmes sans code compilé)
tamga convert my-folder/ --to deb    # un dossier de construction se reconvertit
```

<a id="analyze-fr"></a>
#### `tamga analyze`

Montre ce que contient un paquet : nom, version, architecture, fichiers, programmes, bibliothèques utilisées, glibc minimale, dépendances déclarées.

```
tamga analyze <paquet> [--json]
```

Exemples :

```sh
tamga analyze app.AppImage    # marche aussi pour les AppImage, sans les lancer
```

<a id="deps-fr"></a>
#### `tamga deps`

Liste les dépendances dont le paquet converti aura besoin, et lesquelles sont installées, disponibles ou introuvables.

```
tamga deps <paquet> --to <format> [--distro …] [--online] [--json]
```

| Options | |
|---|---|
| `--to <format>` | format à créer : deb, rpm, arch, sh, appimage, snap, flatpak, slack, tar, slp |
| `--distro <auto\|debian\|fedora\|suse\|arch\|any>` | distribution visée pour les noms des dépendances (auto : cet ordinateur) |
| `--online` | cherche les dépendances en ligne et fournit les bibliothèques absentes de la cible |

Exemples :

```sh
tamga deps app.rpm --to deb --online
```

<a id="install-fr"></a>
#### `tamga install`

Installe plusieurs paquets d'un coup, avec une seule commande du gestionnaire de paquets (apt, dnf, zypper, pacman), qui s'occupe de leur ordre et des dépendances entre eux. Donnez un dossier (sous-dossiers compris), des fichiers, ou directement une archive .tar.gz / .zip qui contient des paquets. Les paquets qui ne sont pas au format du système sont d'abord convertis.

```
tamga install <paquets|dossier|archive>… [--yes]
```

| Options | |
|---|---|
| `--yes, -y` | ne demande pas avant d'installer |

Exemples :

```sh
tamga install LibreOffice_25.8_Linux_x86-64_deb/DEBS/    # tous les .deb d'un dossier
tamga install LibreOffice_25.8_Linux_x86-64_deb.tar.gz    # directement depuis l'archive téléchargée
tamga install *.rpm    # sous Linux Mint : convertis en .deb, puis installés ensemble
```

<a id="installed-fr"></a>
#### `tamga installed`

Liste les logiciels installés sur cet ordinateur : ceux du gestionnaire de paquets (dpkg, rpm, pacman) et ceux des installateurs .sh de TAMGA (★ : dans le menu des applications). Sous Windows : la liste « Applications », avec le dossier de chaque programme.

```
tamga installed [texte] [--json]
```

Exemples :

```sh
tamga installed office    # seulement ceux dont le nom ou le résumé contient « office »
```

<a id="repack-fr"></a>
#### `tamga repack`

Refait le fichier d'installation d'un logiciel installé à partir de ses fichiers sur le disque (réglages modifiés compris), de ses informations et de ses scripts. Par défaut dans son format (.deb sous Debian, Ubuntu, Linux Mint ; .rpm sous Fedora, openSUSE…), ou un autre avec --to. Rien n'est modifié sur l'ordinateur. Les programmes installés par `make install` ou un autre script ne sont pas connus du système : utilisez `tamga capture`.

```
tamga repack <logiciel> [--to <format>] [--out …] [options de convert]
```

| Options | |
|---|---|
| `--to <format>` | format à créer : deb, rpm, arch, sh, appimage, snap, flatpak, slack, tar, slp |
| `--out <dossier\|fichier>` | où enregistrer (plusieurs paquets : toujours un dossier) |
| `--arch <architecture>` | architecture du paquet créé : x86_64, aarch64 (Raspberry Pi 64 bits), armv7 (32 bits), i686, riscv64, ppc64le, s390x, noarch |

Exemples :

```sh
tamga repack gimp    # gimp_….deb dans le dossier Téléchargements
tamga repack gimp --to appimage    # le même programme en AppImage
tamga repack tamga:monappli --to deb    # un programme installé par un .sh de TAMGA
```

<a id="folder-fr"></a>
#### `tamga folder`

Fait un paquet d'un programme rangé tout entier dans un dossier (un jeu ou un logiciel décompressé). Une fois installé, il retrouve le même endroit s'il était déjà dans /opt ou /usr/local, sinon il va dans /opt/<nom> (ou là où dit --dest), avec une commande dans /usr/bin et son entrée de menu avec son icône.

```
tamga folder <dossier du programme> [--to <format>] [--name N] [--version V] [--exe programme] [--title T] [--dest /chemin] [--out …]
```

| Options | |
|---|---|
| `--to <format>` | format à créer : deb, rpm, arch, sh, appimage, snap, flatpak, slack, tar, slp |
| `--out <dossier\|fichier>` | où enregistrer (plusieurs paquets : toujours un dossier) |
| `--exe <programme>` | programme à lancer (relatif au dossier) |
| `--title T` | nom affiché dans le menu |
| `--dest <dossier>` | où va le programme une fois installé (par défaut : même endroit, ou /opt/<nom>) |

Exemples :

```sh
tamga folder ~/Jeux/SuperJeu-2.1    # superjeu_2.1-1_amd64.deb (version lue dans le nom du dossier)
```

<a id="capture-fr"></a>
#### `tamga capture`

Installation capturée, comme checkinstall. La préparation (--build, par ex. `./configure --prefix=/usr && make`) est lancée en tant que vous. L'installation (--run, par ex. `make install` ou `sh ./install.sh`) est lancée en administrateur dans une copie du système mise à l'écart (overlayfs) : rien n'est installé pour de vrai. TAMGA garde les fichiers NOUVEAUX qu'elle aurait posés et en fait un vrai paquet, qui s'installe et se désinstalle proprement. Les fichiers déjà présents sur le système (ex. /etc/hosts) ne sont jamais repris. TAMGA lit les fichiers du projet pour trouver les commandes, son nom et sa version : autotools (configure, configure.ac, autogen.sh), CMake, Meson, Makefile, Python (pyproject.toml, setup.py, requirements.txt), npm (package.json avec « bin »), Electron (electron-builder), Cargo (Rust), Go, qmake (Qt), SCons, install.sh ; Gradle et Maven fabriquent un .jar que TAMGA empaquette ensuite comme tout programme Java. Pour les autres projets, il reprend les commandes écrites dans INSTALL, README ou BUILDING (en suivant les « cd » entre elles). Il dit quels outils de fabrication manquent, et quels paquets du système la documentation demande.

```
tamga capture <dossier de code source|script.sh|lien> [--install] [--build "commande"] [--run "commande"] [--to <format>] [--name N] [--version V] [--out …]
```

| Options | |
|---|---|
| `--to <format>` | format à créer : deb, rpm, arch, sh, appimage, snap, flatpak, slack, tar, slp |
| `--out <dossier\|fichier>` | où enregistrer (plusieurs paquets : toujours un dossier) |
| `--build "…"` | commande de préparation (lancée en tant que vous) |
| `--run "…"` | commande d'installation (capturée) |
| `--install` | installer tout de suite, en une fois et avec un seul mot de passe : outils manquants, fabrication, paquet pour cet ordinateur (gardé dans Téléchargements), installation |
| `--json` | seulement montrer ce que TAMGA a compris du projet (commandes, nom, version, outils manquants, documentation), sans rien lancer |

Exemples :

```sh
tamga capture ~/src/hello-2.12.1    # configure, make, puis make install capturé → hello_2.12.1-1_amd64.deb
tamga capture monappli-1.4-installer.sh --to rpm    # un script d'installation « maison »
tamga capture https://github.com/junegunn/fzf --install    # un lien : TAMGA télécharge la dernière version publiée, installe Go, fabrique fzf, fait le paquet et l'installe (un seul mot de passe)
tamga capture ~/src/hexyl    # un programme Rust (Cargo.toml) : cargo build, puis ses programmes installés dans /usr/bin
```

<a id="port-fr"></a>
#### `tamga port`

Windows seulement. TamgaPort : rend un programme Windows portable, sur une clé USB. « start » note l'état de Windows ; installez ensuite le programme comme d'habitude ; « finish » trouve ce qui a changé (son dossier, son programme principal, ses réglages, ses clés du registre) et, avec --out, le range sur la clé avec le menu TamgaPort.exe. Sur n'importe quel PC, le menu (ou TamgaPort.exe « <programme> ») lance le programme : ses réglages viennent de la clé et y retournent à sa fermeture, et le PC retrouve ce qu'il avait avant. Les programmes qui ont besoin d'un pilote, d'un service Windows ou d'une activation liée au PC ne peuvent pas devenir portables.

```
tamga port start | finish [--out E:\] [--name N] [--exe X.exe] | list E:\
```

| Options | |
|---|---|
| `--out E:\` | la clé USB (ou un dossier) : TamgaPort\<programme> et TamgaPort.exe y sont écrits |
| `--name N` | nom du programme portable (par défaut : celui que montre Windows) |
| `--exe X.exe` | programme à lancer, si ce n'est pas celui de son raccourci |

Exemples :

```sh
tamga port start    # puis installez le programme comme d'habitude
tamga port finish --out E:\    # → E:\TamgaPort\Notepad++\ et E:\TamgaPort.exe
```

<a id="repair-fr"></a>
#### `tamga repair`

Répare un paquet qui a oublié certaines de ses dépendances (« reparer » marche aussi) : son programme utilise une bibliothèque que le paquet ne demande pas, et ne démarre pas (par exemple un .deb qui a besoin de libasound2 sans le dire). TAMGA lit les bibliothèques réellement utilisées par les programmes, garde les dépendances du paquet et n'ajoute que celles qui manquent ; sur Debian, Ubuntu ou Kali, il demande à apt ce qu'apportent déjà les dépendances déclarées. Le paquet garde son format, ses fichiers et ses scripts ; sa révision augmente de un pour qu'il remplace celui, abîmé, qui est déjà installé. Seuls les paquets .deb, .rpm et Arch déclarent des dépendances.

```
tamga repair <paquet.deb|.rpm|.pkg.tar.zst> … [--distro D] [--out dossier] [--online] [--install]
```

| Options | |
|---|---|
| `--out <dossier\|fichier>` | où enregistrer (plusieurs paquets : toujours un dossier) |
| `--distro <auto\|debian\|fedora\|suse\|arch\|any>` | distribution visée pour les noms des dépendances (auto : cet ordinateur) |
| `--online` | cherche les dépendances en ligne et fournit les bibliothèques absentes de la cible |
| `--install` | installe aussitôt le paquet créé (sudo) |

Exemples :

```sh
tamga repair Freebuff-0_0_211-linux-amd64.deb    # ajoute libasound2t64, libgbm1… → freebuff_0.0.211-1_amd64.deb
tamga repair monappli.rpm --install    # réparer, puis installer avec dnf ou zypper
```

<a id="appimages-fr"></a>
#### `tamga appimages`

Met à jour vos AppImage (les mots anglais marchent aussi : « list », « check », « update »…). TAMGA regarde dans le dossier d'AppImageLauncher (et les dossiers qu'il surveille, lus dans ~/.config/appimagelauncher.cfg), ~/Applications, ~/AppImages, Téléchargements, Bureau, ~/.local/bin, ~/bin, /opt et les dossiers que vous ajoutez. Beaucoup d'AppImage disent où paraissent leurs nouvelles versions (zsync ou versions GitHub) ; pour les autres, donnez le projet GitHub avec « source ». TAMGA compare l'empreinte du fichier avec celle de la dernière version, télécharge la nouvelle, la vérifie et la met à la place de l'ancienne — même dossier, même nom : les raccourcis du menu marchent toujours. L'ancienne version est gardée de côté : « ancienne » la remet, « corbeille » la met à la Corbeille.

```
tamga appimages [liste | verifier | maj [FICHIER…] | ancienne FICHIER | corbeille FICHIER | source FICHIER https://github.com/… | dossier CHEMIN] [--json]
```

| Options | |
|---|---|
| `--json` | avec liste et verifier : résultat lisible par un programme |

Exemples :

```sh
tamga appimages verifier    # quelles AppImage ont une nouvelle version
tamga appimages maj    # toutes les mettre à jour (les anciennes versions sont gardées de côté)
tamga appimages source Obsidian-1.7.7.AppImage https://github.com/obsidianmd/obsidian-releases    # dire à TAMGA où paraissent les mises à jour d'une AppImage
```

<a id="disque-fr"></a>
#### `tamga disque`

Graver et copier (les mots anglais marchent aussi : « tamga disc », « --name »…). « iso » fait une image ISO d'un dossier : un seul fichier .iso qui contient tout le dossier, à graver plus tard, à mettre sur une clé USB ou à ouvrir dans une machine virtuelle ; le dossier n'est pas modifié. Linux : ISO 9660 niveau 3 (fichiers de plus de 4 Go), Rock Ridge et Joliet, faits par xorriso (installé avec --oui s'il manque). Windows : ISO 9660 et UDF, faits par IMAPI2, qui fait partie de Windows. TAMGA dit sur quel disque l'image tient (CD, DVD, Blu-ray…). « lecteurs » liste les graveurs de CD, DVD et Blu-ray et le disque de chacun. « graver » grave des fichiers et des dossiers sur un disque de données (CD, DVD, Blu-ray) lisible par tous les ordinateurs, puis l'éjecte ; sans --graveur, TAMGA prend le graveur qui a un disque vierge. Un disque réinscriptible qui contient déjà des fichiers n'est effacé qu'avec --effacer. Le disque est clôturé à la fin (plus rien ne pourra y être ajouté, il se lit partout), sauf avec --ne-pas-cloturer : il reste alors ouvert, et --ajouter y ajoute plus tard des fichiers (ceux déjà gravés restent). « graver-image » (ou « graver-iso ») grave une image de disque telle quelle : .iso (une distribution Linux, une sauvegarde…), et les images des autres programmes : .cue/.bin (CDRWIN, ImgBurn), .nrg (Nero), .ccd/.img (CloneCD), .toc (cdrdao), .mds/.mdf (Alcohol 120 %), .cdi (DiscJuggler), .isz (UltraISO), .daa (PowerISO), .gbi (gBurner), .uif (MagicISO), .mdx (DAEMON Tools, Alcohol 2.0) — --mot-de-passe pour une image protégée —, .ecm, .chd (MAME), .c2d (Roxio), .cif (Easy CD Creator), .b5t/.b6t (BlindWrite), .cso (PSP), et ces mêmes images compressées en .gz ou .xz (.iso.gz, .bin.xz…). Un disque de fichiers est gravé comme une image ISO ; un CD audio, un CD mixte, un Vidéo CD ou un disque de jeu est gravé sur un CD d'un seul coup, secteur par secteur (Linux : cdrdao, installé avec --oui s'il manque ; Windows : CD audio seulement, avec IMAPI2). Options de gravure, comme dans Nero : --vitesse (« vitesses » donne celles que le graveur accepte avec le disque mis), --essai (un essai d'abord, laser éteint, rien n'est écrit ; Linux, CD-R/RW et DVD-R/RW), --verifier (le disque relu et comparé après la gravure), --copies N (TAMGA attend tout seul chaque disque vierge) ; la protection contre les coupures d'écriture (Burn-Proof et autres) est mise d'office quand le graveur la connaît. « cd-audio » (ou « musique ») fait un CD audio qui se lit partout (chaîne hi-fi, voiture) : des morceaux de toutes sortes (MP3, FLAC, WAV, OGG, Opus, AAC/M4A, ALAC, WMA, AIFF, APE…) ou le son de vidéos, convertis en musique de CD par ffmpeg (installé avec --oui s'il manque ; Windows : avec winget), dans l'ordre donné (un dossier donne ses morceaux dans l'ordre des noms) ; --pause N met N secondes de silence entre les morceaux (0 à 10, 2 d'office) ; les titres sont écrits sur le CD (CD-TEXT, Linux) d'après les étiquettes des fichiers, --titre et --artiste nomment le CD ; --liste montre seulement les morceaux et la durée totale. Les morceaux protégés contre la copie (DRM) sont refusés clairement. « dvd-video » (Linux) fait de vidéos de toutes sortes un DVD pour lecteur de salon : PAL d'office (--ntsc pour l'Amérique du Nord et le Japon), un titre qui enchaîne toutes les vidéos, un chapitre au début de chaque vidéo et toutes les 5 minutes (--chapitres N ; 0 : un par vidéo seulement) ; TAMGA choisit tout seul la taille de l'image et la qualité et remplit tout le disque (comme DeVeDe) jusqu'à la qualité la plus haute d'un DVD, --qualite-normale garde une qualité normale ; bandes noires s'il le faut, jamais d'image coupée ni déformée ; une vidéo sans son reçoit un silence. Toutes les pistes de son des vidéos sont gardées (8 au plus : français, anglais…), et leurs sous-titres en texte (dans la vidéo, ou fichiers .srt, .ass, .ssa, .vtt posés à côté avec le même nom, comme film.fr.srt), rangés par langue dans les pistes du DVD ; --sous-titres-affiches montre les premiers sous-titres dès le début. ffmpeg, dvdauthor et genisoimage sont installés avec --oui s'ils manquent. --iso FICHIER.iso enregistre seulement l'image du disque ; --liste montre les vidéos et ce que TAMGA choisira. « vcd », « svcd » et « cvd » (Linux) mettent les vidéos sur un CD pour lecteur de salon (les lecteurs de DVD les lisent aussi) : VCD (352×288, environ 80 minutes, une qualité fixe imposée par sa norme), SVCD (480×576, plus beau, 35 à 60 minutes) ou CVD (352×576, entre les deux) ; le SVCD et le CVD remplissent aussi tout le CD, --qualite-normale garde une qualité normale. ffmpeg, vcdimager et cdrdao sont installés avec --oui s'ils manquent. --image FICHIER.cue enregistre seulement l'image du disque (.cue + .bin). « divx », « mkv », « hevc » et « mp4 » (Linux et Windows) font des vidéos des fichiers que lisent les lecteurs de DVD DivX, les télés, les consoles et les ordinateurs, gravés sur un disque de données (CD, DVD, Blu-ray) : DivX en AVI (Xvid marqué DX50, son MP3, jusqu'à 720×576, 30 images par seconde au plus), MKV H.264, MKV HEVC (H.265) ou MP4 H.264 (son AAC, jusqu'à 1920×1080, jamais agrandi) ; TAMGA choisit tout seul la taille de l'image et la qualité de chaque vidéo et remplit tout le disque (le disque mis, ou un DVD de 4,7 Go), jusqu'à la qualité la plus haute du format ; --qualite-normale garde une qualité normale. --dossier DOSSIER enregistre seulement les vidéos converties (pour une clé USB). ffmpeg est installé avec --oui s'il manque ; sous Fedora et openSUSE, dont le ffmpeg n'a ni H.264 ni HEVC, --oui ajoute RPM Fusion ou Packman et installe le ffmpeg complet. « image » dit ce que contient une image. « convertir » transforme une image en .iso (disque de fichiers), ou en .bin + .cue s'il y a de la musique (un .bin par piste) ; l'image d'origine ne change pas, le résultat va à côté. « effacer » vide un disque réinscriptible (CD-RW, DVD±RW, BD-RE) pour le réutiliser ; --complet réécrit chaque secteur (plus long, pour un disque qui pose problème). « copier » copie un CD, DVD ou Blu-ray de données dans une image ISO (dans Téléchargements, au nom du disque) ; un disque gravé en une fois est copié secteur par secteur (un disque qui démarre reste démarrable). Les disques du commerce protégés contre la copie et les CD audio ne sont pas copiés.

```
tamga disque lecteurs | vitesses [--graveur ID] | graver <fichiers ou dossiers…> [--graveur ID] [--nom NOM] [--ajouter | --effacer] [--ne-pas-cloturer] [--vitesse 16x] [--essai | --essai-seul] [--verifier] [--copies N] [--oui] | graver-image <image> [--graveur ID] [--effacer] [--ne-pas-cloturer] [--vitesse 16x] [--essai | --essai-seul] [--verifier] [--copies N] [--oui] | cd-audio <morceaux ou dossiers…> [--pause N] [--titre T] [--artiste A] [--sans-titres] [--liste] [--graveur ID] [--effacer] [--vitesse 16x] [--essai] [--copies N] [--oui] | dvd-video <vidéos ou dossiers…> [--ntsc] [--qualite-normale] [--chapitres N] [--titre T] [--sous-titres-affiches] [--iso FICHIER.iso] [--liste] [--graveur ID] [--effacer] [--vitesse 8x] [--essai] [--verifier] [--copies N] [--oui] | vcd | svcd | cvd <vidéos ou dossiers…> [--ntsc] [--qualite-normale] [--titre T] [--image FICHIER.cue] [--liste] [--graveur ID] [--effacer] [--vitesse 16x] [--essai] [--copies N] [--oui] | divx | mkv | hevc | mp4 <vidéos ou dossiers…> [--qualite-normale] [--titre T] [--dossier DOSSIER] [--liste] [--graveur ID] [--effacer] [--vitesse 16x] [--essai] [--verifier] [--copies N] [--oui] | effacer [--graveur ID] [--complet] [--oui] | copier [--lecteur ID] [--out FICHIER.iso] | image <image> | convertir <image> [--out FICHIER] | iso <dossier> [--nom NOM] [--out FICHIER.iso] [--oui]
```

| Options | |
|---|---|
| `--nom NOM` | nom du disque (majuscules, chiffres et _, 32 au plus) ; sans lui : d'après le nom du dossier |
| `--out FICHIER.iso` | où ranger l'image ; sans lui : à côté du dossier |
| `--graveur ID (ou --lecteur)` | le graveur ou le lecteur (comme le montre « lecteurs » : /dev/sr0 sous Linux) |
| `--ajouter` | avec graver : ajouter les fichiers à un disque resté ouvert (ceux déjà gravés restent) |
| `--mot-de-passe MOT` | le mot de passe d'une image protégée (.isz, .daa, .gbi, .uif, .mdx), choisi quand elle a été faite |
| `--ne-pas-cloturer` | laisser le disque ouvert, pour y ajouter des fichiers plus tard (sans elle : clôturé, lisible partout) |
| `--effacer` | avec graver : effacer un disque réinscriptible qui contient déjà des fichiers |
| `--vitesse 16x` | vitesse de gravure : 16 ou 16x (fois), 4234k (ko/s), max (la plus rapide, sans elle) ; « vitesses » donne celles que le graveur accepte avec le disque mis |
| `--essai` | un essai d'abord, laser éteint (rien n'est écrit), puis la vraie gravure (Linux ; CD-R/RW et DVD-R/RW seulement) ; --essai-seul : l'essai seul |
| `--verifier` | relire le disque après la gravure et le comparer (un disque abîmé est repéré) |
| `--copies N` | graver N disques l'un après l'autre : TAMGA attend tout seul le disque vierge suivant |
| `--pause N` | avec cd-audio : secondes de silence entre les morceaux (0 à 10 ; sans elle : 2) |
| `--titre T / --artiste A` | avec cd-audio : titre et artiste du CD (CD-TEXT) ; --sans-titres : pas de titres sur le CD |
| `--liste` | avec cd-audio : montrer seulement les morceaux et la durée totale |
| `--ntsc` | avec dvd-video, vcd, svcd, cvd : NTSC (Amérique du Nord, Japon) ; sans elle : PAL |
| `--qualite-normale` | avec dvd-video, svcd, cvd, divx, mkv, hevc, mp4 : qualité normale au lieu de remplir tout le disque |
| `--chapitres N` | avec dvd-video : un chapitre toutes les N minutes (0 : un par vidéo seulement ; sans elle : 5) |
| `--sous-titres-affiches` | avec dvd-video : les premiers sous-titres affichés dès le début |
| `--iso FICHIER.iso` | avec dvd-video : enregistrer seulement l'image du DVD |
| `--dossier DOSSIER` | avec divx, mkv, hevc, mp4 : enregistrer seulement les vidéos converties dans ce dossier |
| `--image FICHIER.cue` | avec vcd, svcd, cvd : enregistrer seulement l'image du CD (.cue + .bin) |
| `--complet` | avec effacer : effacement complet (chaque secteur) |
| `--oui` | ne rien demander (effacer sans demander ; installer xorriso s'il manque, sous Linux) |

Exemples :

```sh
tamga disque graver ~/Images/Vacances ~/Documents/lettre.pdf    # un dossier et un fichier gravés sur le disque vierge
tamga disque graver ~/Documents --ne-pas-cloturer    # disque laissé ouvert…
tamga disque graver ~/Images/Nouvelles --ajouter    # …et fichiers ajoutés plus tard
tamga disque graver-iso debian-13.2.0-amd64-netinst.iso    # un disque d'installation de Linux
tamga disque graver ~/Musique --vitesse 8x --essai --verifier    # à 8x, un essai d'abord, vérifié après
tamga disque graver-image fete.iso --copies 5    # cinq disques de la même image
tamga disque cd-audio ~/Musique/Album    # un album sur un CD audio, titres compris
tamga disque cd-audio *.mp3 --pause 0 --titre "Fête" --liste    # morceaux enchaînés ; durée totale montrée avant de graver
tamga disque dvd-video ~/Vidéos/Vacances    # les vidéos des vacances sur un DVD pour la télé (PAL, tout le disque rempli)
tamga disque dvd-video film.mkv --ntsc --iso film.iso    # seulement l'image du DVD en NTSC, à graver plus tard
tamga disque vitesses    # les vitesses du graveur avec le disque mis
tamga disque effacer    # vider le disque réinscriptible du graveur
tamga disque copier    # le disque du lecteur copié dans une image ISO
tamga disque lecteurs    # les graveurs et leurs disques
tamga disque iso ~/Images/Vacances    # Vacances.iso à côté du dossier
tamga disque iso ./site --nom MON_SITE --out /tmp/site.iso    # nom et emplacement choisis
```

<a id="cle-fr"></a>
#### `tamga cle`

Mettre une image sur une clé USB, pour démarrer un ordinateur avec (les mots anglais marchent aussi : « tamga usb write », « --erase »…). Une .iso de Linux (Ubuntu, Fedora, Mint, Debian…) ou une image de disque .img (Raspberry Pi…) est copiée telle quelle sur la clé, puis relue et comparée à l'image. Tout ce qu'il y a sur la clé est effacé : il faut --effacer. Seules les clés et disques USB sont proposés, jamais le disque du système ; avec plusieurs clés, --cle en choisit une. Juste avant d'écrire, TAMGA vérifie encore que c'est la même clé (taille, numéro de série). Le mot de passe d'administrateur est demandé (Linux : sudo ; Windows : la fenêtre « Voulez-vous autoriser… »). Une .iso d'installation de Windows (10, 11), ou une autre .iso qui démarre les ordinateurs UEFI sans être la copie d'un disque, est préparée autrement : la clé est formatée en FAT32 et les fichiers sont copiés ; install.wim, trop gros pour FAT32, est découpé en install.swm, install2.swm… (l'installation de Windows les lit). Cette clé démarre les ordinateurs UEFI (presque tous depuis 2012). Linux a besoin pour cela de dosfstools et de wimlib : --oui les installe.

```
tamga cle liste | image <image> | ecrire <image> [--cle ID] --effacer [--oui]
```

| Options | |
|---|---|
| `--cle ID` | la clé (comme la montre « liste » : /dev/sdb sous Linux, disk:2 sous Windows) |
| `--oui` | Linux : installer ce qui manque sans demander (dosfstools, wimlib, pour une clé d'installation de Windows) |
| `--effacer` | avec ecrire : tu acceptes que tout ce qu'il y a sur la clé soit effacé (sans lui, rien n'est écrit) |

Exemples :

```sh
tamga cle liste    # les clés USB branchées
tamga cle image ubuntu-24.04.3-desktop-amd64.iso    # cette image démarre-t-elle depuis une clé ?
tamga cle ecrire ubuntu-24.04.3-desktop-amd64.iso --effacer    # une clé qui démarre Ubuntu
tamga cle ecrire Fedora-Workstation-Live-43.iso --cle /dev/sdc --effacer    # sur la clé choisie
tamga cle ecrire Win11_25H2_French_x64.iso --effacer --oui    # une clé d'installation de Windows 11
```

<a id="suivre-fr"></a>
#### `tamga suivre`

Suit un logiciel que son éditeur ne publie que pour certaines distributions (les mots anglais marchent aussi : « tamga follow add », « --package »…). La source peut être une ligne d'APT (« deb [signed-by=…] https://… stable main »), un fichier .repo (contenu ou adresse ; sa clé « gpgkey= » est importée), un projet GitHub, le fichier de mises à jour d'un programme Electron (latest-linux.yml) ou un simple lien. TAMGA importe la clé de l'éditeur et vérifie la signature du dépôt (InRelease, repomd.xml.asc), puis l'empreinte de chaque paquet ; sans clé, il vérifie l'empreinte publiée, sinon seul le HTTPS protège le téléchargement, et TAMGA le dit. Quand le dépôt lui-même n'est pas signé, un paquet .rpm signé par l'éditeur est vérifié avec la clé. Le paquet est converti pour cet ordinateur s'il le faut, puis installé. Une vérification en arrière-plan (minuteur systemd de l'utilisateur : 10 minutes après le démarrage, puis toutes les 12 heures) envoie une notification quand une nouvelle version paraît ; avec le réglage « Installer automatiquement », elle lance aussi l'installation (mot de passe administrateur demandé). Le logiciel reste un paquet normal du système. « systeme <nom> » le confie au gestionnaire de mises à jour du système (Logithèque, Discover, gestionnaire de mises à jour de Mint, apt, dnf, zypper, pacman) : quand le dépôt de l'éditeur est fait pour ce système et que sa clé a été importée, TAMGA ajoute ce dépôt au système avec la clé ; sinon il tient un dépôt local (/var/lib/tamga/depot) qu'un service système sans droits (tamga-depot) remplit avec les nouvelles versions, vérifiées et converties. « reprendre <nom> » enlève ce que TAMGA a ajouté ; le logiciel reste installé. Sur GitHub, TAMGA vérifie aussi la signature et les listes d'empreintes publiées à côté du fichier (.asc, .sig, SHA256SUMS, .DIGEST…). Un jeton GitHub dans GITHUB_TOKEN (ou GH_TOKEN) est utilisé s'il est là : plus de 60 vérifications par heure.

```
tamga suivre ajouter <source> [--paquet NOM] [--cle FICHIER|ADRESSE] [--nom NOM] [--code] [--oui] | liste [--json] | verifier [--installer] [--notifier] | installer <nom> | systeme [<nom>] | reprendre <nom> | retirer <nom>
```

| Options | |
|---|---|
| `--paquet NOM` | paquet à suivre dans un dépôt APT ou RPM (sans : celui nommé dans la source, ou le seul) |
| `--cle FICHIER\|ADRESSE` | clé de l'éditeur (.asc, .gpg), fichier ou adresse https:// (sans : TAMGA cherche la clé qui a signé le dépôt — serveur de clés, site du dépôt — et ne la garde que si la signature est vérifiée) |
| `--nom NOM` | nom court du logiciel suivi |
| `--code` | suivre le code source du projet (GitHub, GitLab, Codeberg) : TAMGA le fabrique et l'installe à chaque nouvelle version publiée (un seul mot de passe) |
| `--oui` | installer tout de suite sans demander |
| `--installer` | avec verifier : installer aussi les nouvelles versions |
| `--notifier` | avec verifier : notification du bureau (utilisé par la vérification en arrière-plan) |

Exemples :

```sh
tamga suivre ajouter "deb [arch=amd64] https://packages.microsoft.com/repos/code stable main"    # VS Code : TAMGA choisit le paquet code et trouve lui-même la clé de Microsoft
tamga suivre ajouter "deb [arch=amd64] https://packages.microsoft.com/repos/code stable main" --paquet code --cle https://packages.microsoft.com/keys/microsoft.asc    # VS Code depuis le dépôt APT signé de Microsoft, converti en .rpm sur Fedora
tamga suivre ajouter https://github.com/sharkdp/bat    # dernière version publiée d'un projet GitHub
tamga suivre ajouter https://codeberg.org/nsxiv/nsxiv --code    # un projet publié seulement en code source : refait à chaque nouvelle version
tamga suivre verifier    # chercher les nouvelles versions maintenant
tamga suivre systeme bat    # ses mises à jour arrivent maintenant avec celles du système (dnf upgrade, Logithèque…)
tamga suivre reprendre bat    # TAMGA le reprend et enlève ce qu'il avait ajouté au système
```

<a id="installer-fr"></a>
#### `tamga installer`

Crée d'un coup tous les installateurs d'un programme Java : paquets Linux, setup.exe et version portable pour Windows. Avec --with-java, Java est inclus ; --arch choisit la machine pour Linux (aarch64 : Raspberry Pi 64 bits, avec le Java ARM).

```
tamga installer <programme.jar> [--for deb,rpm,rpm-suse,arch,sh,tar,win-setup,win-portable] [--with-java] [--arch A] [--out dossier] [--title T] [--name N] [--version V] [--icon image.png] [--category C] [--license fichier] [--languages fr,en,tr] [--publisher P] [--summary S] [--url U]
```

Exemples :

```sh
tamga installer Jeu.jar --for deb,rpm,win-setup --with-java
tamga installer Jeu.jar --for deb --with-java --arch aarch64    # pour un Raspberry Pi 4 ou 5 en 64 bits
```

<a id="windows-fr"></a>
#### `tamga windows`

Fait un installateur Windows (setup.exe : 7 langues, licence, raccourcis, désinstallation dans « Applications ») et une version portable à partir d'un programme Windows (.exe ou son dossier). Marche depuis Linux et depuis Windows. Pour Windows 10 et 11 en 64 bits.

```
tamga windows <programme.exe|dossier> [--exe principal.exe] [--for win-setup,win-portable] [--out dossier] [--title T] [--version V] [--publisher P] [--icon image.png] [--license fichier] [--languages fr,en]
```

Exemples :

```sh
tamga windows "C:\Program Files\7-Zip" --for win-portable    # à partir du dossier d'un programme installé (voir `tamga installed` sous Windows)
```

<a id="jar-fr"></a>
#### `tamga jar`

Récupère le programme Java d'un paquet ou d'un installateur en un seul .jar qui se lance (java -jar).

```
tamga jar <paquet|installateur> [--out dossier|fichier.jar] [--allow-installer]
```

<a id="system-fr"></a>
#### `tamga system`

Ce que TAMGA sait de cet ordinateur (distribution, famille, processeur, glibc, outils), en JSON.

```
tamga system
```

<a id="update-fr"></a>
#### `tamga update`

Cherche une nouvelle version de TAMGA sur GitHub (fichier vérifié par SHA-256) et l'installe de la même façon que TAMGA a été installé.

```
tamga update [--check] [--yes] [--json]
```

| Options | |
|---|---|
| `--check` | seulement chercher |
| `--yes, -y` | installer sans demander |

### Options valables partout

| | |
|---|---|
| `--verbose, -v` | affiche tout ce que fait TAMGA (aussi écrit dans ~/.cache/tamga/journal.log) |
| `--json` | sortie lisible par un programme (analyze, deps, installed, system, update) |
| `--version` | version de TAMGA |
| `help [commande]` | aide générale, ou aide d'une commande |

### Formats

Lus : .deb, .rpm, Arch (.pkg.tar.zst…), .sh de TAMGA, AppImage, Snap, Flatpak (avec le programme flatpak), Slackware (.txz .tgz…), archives tar, Stampede .slp, Solaris .pkg, programmes Java (.jar), installateurs install4j et IzPack (avec `--allow-installer`).

Écrits (`--to`) : `deb`, `rpm`, `arch`, `sh`, `appimage`, `snap`, `flatpak`, `slack`, `tar`, `slp`.

Snap : « classique » par défaut (installé avec `sudo snap install --dangerous --classic`), ou « fermé » avec `--snap-strict` (installé avec `sudo snap install --dangerous`). Flatpak : il faut le programme flatpak ; sa base (Freedesktop 25.08, ou GNOME 50 pour les programmes GTK, KDE pour les programmes Qt) vient de Flathub à l'installation (`flatpak install --user`).

### Fichiers

`~/.config/tamga/settings.json` : réglages, communs avec la fenêtre. `~/.cache/tamga/journal.log` : journal détaillé (`--verbose`).


---

## Komut satırında TAMGA

TAMGA'nın penceresinde yaptığı her şey bir terminalde de `tamga` komutuyla yapılabilir (TAMGA ile birlikte kurulur). Uyarılar ve hatalar terminalin dilinde, diğer iletiler Fransızca ve İngilizce gösterilir. `tamga help <komut>` bir komutu kendi dilinizde açıklar, `man tamga` bu kılavuzu gösterir.

### Komutlar

| | |
|---|---|
| [`tamga convert`](#convert-tr) | Bir ya da birden çok paketi (veya bir yapım klasörünü) başka bir biçime dönüştürür. |
| [`tamga analyze`](#analyze-tr) | Bir paketin içeriğini gösterir: ad, sürüm, mimari, dosyalar, programlar, kullanılan kütüphaneler, en düşük glibc, belirtilen bağımlılıklar. |
| [`tamga deps`](#deps-tr) | Dönüştürülen paketin ihtiyaç duyacağı bağımlılıkları ve hangilerinin kurulu, bulunabilir ya da eksik olduğunu listeler. |
| [`tamga install`](#install-tr) | Birden çok paketi tek seferde, paket yöneticisinin (apt, dnf, zypper, pacman) tek bir komutuyla kurar; sıralarını ve aralarındaki bağımlılıkları o halleder. |
| [`tamga installed`](#installed-tr) | Bu bilgisayarda kurulu yazılımları listeler: paket yöneticisinden (dpkg, rpm, pacman) ve TAMGA .sh yükleyicilerinden gelenler (★: uygulama menüsünde). |
| [`tamga repack`](#repack-tr) | Kurulu bir yazılımın kurulum dosyasını diskteki dosyalarından (değiştirilmiş ayarlar dahil), bilgilerinden ve betiklerinden yeniden oluşturur. |
| [`tamga folder`](#folder-tr) | Tamamı tek bir klasörde duran bir programdan (açılmış bir oyun ya da yazılım) paket yapar. |
| [`tamga capture`](#capture-tr) | checkinstall gibi kaydedilmiş kurulum. |
| [`tamga port`](#port-tr) | Yalnızca Windows. |
| [`tamga repair`](#repair-tr) | Bazı bağımlılıklarını unutmuş bir paketi onarır (« reparer » da çalışır): programı, paketin istemediği bir kütüphaneyi kullanır ve başlamaz (örneğin libasound2'ye ihtiyaç duyup bunu belirtmeyen bir .deb). |
| [`tamga appimages`](#appimages-tr) | AppImage'larınızı günceller (Fransızca sözcükler de çalışır: « liste », « verifier », « maj »…). |
| [`tamga disc`](#disque-tr) | Yazma ve kopyalama (Fransızca sözcükler de çalışır: « tamga disque », « --nom »…). |
| [`tamga usb`](#cle-tr) | Bir bilgisayarı başlatmak için bir kalıbı USB belleğe koyar (Fransızca sözcükler de çalışır: « tamga cle ecrire », « --effacer »…). |
| [`tamga follow`](#suivre-tr) | Yayıncısının yalnızca bazı dağıtımlar için yayımladığı bir yazılımı izler (Fransızca sözcükler de çalışır: « tamga suivre ajouter », « --paquet »…). |
| [`tamga installer`](#installer-tr) | Bir Java programının tüm yükleyicilerini tek seferde yapar: Linux paketleri, Windows setup.exe'si ve taşınabilir sürüm. |
| [`tamga windows`](#windows-tr) | Bir Windows programından (.exe ya da klasörü) bir Windows yükleyicisi (setup.exe: 7 dil, lisans, kısayollar, « Uygulamalar »da kaldırıcı) ve taşınabilir bir sürüm yapar. |
| [`tamga jar`](#jar-tr) | Bir paketin ya da yükleyicinin Java programını çalıştırılabilir tek bir .jar olarak çıkarır (java -jar). |
| [`tamga system`](#system-tr) | TAMGA'nın bu bilgisayar hakkında bildikleri (dağıtım, aile, işlemci, glibc, araçlar), JSON olarak. |
| [`tamga update`](#update-tr) | GitHub'da TAMGA'nın yeni bir sürümünü arar (dosya SHA-256 ile doğrulanır) ve TAMGA nasıl kurulduysa öyle kurar. |

<a id="convert-tr"></a>
#### `tamga convert`

Bir ya da birden çok paketi (veya bir yapım klasörünü) başka bir biçime dönüştürür. Bağımlılıklar hedef dağıtıma göre çevrilir. Windows'ta da çalışır (dağıtımı --distro ile seçin); orada paket kurulamaz (--install), yapım klasörü (--folder) kullanılamaz ve AppImage'a kütüphane eklenemez: TAMGA bunu dönüştürmeden önce açıklar.

```
tamga convert <paket>… --to <biçim> [seçenekler]
```

| Seçenekler | |
|---|---|
| `--to <biçim>` | oluşturulacak biçim: deb, rpm, arch, sh, appimage, snap, flatpak, slack, tar, slp |
| `--out <klasör\|dosya>` | nereye kaydedileceği (birden çok paket: her zaman bir klasör) |
| `--distro <auto\|debian\|fedora\|suse\|arch\|any>` | bağımlılık adları için hedef dağıtım (auto: bu bilgisayar) |
| `--arch <mimari>` | oluşturulan paketin mimarisi: x86_64, aarch64 (64 bit Raspberry Pi), armv7 (32 bit), i686, riscv64, ppc64le, s390x, noarch |
| `--name N, --version V, --release R` | paketin adını, sürümünü ya da düzeltme numarasını değiştirir |
| `--bump` | düzeltme numarası + 1 |
| `--compress <gz\|xz\|bz2\|zst\|none>` | tar ve Slackware paketlerinin sıkıştırması |
| `--scripts` | özgün paketin kurulum betiklerini korur |
| `--online` | bağımlılıkları çevrim içi arar ve hedefte olmayan kütüphaneleri pakete ekler |
| `--no-bundle` | eksik kütüphaneleri eklemez |
| `--no-usrmerge` | /bin, /lib… olduğu gibi kalır (/usr'a taşınmaz) |
| `--fixperms` | dosya izinlerini ve sahiplerini düzeltir |
| `--folder` | paket yerine düzenlenebilir bir yapım klasörü yazar |
| `--test` | oluşturulan paketi denetler (TAMGA, sonra lintian, rpmlint ya da namcap) |
| `--snap-strict` | Snap: classic yerine kapalı bir snap (kendi kum havuzunda, core24 tabanında: tüm dağıtımlarda aynı); kütüphaneleri Ubuntu 24.04'ten gelir |
| `--with-java` | Java programı: Java'yı (Eclipse Temurin) pakete ekler |
| `--allow-installer` | TAMGA'nın install4j ya da IzPack yükleyicisini sessizce çalıştırmasına izin verir (geçici klasör, yönetici hakkı olmadan) |
| `--install` | oluşturulan paketi hemen kurar (sudo) |

Örnekler:

```sh
tamga convert app.rpm --to deb    # Debian, Ubuntu, Linux Mint için bir .rpm
tamga convert app.deb --to rpm --install    # dönüştürür, sonra kurar
tamga convert a.deb b.deb c.deb --to arch --out packages/    # birden çok paket bir arada
tamga convert app.deb --to appimage    # her yerde çalışan tek bir dosya
tamga convert app.deb --to snap    # bir Snap (classic)
tamga convert app.deb --to snap --snap-strict    # tüm dağıtımlarda aynı, kapalı bir Snap
tamga convert app.rpm --to flatpak    # bir Flatpak (flatpak programı gerekir)
tamga convert script-tools.rpm --to deb --arch aarch64    # 64 bit kipte bir Raspberry Pi için (derlenmiş kod içermeyen programlar)
tamga convert my-folder/ --to deb    # bir yapım klasörü yeniden dönüştürülür
```

<a id="analyze-tr"></a>
#### `tamga analyze`

Bir paketin içeriğini gösterir: ad, sürüm, mimari, dosyalar, programlar, kullanılan kütüphaneler, en düşük glibc, belirtilen bağımlılıklar.

```
tamga analyze <paket> [--json]
```

Örnekler:

```sh
tamga analyze app.AppImage    # AppImage'lar için de, onları çalıştırmadan çalışır
```

<a id="deps-tr"></a>
#### `tamga deps`

Dönüştürülen paketin ihtiyaç duyacağı bağımlılıkları ve hangilerinin kurulu, bulunabilir ya da eksik olduğunu listeler.

```
tamga deps <paket> --to <biçim> [--distro …] [--online] [--json]
```

| Seçenekler | |
|---|---|
| `--to <biçim>` | oluşturulacak biçim: deb, rpm, arch, sh, appimage, snap, flatpak, slack, tar, slp |
| `--distro <auto\|debian\|fedora\|suse\|arch\|any>` | bağımlılık adları için hedef dağıtım (auto: bu bilgisayar) |
| `--online` | bağımlılıkları çevrim içi arar ve hedefte olmayan kütüphaneleri pakete ekler |

Örnekler:

```sh
tamga deps app.rpm --to deb --online
```

<a id="install-tr"></a>
#### `tamga install`

Birden çok paketi tek seferde, paket yöneticisinin (apt, dnf, zypper, pacman) tek bir komutuyla kurar; sıralarını ve aralarındaki bağımlılıkları o halleder. Bir klasör (alt klasörler dahil), dosyalar ya da doğrudan paket içeren bir .tar.gz / .zip arşivi verin. Sistemin biçiminde olmayan paketler önce dönüştürülür.

```
tamga install <paketler|klasör|arşiv>… [--yes]
```

| Seçenekler | |
|---|---|
| `--yes, -y` | kurmadan önce sormaz |

Örnekler:

```sh
tamga install LibreOffice_25.8_Linux_x86-64_deb/DEBS/    # bir klasördeki tüm .deb'ler
tamga install LibreOffice_25.8_Linux_x86-64_deb.tar.gz    # doğrudan indirilen arşivden
tamga install *.rpm    # Linux Mint'te: .deb'e dönüştürülür, sonra birlikte kurulur
```

<a id="installed-tr"></a>
#### `tamga installed`

Bu bilgisayarda kurulu yazılımları listeler: paket yöneticisinden (dpkg, rpm, pacman) ve TAMGA .sh yükleyicilerinden gelenler (★: uygulama menüsünde). Windows'ta: her programın klasörüyle « Uygulamalar » listesi.

```
tamga installed [metin] [--json]
```

Örnekler:

```sh
tamga installed office    # yalnızca adı ya da özeti « office » içerenler
```

<a id="repack-tr"></a>
#### `tamga repack`

Kurulu bir yazılımın kurulum dosyasını diskteki dosyalarından (değiştirilmiş ayarlar dahil), bilgilerinden ve betiklerinden yeniden oluşturur. Varsayılan olarak kendi biçiminde (Debian, Ubuntu, Linux Mint'te .deb; Fedora, openSUSE'de .rpm…) ya da --to ile başka bir biçimde. Bilgisayarda hiçbir şey değiştirilmez. `make install` ya da başka bir betikle kurulan programları sistem bilmez: `tamga capture` kullanın.

```
tamga repack <yazılım> [--to <biçim>] [--out …] [convert seçenekleri]
```

| Seçenekler | |
|---|---|
| `--to <biçim>` | oluşturulacak biçim: deb, rpm, arch, sh, appimage, snap, flatpak, slack, tar, slp |
| `--out <klasör\|dosya>` | nereye kaydedileceği (birden çok paket: her zaman bir klasör) |
| `--arch <mimari>` | oluşturulan paketin mimarisi: x86_64, aarch64 (64 bit Raspberry Pi), armv7 (32 bit), i686, riscv64, ppc64le, s390x, noarch |

Örnekler:

```sh
tamga repack gimp    # İndirilenler klasöründe gimp_….deb
tamga repack gimp --to appimage    # aynı program AppImage olarak
tamga repack tamga:monappli --to deb    # bir TAMGA .sh'i ile kurulmuş bir program
```

<a id="folder-tr"></a>
#### `tamga folder`

Tamamı tek bir klasörde duran bir programdan (açılmış bir oyun ya da yazılım) paket yapar. Kurulunca, zaten /opt ya da /usr/local içindeyse aynı yere döner, yoksa /opt/<ad>'a (ya da --dest'in gösterdiği yere) gider; /usr/bin'de bir komut ve simgesiyle menü girişi eklenir.

```
tamga folder <program klasörü> [--to <biçim>] [--name N] [--version V] [--exe program] [--title T] [--dest /yol] [--out …]
```

| Seçenekler | |
|---|---|
| `--to <biçim>` | oluşturulacak biçim: deb, rpm, arch, sh, appimage, snap, flatpak, slack, tar, slp |
| `--out <klasör\|dosya>` | nereye kaydedileceği (birden çok paket: her zaman bir klasör) |
| `--exe <program>` | başlatılacak program (klasöre göre) |
| `--title T` | menüde görünen ad |
| `--dest <klasör>` | kurulduktan sonra programın gideceği yer (varsayılan: aynı yer ya da /opt/<ad>) |

Örnekler:

```sh
tamga folder ~/Jeux/SuperJeu-2.1    # superjeu_2.1-1_amd64.deb (sürüm klasör adından okunur)
```

<a id="capture-tr"></a>
#### `tamga capture`

checkinstall gibi kaydedilmiş kurulum. Hazırlık komutu (--build, örn. `./configure --prefix=/usr && make`) sizin adınıza çalışır. Kurulum komutu (--run, örn. `make install` ya da `sh ./install.sh`) sistemin kenara ayrılmış bir kopyasında (overlayfs) yönetici olarak çalışır: gerçekte hiçbir şey kurulmaz. TAMGA koyacağı YENİ dosyaları alır ve temizce kurulup kaldırılabilen gerçek bir paket yapar. Sistemde zaten bulunan dosyalar (örn. /etc/hosts) asla alınmaz. TAMGA komutları, adı ve sürümü bulmak için projenin kendi dosyalarını okur: autotools (configure, configure.ac, autogen.sh), CMake, Meson, Makefile, Python (pyproject.toml, setup.py, requirements.txt), npm (« bin » içeren package.json), Electron (electron-builder), Cargo (Rust), Go, qmake (Qt), SCons, install.sh; Gradle ve Maven bir .jar üretir, TAMGA onu her Java programı gibi paketler. Diğer projelerde INSTALL, README ya da BUILDING içinde yazan komutları alır (aralarındaki « cd »leri izleyerek). Hangi derleme araçlarının eksik olduğunu ve belgelerin hangi sistem paketlerini istediğini söyler.

```
tamga capture <kaynak kod klasörü|betik.sh|bağlantı> [--install] [--build "komut"] [--run "komut"] [--to <biçim>] [--name N] [--version V] [--out …]
```

| Seçenekler | |
|---|---|
| `--to <biçim>` | oluşturulacak biçim: deb, rpm, arch, sh, appimage, snap, flatpak, slack, tar, slp |
| `--out <klasör\|dosya>` | nereye kaydedileceği (birden çok paket: her zaman bir klasör) |
| `--build "…"` | hazırlık komutu (sizin adınıza) |
| `--run "…"` | kurulum komutu (kaydedilir) |
| `--install` | hemen kur, tek seferde ve tek parolayla: eksik araçlar, derleme, bu bilgisayar için paket (İndirilenler'de saklanır), kurulum |
| `--json` | yalnızca TAMGA'nın projeden anladıklarını göster (komutlar, ad, sürüm, eksik araçlar, belgeler), hiçbir şey çalıştırmadan |

Örnekler:

```sh
tamga capture ~/src/hello-2.12.1    # configure, make, sonra kaydedilen make install → hello_2.12.1-1_amd64.deb
tamga capture monappli-1.4-installer.sh --to rpm    # « ev yapımı » bir kurulum betiği
tamga capture https://github.com/junegunn/fzf --install    # bir bağlantı: TAMGA yayımlanan son sürümü indirir, Go'yu kurar, fzf'yi derler, paketi yapar ve kurar (tek parola)
tamga capture ~/src/hexyl    # bir Rust programı (Cargo.toml): cargo build, sonra programları /usr/bin içine kurulur
```

<a id="port-tr"></a>
#### `tamga port`

Yalnızca Windows. TamgaPort: bir Windows programını USB bellekte taşınabilir yapar. « start » Windows'un durumunu not eder; sonra programı her zamanki gibi kurun; « finish » nelerin değiştiğini (klasörünü, ana programını, ayarlarını, kayıt defteri anahtarlarını) bulur ve --out ile TamgaPort.exe menüsüyle birlikte belleğe koyar. Herhangi bir bilgisayarda menü (ya da TamgaPort.exe « <program> ») programı başlatır: ayarları bellekten gelir ve program kapanınca oraya döner, bilgisayar da önceki hâlini geri alır. Sürücü, Windows hizmeti ya da bilgisayara bağlı etkinleştirme gerektiren programlar taşınabilir olamaz.

```
tamga port start | finish [--out E:\] [--name N] [--exe X.exe] | list E:\
```

| Seçenekler | |
|---|---|
| `--out E:\` | USB bellek (ya da bir klasör): TamgaPort\<program> ve TamgaPort.exe oraya yazılır |
| `--name N` | taşınabilir programın adı (varsayılan: Windows'un gösterdiği) |
| `--exe X.exe` | başlatılacak program, kısayolundaki değilse |

Örnekler:

```sh
tamga port start    # sonra programı her zamanki gibi kurun
tamga port finish --out E:\    # → E:\TamgaPort\Notepad++\ ve E:\TamgaPort.exe
```

<a id="repair-tr"></a>
#### `tamga repair`

Bazı bağımlılıklarını unutmuş bir paketi onarır (« reparer » da çalışır): programı, paketin istemediği bir kütüphaneyi kullanır ve başlamaz (örneğin libasound2'ye ihtiyaç duyup bunu belirtmeyen bir .deb). TAMGA programların gerçekten kullandığı kütüphaneleri okur, paketin kendi bağımlılıklarını korur ve yalnızca eksik olanları ekler; Debian, Ubuntu ya da Kali'de bildirilen bağımlılıkların zaten neler getirdiğini apt'ye sorar. Paket biçimini, dosyalarını ve betiklerini korur; zaten kurulu olan bozuk paketin yerini alması için revizyonu bir artar. Yalnızca .deb, .rpm ve Arch paketleri bağımlılık bildirir.

```
tamga repair <paket.deb|.rpm|.pkg.tar.zst> … [--distro D] [--out klasör] [--online] [--install]
```

| Seçenekler | |
|---|---|
| `--out <klasör\|dosya>` | nereye kaydedileceği (birden çok paket: her zaman bir klasör) |
| `--distro <auto\|debian\|fedora\|suse\|arch\|any>` | bağımlılık adları için hedef dağıtım (auto: bu bilgisayar) |
| `--online` | bağımlılıkları çevrim içi arar ve hedefte olmayan kütüphaneleri pakete ekler |
| `--install` | oluşturulan paketi hemen kurar (sudo) |

Örnekler:

```sh
tamga repair Freebuff-0_0_211-linux-amd64.deb    # libasound2t64, libgbm1… ekler → freebuff_0.0.211-1_amd64.deb
tamga repair monappli.rpm --install    # onar, sonra dnf ya da zypper ile kur
```

<a id="appimages-tr"></a>
#### `tamga appimages`

AppImage'larınızı günceller (Fransızca sözcükler de çalışır: « liste », « verifier », « maj »…). TAMGA AppImageLauncher'ın klasörüne (ve izlediği klasörlere, ~/.config/appimagelauncher.cfg dosyasından okunur), ~/Applications, ~/AppImages, İndirilenler, Masaüstü, ~/.local/bin, ~/bin, /opt ve eklediğiniz klasörlere bakar. Birçok AppImage yeni sürümlerinin nerede çıktığını söyler (zsync ya da GitHub sürümleri); diğerleri için « source » ile GitHub projesini verin. TAMGA dosyanın özetini son sürümünkiyle karşılaştırır, yenisini indirir, doğrular ve eskisinin yerine koyar — aynı klasör, aynı ad: menü kısayolları çalışmaya devam eder. Eski sürüm bir kenarda saklanır: « restore » onu geri getirir, « remove-old » Çöp'e taşır.

```
tamga appimages [list | check | update [DOSYA…] | restore DOSYA | remove-old DOSYA | source DOSYA https://github.com/… | folder YOL] [--json]
```

| Seçenekler | |
|---|---|
| `--json` | list ve check ile: programların okuyabileceği sonuç |

Örnekler:

```sh
tamga appimages check    # hangi AppImage'ların yeni sürümü var
tamga appimages update    # hepsini güncelle (eski sürümler bir kenarda saklanır)
tamga appimages source Obsidian-1.7.7.AppImage https://github.com/obsidianmd/obsidian-releases    # TAMGA'ya bir AppImage'ın güncellemelerinin nerede çıktığını söyle
```

<a id="disque-tr"></a>
#### `tamga disc`

Yazma ve kopyalama (Fransızca sözcükler de çalışır: « tamga disque », « --nom »…). « iso » bir klasörün ISO kalıbını oluşturur: klasörün tamamını tutan tek bir .iso dosyası; daha sonra yazdırmak, USB belleğe koymak ya da sanal makinede açmak için. Klasör değiştirilmez. Linux: ISO 9660 düzey 3 (4 GB'tan büyük dosyalar), Rock Ridge ve Joliet; xorriso ile yapılır (yoksa --yes ile kurulur). Windows: ISO 9660 ve UDF; Windows ile gelen IMAPI2 ile yapılır. TAMGA kalıbın hangi diske sığdığını söyler (CD, DVD, Blu-ray…). « drives » CD, DVD ve Blu-ray yazıcılarını ve her birindeki diski listeler. « burn » dosya ve klasörleri her bilgisayarın okuyabileceği bir veri diskine (CD, DVD, Blu-ray) yazar, sonra diski çıkarır; --drive verilmezse TAMGA boş disk olan yazıcıyı seçer. Zaten dosya içeren yeniden yazılabilir bir disk yalnızca --erase ile silinir. Disk sonunda kapatılır (artık bir şey eklenemez, her yerde okunur); --no-close verilirse açık kalır ve daha sonra --add ile dosya eklenir (zaten yazılmış olanlar kalır). « burn-image » (ya da « burn-iso ») bir disk kalıbını olduğu gibi yazar: .iso (bir Linux dağıtımı, bir yedek…) ve diğer programların kalıpları: .cue/.bin (CDRWIN, ImgBurn), .nrg (Nero), .ccd/.img (CloneCD), .toc (cdrdao), .mds/.mdf (Alcohol 120%), .cdi (DiscJuggler), .isz (UltraISO), .daa (PowerISO), .gbi (gBurner), .uif (MagicISO), .mdx (DAEMON Tools, Alcohol 2.0) — korumalı olan için --password —, .ecm, .chd (MAME), .c2d (Roxio), .cif (Easy CD Creator), .b5t/.b6t (BlindWrite), .cso (PSP) ve .gz ya da .xz ile sıkıştırılmış aynı kalıplar (.iso.gz, .bin.xz…). Dosya diski bir ISO kalıbı gibi yazılır; ses CD'si, karışık CD, Video CD ya da oyun diski bir CD'ye tek seferde, sektör sektör yazılır (Linux: cdrdao, yoksa --yes ile kurulur; Windows: yalnızca ses CD'leri, IMAPI2 ile). Nero'daki gibi yazma seçenekleri: --speed (« speeds » yazıcının takılı diskle kabul ettiği hızları listeler), --test (önce lazer kapalı bir deneme, hiçbir şey yazılmaz; Linux, CD-R/RW ve DVD-R/RW), --verify (yazdıktan sonra disk yeniden okunup karşılaştırılır), --copies N (TAMGA her boş diski kendiliğinden bekler); yazma kesintilerine karşı koruma (Burn-Proof ve benzerleri) yazıcıda varsa her zaman açıktır. « audio-cd » (ya da « music ») her yerde çalan bir ses CD'si yapar (müzik seti, araba): her türden parça (MP3, FLAC, WAV, OGG, Opus, AAC/M4A, ALAC, WMA, AIFF, APE…) ya da videoların sesi, ffmpeg ile CD müziğine dönüştürülür (eksikse --yes ile kurulur; Windows: winget ile), verilen sırayla (bir klasör parçalarını ad sırasıyla verir); --pause N parçalar arasına N saniye sessizlik koyar (0 ile 10 arası, varsayılan 2); adlar dosyaların etiketlerinden CD'ye yazılır (CD-TEXT, Linux), --title ve --artist CD'yi adlandırır; --list yalnızca parçaları ve toplam süreyi gösterir. Kopyalamaya karşı korumalı (DRM) parçalar açıkça reddedilir. « dvd-video » (Linux) her türden videoyu ev oynatıcısı için bir DVD'ye dönüştürür: varsayılan PAL (Kuzey Amerika ve Japonya için --ntsc), tüm videoları sırayla oynatan tek bir başlık, her videonun başında ve her 5 dakikada bir bölüm (--chapters N; 0: yalnızca video başına bir); TAMGA görüntü boyutunu ve kaliteyi kendisi seçer ve tüm diski doldurur (DeVeDe gibi), bir DVD'nin en yüksek kalitesine kadar; --normal-quality normal kaliteyi korur; gerekirse siyah bantlar, görüntü asla kesilmez ya da bozulmaz; sessiz bir videoya sessizlik eklenir. Videoların tüm ses parçaları korunur (en çok 8: Fransızca, İngilizce…) ve metin altyazıları (videonun içinde ya da yanında aynı adla duran .srt, .ass, .ssa, .vtt dosyaları, örneğin film.fr.srt) dile göre DVD'nin parçalarına yerleştirilir; --subtitles-on ilk altyazıyı baştan gösterir. ffmpeg, dvdauthor ve genisoimage eksikse --yes ile kurulur. --iso DOSYA.iso yalnızca disk kalıbını kaydeder; --list videoları ve TAMGA'nın seçeceklerini gösterir. « vcd », « svcd » ve « cvd » (Linux) videoları ev oynatıcısı için bir CD'ye koyar (DVD oynatıcıları da okur): VCD (352×288, yaklaşık 80 dakika, standardının koyduğu sabit bir kalite), SVCD (480×576, daha güzel, 35-60 dakika) ya da CVD (352×576, ikisinin arası); SVCD ve CVD de tüm CD'yi doldurur, --normal-quality normal kaliteyi korur. ffmpeg, vcdimager ve cdrdao eksikse --yes ile kurulur. --image DOSYA.cue yalnızca disk kalıbını kaydeder (.cue + .bin). « divx », « mkv », « hevc » ve « mp4 » (Linux ve Windows) videoları DivX DVD oynatıcılarının, televizyonların, konsolların ve bilgisayarların okuduğu dosyalara dönüştürür ve bir veri diskine (CD, DVD, Blu-ray) yazar: AVI içinde DivX (DX50 işaretli Xvid, MP3 ses, 720×576'ya kadar, saniyede en çok 30 kare), MKV H.264, MKV HEVC (H.265) ya da MP4 H.264 (AAC ses, 1920×1080'e kadar, asla büyütülmez); TAMGA her videonun görüntü boyutunu ve kalitesini kendisi seçer ve tüm diski doldurur (takılı disk ya da 4,7 GB'lık bir DVD), biçimin en yüksek kalitesine kadar; --normal-quality normal kaliteyi korur. --folder KLASÖR yalnızca dönüştürülen videoları kaydeder (USB bellek için). ffmpeg eksikse --yes ile kurulur; ffmpeg'inde H.264 ve HEVC olmayan Fedora ve openSUSE'de --yes, RPM Fusion ya da Packman'ı ekler ve tam ffmpeg'i kurar. « image » bir kalıbın neler içerdiğini söyler. « convert » bir kalıbı .iso'ya (dosya diski) ya da müzik varsa .bin + .cue'ya (her parça için bir .bin) dönüştürür; asıl kalıp değişmez, sonuç yanına kaydedilir. « erase » yeniden yazılabilir bir diski (CD-RW, DVD±RW, BD-RE) yeniden kullanmak için boşaltır; --full her sektörü yeniden yazar (daha uzun, sorun çıkaran bir disk için). « copy » bir veri CD'si, DVD'si ya da Blu-ray'ini bir ISO kalıbına kopyalar (İndirilenler'e, diskin adıyla); tek seferde yazılmış bir disk sektör sektör kopyalanır (açılış diski açılış diski olarak kalır). Kopyalamaya karşı korunan satın alınmış diskler ve ses CD'leri kopyalanmaz.

```
tamga disc drives | speeds [--drive KİMLİK] | burn <dosyalar ya da klasörler…> [--drive KİMLİK] [--name AD] [--add | --erase] [--no-close] [--speed 16x] [--test | --test-only] [--verify] [--copies N] [--yes] | burn-image <kalıp> [--drive KİMLİK] [--erase] [--no-close] [--speed 16x] [--test | --test-only] [--verify] [--copies N] [--yes] | audio-cd <parçalar ya da klasörler…> [--pause N] [--title T] [--artist A] [--no-cd-text] [--list] [--drive KİMLİK] [--erase] [--speed 16x] [--test] [--copies N] [--yes] | dvd-video <videolar ya da klasörler…> [--ntsc] [--normal-quality] [--chapters N] [--title T] [--subtitles-on] [--iso DOSYA.iso] [--list] [--drive KİMLİK] [--erase] [--speed 8x] [--test] [--verify] [--copies N] [--yes] | vcd | svcd | cvd <videolar ya da klasörler…> [--ntsc] [--normal-quality] [--title T] [--image DOSYA.cue] [--list] [--drive KİMLİK] [--erase] [--speed 16x] [--test] [--copies N] [--yes] | divx | mkv | hevc | mp4 <videolar ya da klasörler…> [--normal-quality] [--title T] [--folder KLASÖR] [--list] [--drive KİMLİK] [--erase] [--speed 16x] [--test] [--verify] [--copies N] [--yes] | erase [--drive KİMLİK] [--full] [--yes] | copy [--drive KİMLİK] [--out DOSYA.iso] | image <kalıp> | convert <kalıp> [--out DOSYA] | iso <klasör> [--name AD] [--out DOSYA.iso] [--yes]
```

| Seçenekler | |
|---|---|
| `--name AD` | diskin adı (büyük harfler, rakamlar ve _, en çok 32); verilmezse klasörün adından |
| `--out DOSYA.iso` | kalıbın kaydedileceği yer; verilmezse klasörün yanına |
| `--drive KİMLİK` | yazıcı ya da okuyucu (« drives » çıktısındaki gibi: Linux'ta /dev/sr0) |
| `--add` | burn ile: dosyaları açık bırakılmış bir diske ekle (zaten yazılmış olanlar kalır) |
| `--password PAROLA` | korumalı bir kalıbın (.isz, .daa, .gbi, .uif, .mdx) oluşturulurken seçilen parolası |
| `--no-close` | diski açık bırak, daha sonra dosya eklemek için (verilmezse: kapatılır, her yerde okunur) |
| `--erase` | burn ile: zaten dosya içeren yeniden yazılabilir bir diski sil |
| `--speed 16x` | yazma hızı: 16 ya da 16x (kat), 4234k (kB/sn), max (en hızlı, verilmezse); « speeds » yazıcının takılı diskle kabul ettiği hızları listeler |
| `--test` | önce lazer kapalı bir deneme (hiçbir şey yazılmaz), sonra gerçek yazma (Linux; yalnızca CD-R/RW ve DVD-R/RW); --test-only: yalnızca deneme |
| `--verify` | yazdıktan sonra diski yeniden oku ve karşılaştır (bozuk disk bulunur) |
| `--copies N` | N diski art arda yaz: TAMGA bir sonraki boş diski kendiliğinden bekler |
| `--pause N` | audio-cd ile: parçalar arası sessizlik saniyesi (0 ile 10 arası; verilmezse 2) |
| `--title T / --artist A` | audio-cd ile: CD'nin adı ve sanatçısı (CD-TEXT); --no-cd-text: CD'ye ad yazılmaz |
| `--list` | audio-cd ile: yalnızca parçaları ve toplam süreyi göster |
| `--ntsc` | dvd-video, vcd, svcd, cvd ile: NTSC (Kuzey Amerika, Japonya); verilmezse: PAL |
| `--normal-quality` | dvd-video, svcd, cvd, divx, mkv, hevc, mp4 ile: tüm diski doldurmak yerine normal kalite |
| `--chapters N` | dvd-video ile: her N dakikada bir bölüm (0: yalnızca video başına bir; verilmezse 5) |
| `--subtitles-on` | dvd-video ile: ilk altyazı baştan gösterilir |
| `--iso DOSYA.iso` | dvd-video ile: yalnızca DVD kalıbını kaydet |
| `--folder KLASÖR` | divx, mkv, hevc, mp4 ile: yalnızca dönüştürülen videoları bu klasöre kaydet |
| `--image DOSYA.cue` | vcd, svcd, cvd ile: yalnızca CD kalıbını kaydet (.cue + .bin) |
| `--full` | erase ile: tam silme (her sektör) |
| `--yes` | sormadan yap (sormadan sil; Linux'ta eksikse xorriso'yu kur) |

Örnekler:

```sh
tamga disc burn ~/Pictures/Holidays ~/Documents/letter.pdf    # bir klasör ve bir dosya boş diske yazılır
tamga disc burn ~/Documents --no-close    # disk açık bırakılır…
tamga disc burn ~/Pictures/New --add    # …ve daha sonra dosya eklenir
tamga disc burn-iso debian-13.2.0-amd64-netinst.iso    # bir Linux kurulum diski
tamga disc burn ~/Music --speed 8x --test --verify    # 8x hızda, önce deneme, sonra denetim
tamga disc burn-image party.iso --copies 5    # aynı kalıptan beş disk
tamga disc audio-cd ~/Music/Album    # bir albüm ses CD'sine, adlarıyla birlikte
tamga disc audio-cd *.mp3 --pause 0 --title "Party" --list    # parçalar art arda; yazmadan önce toplam süre gösterilir
tamga disc dvd-video ~/Videos/Holidays    # tatil videoları televizyon için bir DVD'ye (PAL, tüm disk dolu)
tamga disc dvd-video film.mkv --ntsc --iso film.iso    # yalnızca NTSC DVD kalıbı, sonra yazmak için
tamga disc speeds    # takılı diskle yazıcının hızları
tamga disc erase    # yazıcıdaki yeniden yazılabilir diski boşalt
tamga disc copy    # okuyucudaki disk bir ISO kalıbına kopyalanır
tamga disc drives    # yazıcılar ve diskleri
tamga disc iso ~/Pictures/Holidays    # klasörün yanında Holidays.iso
tamga disc iso ./site --name MY_SITE --out /tmp/site.iso    # seçilen ad ve yer
```

<a id="cle-tr"></a>
#### `tamga usb`

Bir bilgisayarı başlatmak için bir kalıbı USB belleğe koyar (Fransızca sözcükler de çalışır: « tamga cle ecrire », « --effacer »…). Bir Linux .iso'su (Ubuntu, Fedora, Mint, Debian…) ya da bir disk kalıbı .img (Raspberry Pi…) olduğu gibi belleğe kopyalanır, sonra yeniden okunup kalıpla karşılaştırılır. Bellekteki her şey silinir: --erase gerekir. Yalnızca USB bellekler ve diskler önerilir, sistem diski asla; birden çok bellek varsa --stick birini seçer. Yazmadan hemen önce TAMGA bunun aynı bellek olduğunu yeniden denetler (boyut, seri numarası). Yönetici parolası sorulur (Linux: sudo; Windows: « İzin vermek istiyor musunuz… » penceresi). Bir Windows kurulum .iso'su (10, 11) ya da bir diskin kopyası olmadan UEFI bilgisayarları başlatan başka bir .iso farklı hazırlanır: bellek FAT32 ile biçimlendirilir ve dosyalar kopyalanır; FAT32 için fazla büyük olan install.wim, install.swm, install2.swm… olarak bölünür (Windows kurulumu bunları okur). Bu bellek UEFI bilgisayarları başlatır (2012'den beri neredeyse hepsi). Linux bunun için dosfstools ve wimlib ister: --yes bunları kurar.

```
tamga usb list | image <kalıp> | write <kalıp> [--stick KİMLİK] --erase [--yes]
```

| Seçenekler | |
|---|---|
| `--stick KİMLİK` | bellek (« list » komutunun gösterdiği gibi: Linux'ta /dev/sdb, Windows'ta disk:2) |
| `--yes` | Linux: eksik olanı sormadan kur (bir Windows kurulum belleği için dosfstools, wimlib) |
| `--erase` | write ile: bellekteki her şeyin silinmesini kabul edersiniz (verilmezse hiçbir şey yazılmaz) |

Örnekler:

```sh
tamga usb list    # takılı USB bellekler
tamga usb image ubuntu-24.04.3-desktop-amd64.iso    # bu kalıp bellekten başlar mı?
tamga usb write ubuntu-24.04.3-desktop-amd64.iso --erase    # Ubuntu'yu başlatan bir bellek
tamga usb write Fedora-Workstation-Live-43.iso --stick /dev/sdc --erase    # seçilen belleğe
tamga usb write Win11_25H2_French_x64.iso --erase --yes    # bir Windows 11 kurulum belleği
```

<a id="suivre-tr"></a>
#### `tamga follow`

Yayıncısının yalnızca bazı dağıtımlar için yayımladığı bir yazılımı izler (Fransızca sözcükler de çalışır: « tamga suivre ajouter », « --paquet »…). Kaynak bir APT satırı (« deb [signed-by=…] https://… stable main »), bir .repo dosyası (içeriği ya da adresi; « gpgkey= » anahtarı içe aktarılır), bir GitHub projesi, bir Electron programının güncelleme dosyası (latest-linux.yml) ya da basit bir bağlantı olabilir. TAMGA yayıncının anahtarını içe aktarır, deponun imzasını (InRelease, repomd.xml.asc), sonra her paketin özetini doğrular; anahtar yoksa yayımlanan özeti doğrular, o da yoksa indirmeyi yalnızca HTTPS korur ve TAMGA bunu söyler. Deponun kendisi imzalı değilse, yayıncının imzaladığı bir .rpm paketi anahtarla doğrulanır. Paket gerekirse bu bilgisayar için dönüştürülür, sonra kurulur. Arka planda bir denetim (kullanıcının systemd zamanlayıcısı: açılıştan 10 dakika sonra, sonra her 12 saatte bir) yeni bir sürüm çıkınca bildirim gönderir; « Otomatik kur » ayarıyla kurulumu da başlatır (yönetici parolası sorulur). Yazılım sistemin normal bir paketi olarak kalır. « system <ad> » onu sistemin güncelleme yöneticisine devreder (Yazılım, Discover, Mint'in Güncelleme Yöneticisi, apt, dnf, zypper, pacman): yayıncının deposu bu sisteme uygunsa ve anahtarı içe aktarıldıysa TAMGA bu depoyu anahtarıyla sisteme ekler; değilse yeni sürümleri doğrulanıp dönüştürülerek yetkisiz bir sistem hizmetinin (tamga-depot) doldurduğu yerel bir depo (/var/lib/tamga/depot) tutar. « take-back <ad> » TAMGA'nın eklediklerini kaldırır; yazılım kurulu kalır. GitHub'da TAMGA, dosyanın yanında yayımlanan imzayı ve özet listelerini de doğrular (.asc, .sig, SHA256SUMS, .DIGEST…). GITHUB_TOKEN (ya da GH_TOKEN) içinde bir GitHub belirteci varsa kullanılır: saatte 60'tan fazla denetim.

```
tamga follow add <kaynak> [--package AD] [--key DOSYA|ADRES] [--name AD] [--code] [--yes] | list [--json] | check [--install] [--notify] | install <ad> | system [<ad>] | take-back <ad> | remove <ad>
```

| Seçenekler | |
|---|---|
| `--package AD` | bir APT ya da RPM deposunda izlenecek paket (verilmezse: kaynakta adı geçen ya da tek olan) |
| `--key DOSYA\|ADRES` | yayıncı anahtarı (.asc, .gpg), dosya ya da https:// adresi (verilmezse: TAMGA depoyu imzalayan anahtarı arar — anahtar sunucusu, deponun sitesi — ve yalnızca imza doğrulanırsa saklar) |
| `--name AD` | izlenen yazılımın kısa adı |
| `--code` | projenin kaynak kodunu izle (GitHub, GitLab, Codeberg): TAMGA onu yayımlanan her yeni sürümde derler ve kurar (tek parola) |
| `--yes` | sormadan hemen kur |
| `--install` | check ile: yeni sürümleri de kur |
| `--notify` | check ile: masaüstü bildirimi (arka plan denetiminin kullandığı) |

Örnekler:

```sh
tamga follow add "deb [arch=amd64] https://packages.microsoft.com/repos/code stable main"    # VS Code: TAMGA code paketini seçer ve Microsoft'un anahtarını kendisi bulur
tamga follow add "deb [arch=amd64] https://packages.microsoft.com/repos/code stable main" --package code --key https://packages.microsoft.com/keys/microsoft.asc    # Microsoft'un imzalı APT deposundan VS Code, Fedora'da .rpm'e dönüştürülür
tamga follow add https://github.com/sharkdp/bat    # bir GitHub projesinin son sürümü
tamga follow add https://codeberg.org/nsxiv/nsxiv --code    # yalnızca kaynak kod olarak yayımlanan bir proje: her yeni sürümde yeniden yapılır
tamga follow check    # yeni sürümleri şimdi ara
tamga follow system bat    # güncellemeleri artık sisteminkilerle gelir (dnf upgrade, Yazılım…)
tamga follow take-back bat    # TAMGA onu geri alır ve sisteme eklediklerini kaldırır
```

<a id="installer-tr"></a>
#### `tamga installer`

Bir Java programının tüm yükleyicilerini tek seferde yapar: Linux paketleri, Windows setup.exe'si ve taşınabilir sürüm. --with-java ile Java eklenir; --arch Linux için makineyi seçer (aarch64: ARM Java'sıyla 64 bit Raspberry Pi).

```
tamga installer <program.jar> [--for deb,rpm,rpm-suse,arch,sh,tar,win-setup,win-portable] [--with-java] [--arch A] [--out klasör] [--title T] [--name N] [--version V] [--icon resim.png] [--category C] [--license dosya] [--languages fr,en,tr] [--publisher P] [--summary S] [--url U]
```

Örnekler:

```sh
tamga installer Jeu.jar --for deb,rpm,win-setup --with-java
tamga installer Jeu.jar --for deb --with-java --arch aarch64    # 64 bit kipte bir Raspberry Pi 4 ya da 5 için
```

<a id="windows-tr"></a>
#### `tamga windows`

Bir Windows programından (.exe ya da klasörü) bir Windows yükleyicisi (setup.exe: 7 dil, lisans, kısayollar, « Uygulamalar »da kaldırıcı) ve taşınabilir bir sürüm yapar. Linux'tan da Windows'tan da çalışır. 64 bit Windows 10 ve 11 için.

```
tamga windows <program.exe|klasör> [--exe ana.exe] [--for win-setup,win-portable] [--out klasör] [--title T] [--version V] [--publisher P] [--icon resim.png] [--license dosya] [--languages fr,en]
```

Örnekler:

```sh
tamga windows "C:\Program Files\7-Zip" --for win-portable    # kurulu bir programın klasöründen (Windows'ta `tamga installed`'a bakın)
```

<a id="jar-tr"></a>
#### `tamga jar`

Bir paketin ya da yükleyicinin Java programını çalıştırılabilir tek bir .jar olarak çıkarır (java -jar).

```
tamga jar <paket|yükleyici> [--out klasör|dosya.jar] [--allow-installer]
```

<a id="system-tr"></a>
#### `tamga system`

TAMGA'nın bu bilgisayar hakkında bildikleri (dağıtım, aile, işlemci, glibc, araçlar), JSON olarak.

```
tamga system
```

<a id="update-tr"></a>
#### `tamga update`

GitHub'da TAMGA'nın yeni bir sürümünü arar (dosya SHA-256 ile doğrulanır) ve TAMGA nasıl kurulduysa öyle kurar.

```
tamga update [--check] [--yes] [--json]
```

| Seçenekler | |
|---|---|
| `--check` | yalnızca bak |
| `--yes, -y` | sormadan kur |

### Tüm komutlar için seçenekler

| | |
|---|---|
| `--verbose, -v` | TAMGA'nın yaptığı her şeyi gösterir (~/.cache/tamga/journal.log'a da yazılır) |
| `--json` | programların okuyabileceği çıktı (analyze, deps, installed, system, update) |
| `--version` | TAMGA'nın sürümü |
| `help [komut]` | genel yardım ya da bir komutun yardımı |

### Biçimler

Okunanlar: .deb, .rpm, Arch (.pkg.tar.zst…), TAMGA .sh, AppImage, Snap, Flatpak (flatpak programıyla), Slackware (.txz .tgz…), tar arşivleri, Stampede .slp, Solaris .pkg, Java programları (.jar), install4j ve IzPack yükleyicileri (`--allow-installer` ile).

Yazılanlar (`--to`): `deb`, `rpm`, `arch`, `sh`, `appimage`, `snap`, `flatpak`, `slack`, `tar`, `slp`.

Snap: varsayılan olarak « classic » (`sudo snap install --dangerous --classic` ile kurulur) ya da `--snap-strict` ile « kapalı » (`sudo snap install --dangerous` ile kurulur). Flatpak: flatpak programı gerekir; tabanı (Freedesktop 25.08, GTK programları için GNOME 50, Qt programları için KDE) kurulurken Flathub'dan gelir (`flatpak install --user`).

### Dosyalar

`~/.config/tamga/settings.json`: pencereyle ortak ayarlar. `~/.cache/tamga/journal.log`: ayrıntılı günlük (`--verbose`).
