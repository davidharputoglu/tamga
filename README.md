<p align="center"><img src="src/assets/logo.png" width="160" alt="TAMGA"></p>

<h1 align="center">TAMGA</h1>

<p align="center">
  <i>The seal that unites your Linux packages — and makes your Windows installers</i><br>
  <i>Le sceau qui unit vos paquets Linux — et fabrique vos installateurs Windows</i><br>
  <i>Linux paketlerinizi birleştiren mühür — Windows kurulum dosyalarınızı da üretir</i>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/License-MIT-turquoise" alt="MIT">
  <img src="https://img.shields.io/badge/Rust-orange" alt="Rust">
  <img src="https://img.shields.io/badge/Tauri-blue" alt="Tauri">
  <img src="https://img.shields.io/badge/Linux%20%C2%B7%20Windows-555" alt="Linux · Windows">
  <img src="https://img.shields.io/badge/UI-7%20languages-green" alt="7 languages">
</p>

<p align="center">
  <a href="#english">🇬🇧 English</a> ·
  <a href="#francais">🇫🇷 Français</a> ·
  <a href="#turkce">🇹🇷 Türkçe</a>
</p>

<p align="center">
  🇹🇷 Türkçe · 🇫🇷 Français · 🇬🇧 English · 🇸🇦 العربية · 🇮🇹 Italiano · 🇵🇹 Português · 🇪🇸 Español
</p>

<p align="center">
  <img src="docs/screenshots/home.jpg" width="49%" alt="TAMGA">
  <img src="docs/screenshots/rune-voyage-jump.jpg" width="49%" alt="TAMGA — rune journey">
</p>

**Linux** — one line in a terminal / une ligne dans un terminal / terminalde tek satır:

```bash
curl -fsSL https://raw.githubusercontent.com/davidharputoglu/tamga/main/install.sh | bash
```

**Windows 10 / 11** — [`tamga-0.1.49-windows-x64-setup.exe`](https://github.com/davidharputoglu/tamga/releases/latest)
(or the portable version / ou la version portable / ya da taşınabilir sürüm)

---

<a id="english"></a>

## 🇬🇧 English

Smart Linux package converter, like Alien but with a graphical interface: **.deb ↔ .rpm ↔ Arch ↔ .sh ↔ AppImage ↔ Snap ↔ Flatpak ↔ Slackware ↔ tar ↔ .slp**
(+ Solaris .pkg as input), with dependency translation for each distribution.

### What's new in 0.1.49

- **Languages and subtitles on the video DVD** (Linux): every sound track of the videos is kept and grouped by
  language (French, English…); subtitles inside the videos or in .srt, .ass, .ssa, .vtt files next to them are taken
  by themselves, and “+ Subtitles” adds others. Size and colour of the subtitles, shown from the start or not.
  The menu gets a **“Languages” page** (sound and subtitles) to choose with the remote.

### What's new in 0.1.48

- **Video files on a disc** (Linux and Windows): “Make a video disc” can also make **DivX (AVI)** for “DivX” DVD
  players, **MKV (H.264)**, **MKV (HEVC)** and **MP4 (H.264)** for TVs, consoles and computers, burned on a data disc
  (CD, DVD or Blu-ray). TAMGA picks the picture size and quality of each video by itself (never enlarged);
  **“Fill the whole disc”** takes all the room of the disc. “Save the videos to a folder…” is there for a USB stick.
- **Encoders installed by themselves**: on Fedora and openSUSE, whose ffmpeg has no H.264 nor HEVC, TAMGA asks
  **once** (an “Install” button) before adding RPM Fusion or Packman, then does it by itself.
  Command line: `tamga disc divx | mkv | hevc | mp4`.

### What's new in 0.1.47

- **VCD, SVCD and CVD** (Linux): the video DVD screen becomes “Make a video disc (DVD, VCD, SVCD, CVD)”, with a
  “Kind of disc” choice. Your videos go on a CD that living-room players read (DVD players too): **VCD** (about 80
  minutes, video-tape quality), **SVCD** (nicer picture, about 35 to 60 minutes) or **CVD** (in between). **“Fill
  the whole disc”** works for SVCD and CVD too; for VCD it is greyed out and the screen says why (its standard sets
  a fixed quality). Burn it in one go, or **save the CUE/BIN image**. ffmpeg, vcdimager and cdrdao are installed if
  missing. Command line: `tamga disc vcd | svcd | cvd`.

### What's new in 0.1.46

- **Video DVD menu** (Linux), like store-bought DVDs: the DVD opens on a home page with its title, “Play all”,
  “Videos” (a picture of each video) and “Chapters” (a picture of each chapter), several pages with “Previous”,
  “Next” and “Menu”; you choose with the arrows of the remote, the chosen button lights up. Ready-made colors, plain
  or gradient background or a picture of yours, fonts, text and button colors, **background music** looping, a
  preview of every page. At the end of the film, the DVD goes back to the menu.
- Windows: writing a USB stick now retries a refused write or read a few times (like Rufus).

### What's new in 0.1.45

- **Import a cover and remake it at the right size**: in “Make a cover”, “Import a cover…” reads a picture (JPG,
  PNG, WebP, BMP, GIF, TIFF, ICO) or the first page of a PDF (Linux). TAMGA recognizes what it is from its shape (CD
  front, round label, open booklet, CD back with spines, whole DVD or Blu-ray sleeve, DVD or Blu-ray front alone,
  or a plain picture; a “It is…” menu corrects it) and remakes every part **panel by panel**: a DVD sleeve becomes a
  Blu-ray sleeve (front on the front, spine on the spine, back on the back), a CD front, a disc label… Other ways to
  fit it: fill, show everything, stretch. TAMGA's texts can go on top (off by default).
- **“This part as a picture or PDF…”**: the part shown is saved as PNG, JPG, WebP, BMP, TIFF or real-size PDF
  (transparency kept in PNG, WebP and TIFF).

### What's new in 0.1.44

- **“Make a video DVD (living-room player)”** (Linux): videos of every kind (MP4, MKV, AVI, MOV, phone videos…)
  become a real DVD for the TV. PAL or NTSC, chapters (at the start of each video and every 5 minutes, or as you
  choose), black bars when needed (never a cut or stretched picture), silence added to a silent video. TAMGA picks
  the picture size and quality by itself; **“Fill the whole disc”** (ticked by default, like DeVeDe) uses all the
  room of the DVD up to the highest quality a DVD allows. Burn it (with the 0.1.41 options) or **save the ISO
  image**. ffmpeg, dvdauthor and genisoimage are installed if missing. On Windows the screen says it works on Linux
  only for now. Command line: `tamga disc dvd-video`.

### What's new in 0.1.43

- **“Make a cover (CD, DVD, Blu-ray)”**, in color, like Nero CoverDesigner: the CD booklet (12 × 12 cm), the back of
  the CD case with its two spines, the round disc label, and the sleeve of a DVD or Blu-ray case. Ready-made
  color themes, plain or two-color gradient background (five directions) or a picture of yours, text colors, five
  fonts, a photo; drag the title, artist and photo on the preview; the track list fills itself from the audio CD
  (or the files to burn). Saved as a **real-size PDF** on A4 sheets with cut and fold marks (print at 100%), and the
  disc label as a **PNG** picture for printers that print on discs.

### What's new in 0.1.42

- **“Make an audio CD (music)”** (Linux and Windows): music of every kind (MP3, FLAC, WAV, OGG, Opus, AAC/M4A,
  ALAC, WMA, AIFF, APE…) or the sound of videos becomes an audio CD that plays everywhere (hi-fi, car). Add tracks
  or a whole folder (or drop them on TAMGA), order them with ↑ ↓, choose the **pause** between tracks (0 to 10 s,
  2 s by default); the **titles** are written on the CD (CD-TEXT, Linux), taken from the files; the bar shows the
  **minutes** used and left on the CD. TAMGA converts everything itself with ffmpeg (installed if missing;
  Windows: with winget). Copy-protected tracks (DRM) are refused clearly. Command line: `tamga disc audio-cd`.

### What's new in 0.1.41

- **Burn options, like Nero**, for every disc (files or image): every **speed** the burner accepts with the disc
  in it (or “the fastest”), a **test first** with the laser off (nothing is written, then the real burn; Linux,
  CD-R/RW and DVD-R/RW), **check after burning** (the disc is read back and compared), and **several discs** one
  after the other (TAMGA waits for the next blank disc by itself). While burning: the **buffers** (TAMGA's and
  the burner's; Windows: one), the real speed (“16x”) and the time left. Burn-Proof is always on when the burner
  has it. Command line: `--speed 16x`, `--test`, `--verify`, `--copies N`, `tamga disc speeds`.

### What's new in 0.1.40

- **Windows installation sticks**: “Put an image on a USB stick” now takes Windows 10 and 11 installation .iso
  files (and other .iso files that start UEFI computers). The stick is formatted in FAT32, the files are copied,
  and install.wim, too big for FAT32, is split so Windows Setup can read it. The stick starts UEFI computers
  (nearly all made after 2012).

### What's new in 0.1.39

- **“Put an image on a USB stick (to start a PC)”** (Linux and Windows): a Linux .iso (Ubuntu, Fedora, Mint,
  Debian…) or a disk .img (Raspberry Pi…) is copied as it is to the stick, then **read back and compared**.
  Only USB drives are offered, never the system disk; nothing is written without “I agree that everything on this
  stick is erased”, and just before writing TAMGA checks again that it is the same stick. Command line:
  `tamga usb write ubuntu.iso --erase`.

### What's new in 0.1.38

- **DAEMON Tools images**: **.mdx** and version-2 **.mds** (DAEMON Tools, Alcohol 2.0), to burn or convert — also
  compressed or encrypted ones, with or without a password (TAMGA asks for it).

### What's new in 0.1.37

- Even more disc images, to burn or convert: **.daa** (PowerISO), **.gbi** (gBurner), **.uif** (MagicISO) — also
  password-protected ones —, **.c2d** (Roxio), **.cif** (Easy CD Creator), **.b5t/.b6t** (BlindWrite), **.cso**
  (PSP), and images compressed in **.gz** or **.xz** (“game.iso.gz”). The name of the program that made the image
  is shown.

### What's new in 0.1.36

- **Fill bar** when burning: what will be burned on the room of the inserted disc (“2.25 GB of 4.7 GB (DVD+R) —
  2.45 GB left”); green when it fits, orange above 90 %, red when it is too full (with how much is too much).
  Without a disc, it counts the smallest disc that is enough.

### What's new in 0.1.35

- More disc images, to burn or convert: **.mds/.mdf** (Alcohol 120%), **.cdi** (DiscJuggler), **.isz** (UltraISO,
  also password-protected: TAMGA asks for the password), **.ecm** and **.chd** (MAME). They are read without being
  copied. Command line: `--password` for a protected image.

### What's new in 0.1.34

- **Disc images from other programs** (Linux and Windows): “Burn a disc image” now also burns **.cue/.bin**
  (CDRWIN, ImgBurn), **.nrg** (Nero), **.ccd/.img** (CloneCD) and **.toc** (cdrdao) — a disc of files like an ISO
  image; a music CD, a mixed CD, a Video CD or a game disc onto a CD, in one go (Linux: cdrdao; Windows: music CDs).
- **“Convert a disc image”**: the image becomes a **.iso** that Windows and Linux open with a double-click, or
  **.bin + .cue** when there is music. The original is not changed. Command line: `tamga disc image`,
  `tamga disc convert`, `tamga disc burn-image`.

### What's new in 0.1.33

- **“Copy a disc into an ISO image”** (Linux and Windows): insert a data CD, DVD or Blu-ray, “Copy the disc” —
  TAMGA makes a single .iso file named after the disc (in Downloads), to keep or burn again later. A disc
  burned in one go is copied byte for byte (a disc that starts a computer still does); a disc burned in
  several goes keeps all its files. Store-bought discs protected against copying are not copied. Command line:
  `tamga disc copy`.

### What's new in 0.1.32

- **“Close the disc”** box (ticked by default) when burning: ticked, nothing more can be added and the disc
  reads everywhere; unticked, the disc stays open and **files can be added to it later** — TAMGA recognises
  an open disc and proposes “Add the files to this disc” (those already burned stay). Command line:
  `--no-close`, `--add`.

### What's new in 0.1.31

- **“Erase a rewritable disc (RW)”** (Linux and Windows): a CD-RW, DVD±RW or BD-RE is emptied to be burned
  again, only after you tick “I accept erasing…”; “Full erase” for a disc that causes trouble. Command line:
  `tamga disc erase`.

### What's new in 0.1.30

- **“Burn an ISO image to a disc”** (Linux and Windows): drop a .iso file on TAMGA (a Linux distribution, a
  backup…), insert a blank disc, “Burn” — the image is written as it is, to install or start a system from the
  disc. Command line: `tamga disc burn-iso <image.iso>`.

### What's new in 0.1.29

- **“Burn files to a CD, DVD or Blu-ray”** (Linux and Windows): add files and folders, TAMGA says if they fit,
  picks the burner holding a blank disc (with several burners, a list shows each one and its disc), and burns
  a disc every computer can read, then ejects it. A rewritable disc that holds files is erased only if you
  agree. Command line: `tamga disc drives`, `tamga disc burn <files…>`.

### What's new in 0.1.28

- **New family “Burn and copy”** on the home screen, first function: **“Make an ISO image of a folder”** (Linux
  and Windows). One button to choose the folder; TAMGA says the size and which disc the image fits on (CD,
  DVD, Blu-ray), proposes the disc name, and makes the image next to the folder. Linux: xorriso (installed by
  TAMGA if missing); Windows: IMAPI2, which comes with Windows. Command line: `tamga disc iso <folder>`.
  Next releases add burning, erasing, copying a disc, ISO to USB drive, audio CD, video DVD and VCD.

### What's new in 0.1.27

- **“Start it”** right after a one-click installation (a package, a program folder, a Java program): the
  program opens from its menu entry, without looking for it. A program made for the terminal says so in one
  sentence.

### What's new in 0.1.26

- **Installed software in one click**: after choosing a program in “Rebuild the file of an installed
  program”, one question and **“Make its installation file (.deb)”** — rebuilt in this computer's format, from
  its files on the disk (settings included), and saved without further questions. Other formats are still
  under “Make a package of it for another system…”.

### What's new in 0.1.25

- **Clearer home screen**: the buttons are sorted into two families, each with its title — “Install and keep up
  to date” (follow software, update my AppImages, several packages at once, from source code) and “Make
  packages and installers”.

### What's new in 0.1.24

- **Several files dropped at once** (Linux): TAMGA first asks “What do you want to do with these files?” —
  **“Install them on this computer”** installs them all together in one click (converted first if needed, one
  password), or “Convert them for another system…” (the former batch screen).

### What's new in 0.1.23

- **Simpler “Make a package from a program's folder”** (a game, an unpacked program): TAMGA says in one sentence
  what will happen (“the program will be placed in /opt/…, with its menu entry and a command”) and
  **“Install it on this computer”** does it all, with one password. “Change the details…” shows the former
  form; “Make a package of it for another system…” the full package screen.

### What's new in 0.1.22

- **Simpler “Create an installer” wizard** (Java .jar or Windows .exe): one question — “What do you want to
  do with this program?” — what TAMGA will make, in plain words, and three buttons: **“Install it on this
  computer”** (Java program on Linux: the package is made and installed, one password), “Create the
  installer”, and “Choose the details…” (the full wizard). If Java can't be downloaded, “Use the computer's
  Java” tries again in one click.

### What's new in 0.1.21

- **Signatures**: an AppImage signed by its publisher shows “✓ Signed by the publisher” on the package screen
  (and a “Signed” tag in “My AppImages”); one changed after signing shows a red warning. A signed AppImage is
  only updated by a new version signed with the same key. For software followed on GitHub, TAMGA also reads
  the files published next to the program (signature `.asc`/`.sig`, checksum lists such as `SHA256SUMS` or
  `.DIGEST`), finds the publisher's key by itself and checks everything before installing.
- Fixed: followed software that only publishes an AppImage (KeePassXC…) is now installed.

### What's new in 0.1.20

- **One-click install from the package screen**: after dropping a file on TAMGA, one question — “What do you
  want to do with this package?” — with a sentence saying what will happen, and two buttons: **“Install it on
  this computer”** (TAMGA prepares it for your system if needed, then installs it) and “Make a package of it
  for another system…” (the full screen: formats, details, options, dependencies).

### What's new in 0.1.19

- **Follow a project's source code** (GitHub, GitLab, Codeberg): at each new published version, TAMGA
  downloads it, installs what is missing, builds it, makes a package and installs it — **one password**.
  On the source code screen, “Rebuild it at each new version” is ticked for project links; on the followed
  software screen, a project that publishes no ready-made Linux program gets “Build it from its source
  code”. Same with `tamga follow add <link> --code`. Tested on GitHub in Fedora, openSUSE, Arch and Debian
  virtual machines with nsxiv from Codeberg.

### What's new in 0.1.18

- **TAMGA guide** (“Guide” button at the top, and “New here?” link under the drop zone): every function in
  three lines — what it is, what it is for, how to do it — with an “Open” button that takes you to the
  right page. Functions are sorted by level: **Easy**, **A bit technical**, **For experts**. On Windows,
  the guide shows the Windows functions. In 7 languages.

### What's new in 0.1.17

- **Update my AppImages**: TAMGA finds the AppImages on this computer (AppImageLauncher's folder and the
  folders it watches, ~/Applications, Downloads, Desktop… and the folders you add), reads where their new
  versions appear (written in the AppImage itself, or the GitHub page you give), downloads the new version,
  **checks it**, and puts it **in the same place under the same name** — menu shortcuts keep working. The
  old version is kept aside: “Launch to try it”, “Delete the old version” (it goes to the **Trash**), or “Go
  back to the old one”. One button per AppImage, and “Update all”; a notification tells you about new
  versions. Same with `tamga appimages`. Tested on GitHub with a real AppImage (linuxdeploy).

### What's new in 0.1.16

- **Install a program from its source code — one link, one button, one password.** Paste the link of a
  GitHub, GitLab or Codeberg project, or of a .tar.gz / .zip archive (or choose a folder), click “Read”:
  TAMGA downloads the latest published version and says in plain words what it recognised and what it will
  do. Click **“Install”**: TAMGA installs what is missing, builds the program, makes a package for your
  system and installs it — **the administrator password is asked only once** for every step. While it
  works, the steps are shown in plain words and the command lines are tucked away in “Details”. Same with
  `tamga capture <link> --install`. Tested on GitHub in Fedora, openSUSE, Arch and Debian virtual machines:
  fzf from its GitHub link, installed with a single administrator session.

### What's new in 0.1.15

- **“Followed software” made simple and explained**: what it is for, how to do it in three steps, examples;
  **one box** (the program's address) and **one button** (“Follow”), and “Install it right away” ticked.
  TAMGA looks at the address first: in an APT or RPM repository it lists the packages and picks the one named
  in what you pasted (VS Code → code), and it **finds the publisher's key by itself** — given by the source,
  or found on a keyserver through the repository's signature, or on the repository's website — and keeps it
  **only if it verifies the repository's signature**. Package name, display name and key are in “Advanced
  options (optional)”. Same with `tamga follow add <address>`. Tested on GitHub with VS Code's APT and RPM
  repositories given by their address alone.

### What's new in 0.1.14

- **The system label is shown in full** at the top of the window (“This system: Fedora Linux 45 (Workstation
  Edition) · Fedora family — .rpm packages”), on two lines when the window is narrow.
- **Verbose mode: the log shows inside TAMGA**, in a panel at the bottom of the window (Copy, Enlarge,
  Close): no terminal is needed any more. It is the default choice; a terminal can still be chosen.
- **Terminals installed as AppImages are found** (Hyper, WezTerm, Ghostty, kitty, Alacritty) in
  ~/Applications — or the folder chosen in AppImageLauncher — Downloads, Desktop, ~/.local/bin… With Hyper,
  which cannot run a command by itself, TAMGA opens it and copies the command: paste it (Ctrl+Shift+V) and
  press Enter. A custom command written for Hyper (“hyper -e {cmd}”) is replaced by Hyper itself.

### What's new in 0.1.13

- **Source code: missing build tools and libraries are found and installed.** TAMGA reads what the project
  asks for (debian/control, .spec, PKGBUILD, CMake, Meson, configure.ac, the documentation) and, while
  building, the error messages (“No package 'gtk+-3.0' found”, “fatal error: SDL.h”, “cannot find
  -lImlib2”, “cmake: command not found”…). It turns each need into a package of your system and installs
  everything at once, with **a single administrator password**, then builds again. Tested on GitHub in
  Fedora, openSUSE, Arch and Debian virtual machines, starting from a system without build tools, with test
  projects and a real one (nsxiv: Imlib2, X11, Xft, libexif).

### What's new in 0.1.12

- **Source code: TAMGA reads the project** (“Make a package from source code or a .sh”, or `tamga capture`) to know
  how to build and install it, its name and its version. Besides autotools, CMake, Meson, Makefile and
  Python, it now knows **npm** programs, **Electron** apps, **Rust** (Cargo), **Go**, **Qt** (qmake),
  **SCons**, and **Java** (Gradle, Maven: the .jar is then packaged like any Java program). For a project it
  does not know, it **reads INSTALL, README, BUILDING…** and uses the commands written there. It says which
  build tools are missing, and which system packages the documentation asks for. Tested on GitHub with
  small test projects and with real ones (hexyl, fzf, cowsay): built, packaged as .deb, installed and run.

### What's new in 0.1.11

- **Updates by the system** (Followed software → “Updates by the system”, or `tamga follow system <name>`):
  the updates of a followed program now come with the system's own updates — Software, Discover, Mint's
  Update Manager, `apt upgrade`, `dnf upgrade`, `zypper up`, `pacman -Syu` —, without going through TAMGA.
  When the publisher's repository is made for your system (an APT repository on Ubuntu or Mint, an RPM
  repository on Fedora or openSUSE) and their key was imported, TAMGA adds it to the system with the key, as
  the official installation would. Otherwise (a .deb-only program on Fedora, a GitHub project, a plain
  link…), TAMGA keeps a small local repository on the computer: a system service without administrator
  rights checks the new versions, verifies them, converts them and puts them there, and the update manager
  sees them like any other update. “Undo” removes everything TAMGA added; the program stays installed.
  Tested on real Fedora, openSUSE, Arch and Debian machines: a program installed by TAMGA is updated by dnf,
  zypper, pacman and apt when its new version comes out.

### What's new in 0.1.10

- **TamgaPort — make any Windows program portable, on a USB drive** (TAMGA for Windows → “Make a program
  portable”, or `tamga port`). TAMGA notes the state of Windows, you install the program as usual, then
  TAMGA finds what changed — its folder, its settings, its registry keys — and puts it on the drive with
  the **TamgaPort.exe** menu. On any PC, the menu starts the program: its settings come from the drive and
  go back there when it closes, including the ones it creates while running, and the PC gets back exactly
  what it had before (its own settings under the same names too). Tested on Windows with a program that
  counts its runs (registry and AppData) and with Notepad++. Programs that need a driver, a Windows service
  or an activation tied to the PC cannot become portable. (“TamgaPort” is a temporary name.)

### What's new in 0.1.9

- **Repair a package** (open a .deb, .rpm or Arch package, then choose its own format, or `tamga repair`):
  when a program does not start because its package forgot a dependency — for example Freebuff's .deb,
  which uses the sound library without asking for it — TAMGA adds only the missing libraries. It keeps the
  package's format, files and scripts, and raises its revision so that it replaces the damaged one. On
  Debian, Ubuntu or Kali, apt tells TAMGA what the declared dependencies already bring in.
- **Fix**: on Ubuntu 24.04, the sound library `libasound2` was translated into the wrong package
  (`liboss4-salsa-asound2` instead of `libasound2t64`) when converting to .deb.

### What's new in 0.1.8

- **Electron programs in Snap and Flatpak, tested for real**: VS Code and Freebuff, converted by TAMGA to a
  Flatpak, a sandboxed (“strict”) Snap and a classic Snap, then installed on Ubuntu 24.04 and Fedora: their
  window opens. A sandboxed Snap of an Electron program now gets the “browser-support” access Chromium needs.
  A classic Snap, like an AppImage, takes the sound, OpenGL and GTK libraries from the desktop.
- **Fix**: an AppImage or a classic Snap of a program that uses NSS (Electron programs, browsers) now
  includes the modules NSS loads by itself; VS Code no longer stops on Fedora.

### What's new in 0.1.7

- **Signed .rpm packages are checked with the publisher's key**: when you follow software whose .rpm package
  is signed but whose repository is not (or that you follow through a plain link or a GitHub project),
  TAMGA checks the signature inside the package itself, as dnf does. A package signed with another key,
  modified after signing, or not signed at all although you imported a key, is refused. Tested with Google
  Chrome on Fedora and openSUSE.

### What's new in 0.1.6

- **Publisher keys from GnuPG keyrings**: TAMGA now reads the key files GnuPG makes — `pubring.kbx` and the
  `.gpg` files created by `gpg --keyring … --import`, and old keyrings like those in `/usr/share/keyrings` —
  and shows the publisher's name next to the key's fingerprint. Before, the name could be missing and a
  signature made with a subkey could be refused.
- **“Signed by the publisher” says whose key signed** (hover over the label), and an APT line with
  `signed-by=/path/key.gpg` reuses that key when it is already on the computer.

### What's new in 0.1.5

- **`tamga follow --help`** now shows the help of the follow command, in English, French or Turkish like the
  other commands, and `tamga --help` lists it. The help shows the English words (`follow add`, `--package`…);
  the French ones (`suivre ajouter`, `--paquet`…) work too.

### What's new in 0.1.4

- **Follow software** (home screen → “Follow software”, or `tamga follow`): for software its publisher only
  releases for some distributions (for example only as a .deb), TAMGA follows its source — signed APT or RPM
  repository, GitHub project, update file of an Electron program, or plain link —, imports the publisher's key,
  checks every download, converts the software for this computer and installs it. It then looks for new
  versions in the background (10 minutes after start-up, then every 12 hours) and tells you with a desktop
  notification, or installs them if you choose so (Settings → Followed software). Tested on real Fedora,
  openSUSE and Arch machines with VS Code (Microsoft's signed repositories) and Freebuff.
- **Sandboxed (“strict”) Snap**, on the core24 base: the same on every distribution; GTK programs use Snap's
  GNOME platform. Tested on Ubuntu, Fedora, Debian, Arch and openSUSE.
- **Sounds**: a small soft sound for each action, never a “you won / you lost” sound for an ordinary gesture
  (Settings → Sounds: on or off, volume, listen to all of them).
- **Electron programs** (VS Code, Discord, Freebuff…) converted better, and the **Flatpak base follows the
  program** (GNOME, KDE or Freedesktop). Fix for Arch: a missing library could be translated into the wrong
  package. Full list in [CHANGELOG.md](CHANGELOG.md).

### What TAMGA does

| From ↓ / To → | .deb | .rpm | Arch | .sh | AppImage | Snap | Flatpak | Slackware | tar | .slp |
|---|:---:|:---:|:---:|:---:|:---:|:---:|:---:|:---:|:---:|:---:|
| **.deb** (Debian, Ubuntu, Mint…) | — | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| **.rpm** (Fedora, RHEL, openSUSE…) | ✅ | — | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| **Arch** (.pkg.tar.zst, .pacman) | ✅ | ✅ | — | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| **.sh** made by TAMGA | ✅ | ✅ | ✅ | — | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| **AppImage** (type 2) | ✅ | ✅ | ✅ | ✅ | — | ✅ | ✅ | ✅ | ✅ | ✅ |
| **Snap** (.snap) | ✅ | ✅ | ✅ | ✅ | ✅ | — | ✅ | ✅ | ✅ | ✅ |
| **Flatpak** (.flatpak) — with the flatpak program | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | — | ✅ | ✅ | ✅ |
| **Slackware** (.txz, .tgz, .tbz, .tlz) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | — | ✅ | ✅ |
| **tar archives** (.tar, .tar.gz, .tar.xz, .tar.bz2, .tar.zst, .tar.lz, .tar.lzma, .tar.Z, .tar.lz4) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | — | ✅ |
| **Stampede** (.slp) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | — |
| **Solaris** (.pkg, .pkg.gz) — read only | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |

- **Install directly**, like AlienGUI: after converting, the **Install** button installs the package
  with the system's package manager (apt, dnf, zypper, pacman, Slackware's upgradepkg), asking for
  the administrator password.
- **Faithful conversion**: permissions, owners, symbolic links and configuration files are preserved.
- **Dependencies translated** for the target distribution: TAMGA reads the libraries the programs
  really use (ELF analysis) and the interpreters its scripts need (Python, Perl, Ruby, Node…),
  asks the local system (is the package installed? available in the repositories?), then uses its
  correspondence tables and, optionally, Repology.
- **Self-contained .sh installer**: checks the architecture, glibc and libraries, suggests the right
  install command (apt, dnf, zypper, pacman), backs up replaced files and provides an uninstaller.
- **Original install scripts** adapted to the target format (advanced option, off by default).
- **100% Rust engine**: no need for dpkg, rpmbuild or makepkg to convert.
- **Missing libraries supplied automatically**: when a library used by the programs does not exist on
  the target distribution (for example ICU 70 on Fedora), TAMGA downloads it over HTTPS from the official
  repositories of the package's own distribution (Debian, Ubuntu, Fedora, AlmaLinux/EPEL, openSUSE, Arch),
  checks its SHA-256 checksum and stores it in `/usr/lib/tamga/<package>`; the package's programs are
  started with it, the rest of the system is not touched. Tested for real: an Ubuntu 22.04 .deb running
  on Fedora, an Arch package on Fedora, an AlmaLinux 9 .rpm on Ubuntu 24.04.
- **Several packages at once**: choose or drop several files, they are all converted to the same format.
- **Machine gallery**: the machine the package is for (Raspberry Pi, ARM boards, RISC-V, servers…) is chosen
  on its drawing, in 64 or 32 bits; TAMGA shows which machines suit the package's programs, and the file name
  follows (`_arm64.deb`, `.aarch64.rpm`, `-aarch64.pkg.tar.zst`…).
- **Installed software** (home screen): the list of the software installed on the computer (dpkg, rpm, pacman,
  and programs installed by a TAMGA .sh); TAMGA rebuilds the installation file of the one you choose from its
  files on disk, in its own format or another one, without touching the computer (`tamga repack`). On Windows,
  the “Apps” list: a setup.exe or portable version is made from the program's folder.
- **Install several packages**: a folder (sub-folders included), files or a .tar.gz / .zip archive; the
  packages are converted to the system's format if needed, then installed together by one command of apt,
  dnf, zypper or pacman, which handles their order (`tamga install`).
- **Program folder → package**: a program that lives in one folder gets a package that puts it in /opt, with
  a command in /usr/bin and its menu entry with its icon (found in the folder, or made from its initials)
  (`tamga folder`).
- **Captured installation** (like checkinstall), for source code (configure, CMake, Meson, Makefile, Python) or
  an install script (.sh): TAMGA builds it, then runs the installation as administrator in a copy of the system
  set aside (overlayfs). Nothing is really installed: TAMGA keeps the new files and makes a real package of
  them, which installs and uninstalls cleanly (`tamga capture`).
- **AppImage**: an AppImage is read without being started and becomes a .deb, .rpm, Arch package…; any package
  can become an AppImage, with the libraries it needs and the official AppImage runtime.
- **Snap and Flatpak**: any package can become a **Snap** (written by TAMGA itself), “classic” (the program sees
  the whole system, like an AppImage; `sudo snap install --dangerous --classic ./file.snap`) or **sandboxed**
  (“strict”, on the core24 base, the same everywhere; GTK programs use Snap's GNOME platform;
  `sudo snap install --dangerous ./file.snap`), or a **Flatpak** (on the Flathub base that suits the program:
  GNOME, KDE or Freedesktop; `flatpak install --user ./file.flatpak`; needs the flatpak program). The libraries
  that could be missing elsewhere are added. Snaps (even from the Snap Store) and Flatpaks are read back too.
- **Follow software**: for software only released for some distributions, TAMGA follows the publisher's source
  (signed APT or RPM repository, GitHub, Electron update file, plain link), checks every download with the
  publisher's key or published checksum, converts and installs it, and tells you about new versions — or
  hands it over to the system's update manager, so its updates come with the system's. You only paste the
  program's address: TAMGA finds the package and the publisher's key by itself.
- **Package check**: TAMGA reopens the created package, then lets the distribution's official checker
  (lintian, rpmlint, namcap) review it, and explains the result in plain words.
- **Build folder**: instead of a finished package, get a folder (files + an information sheet) to edit
  by hand, then open it again in TAMGA to build the package.
- **Alien's other options**: fix file permissions, choose the architecture, increase the release by 1.
- **Settings** (**⚙ Settings** button at the top, or **Ctrl+,**): language, dark or light theme, interface
  size, rune words, save folder, updates, verbose mode. They are kept in a real file
  (`~/.config/tamga/settings.json`, `%APPDATA%\tamga\settings.json` on Windows) that survives updates.
- **Verbose mode** (Settings): everything TAMGA does is shown live, **inside TAMGA** (a panel at the bottom
  of the window, no terminal needed) or in a terminal of your choice (the full list of known terminals is
  shown, Hyper included, also as an AppImage; Windows: PowerShell, Windows Terminal or Hyper), and saved in
  `~/.cache/tamga/journal.log`.
- **Java programs (.jar)**: a .jar becomes a real Linux package — command in `/usr/bin`, menu entry and
  icons for programs with windows, Java declared as a dependency with the right name for each distribution.
  Option **Include Java**: TAMGA adds Java (Eclipse Temurin, downloaded from adoptium.net and checked by
  SHA-256) to the package, so the program works even where Java is not installed.
- **“Create an installer” assistant** for beginners: drop a .jar, check the details TAMGA found (name,
  version, publisher, menu category, icon), tick the files you want (.deb, .rpm, openSUSE .rpm, Arch, .sh)
  and TAMGA builds them all at once. No icon in the .jar? Choose an image (.png, .jpg, .ico…) or let TAMGA
  create one with the program's initials; every size needed is made automatically. Command line:
  `tamga installer program.jar --for deb,rpm,arch,sh --with-java`.
- **Windows installers** (`setup.exe`) **and portable versions** (one .exe that runs without installing),
  for a Java program (Java for Windows is always included) or a **Windows program** (an .exe, or its whole
  folder when it needs the .dll files next to it — name, version, publisher and icon are read from the .exe).
  The installer speaks 7 languages (chosen at start-up), shows the license if there is one, offers a
  **standard** or **custom** installation (folder, for me or for all users, components, desktop and Start
  menu shortcuts, file types), appears in Windows' “Apps” and comes with its uninstaller. Silent
  installation for IT departments: `setup.exe /S [/D=folder] [/LANG=en] [/ALLUSERS] [/NODESKTOP]`.
  Command line: `tamga windows program.exe` or `tamga installer program.jar --for win-setup,win-portable`.
- **TamgaPort: any Windows program on a USB drive**, with its settings: TAMGA captures its installation, and the
  TamgaPort.exe menu on the drive starts it on any PC and leaves the PC clean (`tamga port start`, install the
  program, then `tamga port finish --out E:\`).
- **Recover the Java program**: when a package or an installer contains a program written in Java, TAMGA
  finds its main .jar, its start class and the other .jar files it needs, and merges them into **one .jar**
  that runs anywhere Java is installed (`tamga jar package.deb`). Only a Java program can become a .jar.
- **Java installers from other publishers** (`.sh` files and installer `.jar` files of many Java programs): their
  content can only be obtained by running them. TAMGA does so **only with your consent** (Settings: ask every time — the default —,
  always allow, or never), without a window, in a temporary folder, without administrator rights and, when
  **bubblewrap** is installed, locked in (read-only system, no Internet, no access to your files).
- **Command-line mode**: `tamga convert package.deb --to rpm [--install]` (see `tamga help` and the [command-line guide](docs/CLI.md)).
- **Updates itself**: TAMGA looks for a new version on its GitHub Releases page and installs it
  (Settings → **Updates**; in a terminal, `tamga update`).
- **Your language**: Settings → language (English, Français, Türkçe, Español, Italiano, Português, العربية).
- **Old Turkic runes**: while TAMGA works, a ring of runes in the Orkhon script turns around the seal.
  Each task starts with a **jump into hyperspace** (runes burst out of the seal at light speed), then a
  **rain of runes** in which your words pass by in gold, in reading direction. **Settings → Runes**: add as many
  words as you like (written in runes as you type: every vowel is written, read from right to left), choose for
  each word whether it appears in the **ring**, in the **rain** or in both, go back to the default words (TÜRK,
  ALLAH, TÜRKİYE, MOHAMED S.A.V., İSLAM) and preview the journey. It can be turned off, and nothing moves when the system asks for less motion.

### Screenshots

| | | |
|---|---|---|
| <img src="docs/screenshots/home.jpg" alt="Home"> Home | <img src="docs/screenshots/package.jpg" alt="Package"> Package and target | <img src="docs/screenshots/dependencies.jpg" alt="Dependencies"> Dependencies |
| <img src="docs/screenshots/result.jpg" alt="Result"> Result | <img src="docs/screenshots/assistant-java.jpg" alt="Java"> Installers for a Java program | <img src="docs/screenshots/assistant-windows.jpg" alt="Windows program"> Installers for a Windows program |
| <img src="docs/screenshots/rune-voyage-jump.jpg" alt="Jump"> Jump into hyperspace | <img src="docs/screenshots/rune-voyage-rain.jpg" alt="Rain"> Rain of runes | <img src="docs/screenshots/runes-words.jpg" alt="Your words"> Your words in runes (Settings) |
| <img src="docs/screenshots/settings.jpg" alt="Settings"> Settings | <img src="docs/screenshots/settings-light.jpg" alt="Light theme"> Light theme | |
| <img src="docs/screenshots/machines.jpg" alt="Machines"> Choosing the machine | <img src="docs/screenshots/installed.jpg" alt="Installed software"> Installed software → installation file | <img src="docs/screenshots/multi-install.jpg" alt="Several packages"> Several packages at once |
| <img src="docs/screenshots/program-folder.jpg" alt="Program folder"> Package from a program folder | <img src="docs/screenshots/capture.jpg" alt="Captured installation"> Captured installation | <img src="docs/screenshots/follow.jpg" alt="Followed software"> Followed software |
| <img src="docs/screenshots/windows-home.jpg" alt="Windows"> TAMGA for Windows | <img src="docs/screenshots/windows-setup-type.jpg" alt="Setup"> A setup.exe made by TAMGA | <img src="docs/screenshots/windows-setup-license-ar.jpg" alt="Arabic"> …in 7 languages (Arabic, right to left) |

### Install TAMGA

**In one line** (all distributions, x86_64 and ARM): the script picks the right file for your system
(.deb, .rpm or .sh), checks its SHA-256 checksum and installs it with your package manager.

```bash
curl -fsSL https://raw.githubusercontent.com/davidharputoglu/tamga/main/install.sh | bash
```

Options: `… | bash -s -- --appimage` (AppImage in your home folder, no administrator rights),
`--uninstall`, `--yes` (no questions). Or download a file yourself from the
[**Releases**](https://github.com/davidharputoglu/tamga/releases) page:

| File | For | Command |
|---|---|---|
| `TAMGA-0.1.49-1.x86_64.rpm` | Fedora, RHEL, openSUSE | `sudo dnf install ./TAMGA-0.1.49-1.x86_64.rpm` |
| `TAMGA_0.1.49_amd64.deb` | Debian, Ubuntu, Mint | `sudo apt install ./TAMGA_0.1.49_amd64.deb` |
| `TAMGA_0.1.49_amd64.AppImage` | all distributions | `chmod +x TAMGA_0.1.49_amd64.AppImage && ./TAMGA_0.1.49_amd64.AppImage` |
| `tamga-0.1.49-x86_64.sh` | all distributions | `sh tamga-0.1.49-x86_64.sh` |
| `tamga-0.1.49-source.tar.gz` | source code | see “Build TAMGA” below |

**ARM processors** (Raspberry Pi, ARM computers) — the same files exist for:
- **aarch64 / arm64** (64-bit): `TAMGA_0.1.49_arm64.deb`, `TAMGA-0.1.49-1.aarch64.rpm`, `TAMGA_0.1.49_aarch64.AppImage`, `tamga-0.1.49-aarch64.sh`
- **armhf** (32-bit): `TAMGA_0.1.49_armhf.deb`, `TAMGA-0.1.49-1.armhfp.rpm`, `tamga-0.1.49-armhf.sh` (no AppImage)

The versions published on GitHub need glibc 2.35 or newer
(Debian 12, Ubuntu 22.04, Linux Mint 21, Raspberry Pi OS 12, Fedora 36+, openSUSE, Arch…).

**TAMGA for Windows** (Windows 10 and 11, 64-bit) makes Windows installers: drop an .exe, a .jar or a
program's folder, and get its `setup.exe` and its portable version. It also converts Linux packages (.deb, .rpm,
Arch, AppImage, Snap…) to install them on a Linux computer: a warning explains what can only be done there
(installing the package, the build folder, Flatpak…).

| File | What it is |
|---|---|
| `tamga-0.1.49-windows-x64-setup.exe` | installs TAMGA (for you, or for all users) |
| `tamga-0.1.49-windows-x64-portable.exe` | runs TAMGA without installing it (USB stick…) |

Both are made by TAMGA itself. They are not signed yet: Windows may show “Windows protected your PC” —
click **More info** then **Run anyway**. TAMGA uses Microsoft Edge WebView2, included in Windows 11 and in
up-to-date Windows 10.

**Updates**: at startup (then every 12 hours) TAMGA reads `latest.json` on the Releases page. When a newer
build is out, it downloads the file that matches how it was installed, checks its SHA-256 checksum and
installs it — without any window for the AppImage and on Windows (installed for you, or portable). A .deb,
.rpm or .sh installation, or a Windows installation for all users, needs administrator rights: TAMGA then
shows an **Install the update** button. The new version starts next time (or **Restart now**). Turn this off,
or check now, in Settings → **Updates**. Versions installed before this feature must be updated once by hand.

### If something goes wrong

- **Empty window on Linux** (NVIDIA card, Wayland, virtual machine): TAMGA already turns off the graphics
  acceleration that causes it. If the window is still empty, start it with
  `WEBKIT_DISABLE_COMPOSITING_MODE=1 tamga` and tell us about your computer in an issue.
- **“Windows protected your PC”**: the files are not signed yet — **More info** → **Run anyway**.
- **See everything TAMGA does**: Settings → **Verbose mode** (the log shows at the bottom of TAMGA, or in a
  terminal); in a terminal, `tamga convert … --verbose`. With **Hyper**, which cannot run a command sent by
  another program, TAMGA opens it and copies the command: paste it (Ctrl+Shift+V) and press Enter.
- **Settings**: they are in `~/.config/tamga/settings.json` (Windows: `%APPDATA%\tamga\settings.json`);
  Settings → **Advanced** shows the file and can **reset** everything.

### Command line

| Command | What it does |
|---|---|
| `tamga analyze package.deb` | describe a package (`--json` for scripts) |
| `tamga deps package.deb --to rpm` | translated dependencies for the target |
| `tamga convert package.deb --to rpm` | convert (`--install` to install right after, several files at once) |
| `tamga installer program.jar --for deb,rpm,win-setup` | all the installers of a Java program |
| `tamga windows program.exe` | `setup.exe` and portable version of a Windows program |
| `tamga jar package.deb` | get the Java program of a package as one .jar |
| `tamga install folder/` | install several packages at once (a folder, files or a .tar.gz / .zip archive) |
| `tamga installed` | list the software installed on this computer |
| `tamga repack gimp` | rebuild the installation file of installed software |
| `tamga folder ~/Games/MyGame` | make a package from a program folder |
| `tamga capture ~/src/program-1.0` | captured installation (source code or .sh script), like checkinstall |
| `tamga update` | check for a new version of TAMGA and install it (`--check`: only check) |
| `tamga help capture` | explain one command, with its options and examples |

Every command, option and example is explained in the **[command-line guide](docs/CLI.md)** (English, French,
Turkish), also shown by `man tamga` once TAMGA is installed.

### How the installation files are built

GitHub builds them automatically (file `.github/workflows/installateurs.yml`):

1. **Actions** tab → **Installateurs TAMGA** → **Run workflow** button;
2. or by pushing a version tag: `git tag v0.1.49 && git push origin v0.1.49`.

A few minutes later, a new Release appears with, for x86_64, aarch64 and armhf, the .deb, the .rpm, the AppImage, the .sh
(made by TAMGA itself from the .deb), the Windows `setup.exe` and portable version (built on Windows, then
packaged by TAMGA itself), the source code archive and `SHA256SUMS.txt`.
You can produce the same files on your own computer with `npm run build` (see below).

### Build TAMGA

**Fedora**
```bash
sudo dnf install webkit2gtk4.1-devel openssl-devel curl wget file \
    libappindicator-gtk3-devel librsvg2-devel libxdo-devel nodejs npm
sudo dnf group install development-tools
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

**Debian / Ubuntu**
```bash
sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file \
    libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev nodejs npm
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

**Then, in the project folder**
```bash
npm install          # installs the Tauri tool
npm run dev          # starts TAMGA in development mode
npm run build        # builds the installers in src-tauri/target/release/bundle/
```

Engine tests: `cd core && cargo test`.

**Windows installers from Linux**: TAMGA includes the Windows launcher (`winstub/`) when it is compiled first:
```bash
rustup target add x86_64-pc-windows-gnu && sudo apt install gcc-mingw-w64-x86-64   # or: sudo dnf install mingw64-gcc
(cd winstub && cargo build --release --target x86_64-pc-windows-gnu)
```

**TAMGA for Windows**: on Windows, with Rust, Node.js and the Visual Studio build tools:
`powershell -ExecutionPolicy Bypass -File tools\build-windows.ps1` → `dist\tamga-0.1.49-windows-x64-setup.exe` and `…-portable.exe`.

### Code layout

```
core/          conversion engine (Rust, no interface) + tamga-cli tool
  src/deb.rs, rpm.rs, pacman.rs, shell.rs,
  slack.rs, slp.rs, svr4.rs                 reading/writing each format
  src/install.rs                            direct installation
  src/update.rs                             TAMGA updating itself (GitHub Releases, latest.json)
  src/prefs.rs                              settings file (settings.json)
  src/terminal.rs                           terminals for the verbose mode (Hyper included)
  src/appimages.rs                          AppImages on this computer (AppImageLauncher's folder, ~/Applications…)
  src/appimageupdate.rs                     updating AppImages (zsync, GitHub), old version kept, Trash
  src/deps.rs, mapping.rs, distro.rs        dependency translation
  src/java.rs, winprog.rs, winpack.rs       Java programs, Windows programs, setup.exe / portable
  src/appimage.rs                           reading and writing AppImages
  src/snap.rs, flatpak.rs                   reading and writing Snaps and Flatpaks
  src/installed.rs, winapps.rs              installed software (Linux, Windows) → installation file
  src/multi.rs                              several packages installed at once
  src/capture.rs, recipe.rs, builddeps.rs   program folder → package, captured installation, source recipes,
                                            missing build tools and libraries
  src/sourcefetch.rs                        source code from a link (GitHub, GitLab, Codeberg, archive, git)
  src/rootsession.rs                        administrator session: one password for every step
  src/launch.rs                             “Start it”: a program just installed, from its menu entry
  src/disc.rs                               burn and copy: ISO images, data discs, burners (xorriso on Linux, IMAPI2 on Windows)
  src/usb.rs                                an image on a USB stick (checked, written, read back)
  src/audiocd.rs                            audio CD: music converted by ffmpeg, pauses, CD-TEXT
  src/cover.rs                              covers: real-size PDF with cut and fold marks
  src/dvdvideo.rs                           video DVD: ffmpeg, dvdauthor, UDF image, fill the disc
  src/vcd.rs                                VCD, SVCD, CVD: ffmpeg, vcdimager, CUE/BIN image, fill the CD
  src/videofile.rs                          DivX, MKV, MP4 files on a data disc; RPM Fusion / Packman for ffmpeg
  src/discimg.rs                            disc images of other programs: .cue/.bin, .nrg, .ccd, .toc (read, convert, cdrdao)
  src/discimg/                              .mds/.mdf, .mdx, .cdi, .chd, .isz, .ecm, .daa/.gbi, .uif, .c2d, .cif, .b6t, .cso, .gz/.xz
  src/port.rs                               TamgaPort: capture of a Windows installation → USB drive
  src/follow.rs, sysrepo.rs                 followed software; updates by the system (local repository)
  src/cli.rs, clihelp.rs                    command line, help for each command (tools/cli_docs.py)
sfx/           format of the Windows installers (shared by the engine and the launcher)
winstub/       Windows launcher: installation assistant, uninstaller, portable version, TamgaPort menu (Win32)
src-tauri/     desktop application (bridge between the interface and the engine)
src/           interface (HTML, CSS, JavaScript) and translations (locales/)
  src/runes.js, voyage.js                   Orkhon runes, rune journey (hyperspace jump, rain of runes)
  src/machines.js                           machine gallery (drawings made in code)
install.sh     one-line installation for Linux
docs/          screenshots; CLI.md and man/: command-line guide and manual pages (tools/cli_docs.py)
assets/        original logo
```

### License

MIT — see [LICENSE](LICENSE) · Disclaimer: [DISCLAIMER.md](DISCLAIMER.md) ·
Privacy: [PRIVACY.md](PRIVACY.md) (these two documents are in French).
The runes use the Noto Sans Old Turkic font, under the
[SIL Open Font License 1.1](src/assets/fonts/OFL-NotoSansOldTurkic.txt).

---

<a id="francais"></a>

## 🇫🇷 Français

Convertisseur intelligent de paquets Linux, comme Alien mais avec une interface graphique :
**.deb ↔ .rpm ↔ Arch ↔ .sh ↔ AppImage ↔ Snap ↔ Flatpak ↔ Slackware ↔ tar ↔ .slp** (+ Solaris .pkg en entrée), avec traduction des
dépendances pour chaque distribution.

### Nouveautés de la 0.1.49

- **Langues et sous-titres du DVD vidéo** (Linux) : toutes les pistes de son des vidéos sont gardées et rangées par
  langue (français, anglais…) ; les sous-titres dans les vidéos ou en fichiers .srt, .ass, .ssa, .vtt posés à côté
  sont pris tout seuls, et « + Sous-titres » en ajoute d'autres. Taille et couleur des sous-titres, affichés dès le
  début ou non. Le menu a une **page « Langues »** (son et sous-titres) pour choisir à la télécommande.

### Nouveautés de la 0.1.48

- **Fichiers vidéo sur un disque** (Linux et Windows) : « Faire un disque vidéo » sait aussi faire du **DivX (AVI)**
  pour les lecteurs de DVD « DivX », du **MKV (H.264)**, du **MKV (HEVC)** et du **MP4 (H.264)** pour les télés, les
  consoles et les ordinateurs, gravés sur un disque de données (CD, DVD ou Blu-ray). TAMGA choisit tout seul la
  taille de l'image et la qualité de chaque vidéo (jamais agrandie) ; **« Remplir tout le disque »** prend toute la
  place du disque. « Enregistrer les vidéos dans un dossier… » est là pour une clé USB.
- **Encodeurs installés tout seuls** : sous Fedora et openSUSE, dont le ffmpeg n'a ni H.264 ni HEVC, TAMGA demande
  **une seule fois** (bouton « Installer ») avant d'ajouter RPM Fusion ou Packman, puis le fait tout seul.
  En ligne de commande : `tamga disque divx | mkv | hevc | mp4`.

### Nouveautés de la 0.1.47

- **VCD, SVCD et CVD** (Linux) : l'écran du DVD vidéo devient « Faire un disque vidéo (DVD, VCD, SVCD, CVD) », avec
  un choix « Sorte de disque ». Vos vidéos vont sur un CD que les lecteurs de salon lisent (ceux de DVD aussi) :
  **VCD** (environ 80 minutes, qualité d'une cassette vidéo), **SVCD** (image plus belle, environ 35 à 60 minutes)
  ou **CVD** (entre les deux). **« Remplir tout le disque »** marche aussi pour le SVCD et le CVD ; pour le VCD, la
  case est grisée et l'écran dit pourquoi (sa norme impose une qualité fixe). Gravez-le d'un coup, ou
  **enregistrez l'image CUE/BIN**. ffmpeg, vcdimager et cdrdao sont installés s'ils manquent. En ligne de commande :
  `tamga disque vcd | svcd | cvd`.

### Nouveautés de la 0.1.46

- **Menu du DVD vidéo** (Linux), comme les DVD du commerce : le DVD s'ouvre sur une page d'accueil avec son titre,
  « Lire tout », « Vidéos » (l'image de chaque vidéo) et « Chapitres » (l'image de chaque chapitre), sur plusieurs
  pages avec « Précédent », « Suivant » et « Menu » ; on choisit avec les flèches de la télécommande, le bouton
  choisi s'allume. Couleurs toutes prêtes, fond uni, dégradé ou image à vous, polices, couleurs du texte et du
  bouton choisi, **musique de fond** qui tourne en boucle, aperçu de chaque page. À la fin du film, le DVD revient
  au menu.
- Windows : l'écriture d'une clé USB réessaie quelques fois une écriture ou une lecture refusée (comme Rufus).

### Nouveautés de la 0.1.45

- **Importer une pochette et la refaire à la bonne taille** : dans « Faire une pochette », « Importer une
  pochette… » lit une image (JPG, PNG, WebP, BMP, GIF, TIFF, ICO) ou la première page d'un PDF (Linux). TAMGA
  reconnaît ce que c'est à sa forme (devant de CD, étiquette ronde, livret ouvert, arrière de CD avec les tranches,
  jaquette de DVD ou de Blu-ray entière, devant de DVD ou de Blu-ray seul, ou simple image ; un menu « C'est… » le
  corrige) et refait chaque partie **panneau par panneau** : une jaquette de DVD devient une jaquette de Blu-ray
  (devant sur le devant, tranche sur la tranche, dos sur le dos), un devant de CD, une étiquette… Autres façons de
  l'adapter : remplir, tout montrer, étirer. Les textes de TAMGA peuvent aller par-dessus (non d'office).
- **« Cette partie en image ou PDF… »** : la partie montrée s'enregistre en PNG, JPG, WebP, BMP, TIFF ou PDF à la
  vraie taille (transparence gardée en PNG, WebP et TIFF).

### Nouveautés de la 0.1.44

- **« Faire un DVD vidéo (lecteur de salon) »** (Linux) : des vidéos de toutes sortes (MP4, MKV, AVI, MOV, vidéos
  de téléphone…) deviennent un vrai DVD pour la télé. PAL ou NTSC, chapitres (au début de chaque vidéo et toutes
  les 5 minutes, ou comme vous voulez), bandes noires s'il le faut (jamais d'image coupée ni déformée), silence
  ajouté à une vidéo sans son. TAMGA choisit tout seul la taille de l'image et la qualité ; **« Remplir tout le
  disque »** (cochée d'office, comme DeVeDe) prend toute la place du DVD, jusqu'à la qualité la plus haute qu'un DVD
  permet. Gravez-le (avec les options de la 0.1.41) ou **enregistrez l'image ISO**. ffmpeg, dvdauthor et
  genisoimage sont installés s'ils manquent. Sous Windows, l'écran dit que c'est pour l'instant sous Linux
  seulement. En ligne de commande : `tamga disque dvd-video`.

### Nouveautés de la 0.1.43

- **« Faire une pochette (CD, DVD, Blu-ray) »**, en couleurs, comme Nero CoverDesigner : le livret du CD
  (12 × 12 cm), l'arrière du boîtier de CD avec ses deux tranches, l'étiquette ronde du disque, et la jaquette d'un
  boîtier DVD ou Blu-ray. Couleurs toutes prêtes, fond uni, dégradé de deux couleurs (cinq sens) ou image à vous,
  couleurs des textes, cinq polices, une photo ; titre, artiste et photo se déplacent en les faisant glisser sur
  l'aperçu ; la liste des morceaux se remplit toute seule depuis le CD audio (ou les fichiers à graver).
  Enregistrée en **PDF à la vraie taille** sur des feuilles A4, avec les traits de coupe et de pliage (imprimer à
  100 %), et l'étiquette en **image PNG** pour les imprimantes qui impriment sur les disques.

### Nouveautés de la 0.1.42

- **« Faire un CD audio (musique) »** (Linux et Windows) : de la musique de toutes sortes (MP3, FLAC, WAV, OGG,
  Opus, AAC/M4A, ALAC, WMA, AIFF, APE…) ou le son de vidéos devient un CD audio qui se lit partout (chaîne hi-fi,
  voiture). Ajoutez des morceaux ou un dossier entier (ou glissez-les sur TAMGA), rangez-les avec ↑ ↓, choisissez
  la **pause** entre les morceaux (0 à 10 s, 2 s d'office) ; les **titres** sont écrits sur le CD (CD-TEXT, Linux),
  pris dans les fichiers ; la barre montre les **minutes** prises et celles qui restent sur le CD. TAMGA convertit
  tout lui-même avec ffmpeg (installé s'il manque ; Windows : avec winget). Les morceaux protégés contre la copie
  (DRM) sont refusés clairement. En ligne de commande : `tamga disque cd-audio`.

### Nouveautés de la 0.1.41

- **Options de gravure, comme dans Nero**, pour tous les disques (fichiers ou image) : toutes les **vitesses**
  que le graveur accepte avec le disque mis (ou « la plus rapide »), un **essai d'abord** laser éteint (rien n'est
  écrit, puis la vraie gravure ; Linux, CD-R/RW et DVD-R/RW), la **vérification après la gravure** (le disque est
  relu et comparé), et **plusieurs disques** l'un après l'autre (TAMGA attend tout seul le disque vierge suivant).
  Pendant la gravure : les **tampons** (celui de TAMGA et celui du graveur ; Windows : un seul), la vitesse réelle
  (« 16x ») et le temps restant. Le Burn-Proof est mis d'office quand le graveur le connaît. En ligne de
  commande : `--vitesse 16x`, `--essai`, `--verifier`, `--copies N`, `tamga disque vitesses`.

### Nouveautés de la 0.1.40

- **Clés d'installation de Windows** : « Mettre une image sur une clé USB » accepte maintenant les .iso
  d'installation de Windows 10 et 11 (et les autres .iso qui démarrent les ordinateurs UEFI). La clé est formatée
  en FAT32, les fichiers sont copiés, et install.wim, trop gros pour FAT32, est découpé pour que l'installation
  de Windows le lise. La clé démarre les ordinateurs UEFI (presque tous ceux d'après 2012).

### Nouveautés de la 0.1.39

- **« Mettre une image sur une clé USB (pour démarrer un PC) »** (Linux et Windows) : une .iso de Linux
  (Ubuntu, Fedora, Mint, Debian…) ou une image de disque .img (Raspberry Pi…) est copiée telle quelle sur la clé,
  puis **relue et comparée**. Seules les clés USB sont proposées, jamais le disque du système ; rien n'est écrit
  sans « J'accepte que tout ce qu'il y a sur cette clé soit effacé », et juste avant d'écrire TAMGA vérifie encore
  que c'est la même clé. En ligne de commande : `tamga cle ecrire ubuntu.iso --effacer`.

### Nouveautés de la 0.1.38

- **Images DAEMON Tools** : **.mdx** et **.mds** de version 2 (DAEMON Tools, Alcohol 2.0), à graver ou à
  convertir — aussi compressées ou chiffrées, avec ou sans mot de passe (TAMGA le demande).

### Nouveautés de la 0.1.37

- Encore d'autres images, à graver ou à convertir : **.daa** (PowerISO), **.gbi** (gBurner), **.uif** (MagicISO) —
  aussi celles protégées par un mot de passe —, **.c2d** (Roxio), **.cif** (Easy CD Creator), **.b5t/.b6t**
  (BlindWrite), **.cso** (PSP), et les images compressées en **.gz** ou **.xz** (« jeu.iso.gz »). Le nom du
  programme qui a fait l'image s'affiche.

### Nouveautés de la 0.1.36

- **Barre de remplissage** pour graver : ce qui sera gravé sur la place du disque mis (« 2,25 Go sur 4,7 Go
  (DVD+R) — il reste 2,45 Go ») ; verte quand ça tient, orange au-delà de 90 %, rouge quand c'est trop plein (avec
  ce qu'il y a de trop). Sans disque, elle compte le plus petit disque qui suffit.

### Nouveautés de la 0.1.35

- D'autres images, à graver ou à convertir : **.mds/.mdf** (Alcohol 120 %), **.cdi** (DiscJuggler), **.isz**
  (UltraISO, aussi protégées par un mot de passe : TAMGA le demande), **.ecm** et **.chd** (MAME). Elles sont lues
  sans être copiées. En ligne de commande : `--mot-de-passe` pour une image protégée.

### Nouveautés de la 0.1.34

- **Images des autres programmes** (Linux et Windows) : « Graver une image de disque » grave aussi les **.cue/.bin**
  (CDRWIN, ImgBurn), **.nrg** (Nero), **.ccd/.img** (CloneCD) et **.toc** (cdrdao) — un disque de fichiers comme une
  image ISO ; un CD de musique, un CD mixte, un Vidéo CD ou un disque de jeu sur un CD, d'un seul coup (Linux :
  cdrdao ; Windows : CD de musique).
- **« Convertir une image de disque »** : l'image devient un **.iso** que Windows et Linux ouvrent d'un
  double-clic, ou **.bin + .cue** s'il y a de la musique. L'original ne change pas. En ligne de commande :
  `tamga disque image`, `tamga disque convertir`, `tamga disque graver-image`.

### Nouveautés de la 0.1.33

- **« Copier un disque dans une image ISO »** (Linux et Windows) : mettez un CD, DVD ou Blu-ray de données,
  « Copier le disque » — TAMGA en fait un seul fichier .iso au nom du disque (dans Téléchargements), à garder
  ou à regraver plus tard. Un disque gravé d'un coup est copié octet pour octet (un disque qui démarre un
  ordinateur le fait toujours) ; un disque gravé en plusieurs fois garde tous ses fichiers. Les disques du
  commerce protégés contre la copie ne sont pas copiés. En ligne de commande : `tamga disque copier`.

### Nouveautés de la 0.1.32

- **Case « Clôturer le disque »** (cochée de base) pour graver : cochée, plus rien ne pourra être ajouté et le
  disque se lit partout ; décochée, le disque reste ouvert et **on peut y ajouter des fichiers plus tard** —
  TAMGA reconnaît un disque resté ouvert et propose « Ajouter les fichiers à ce disque » (ceux déjà gravés
  restent). En ligne de commande : `--ne-pas-cloturer`, `--ajouter`.

### Nouveautés de la 0.1.31

- **« Effacer un disque réinscriptible (RW) »** (Linux et Windows) : un CD-RW, DVD±RW ou BD-RE est vidé pour
  être gravé à nouveau, seulement après « J'accepte d'effacer… » ; « Effacement complet » pour un disque qui pose
  problème. En ligne de commande : `tamga disque effacer`.

### Nouveautés de la 0.1.30

- **« Graver une image ISO sur un disque »** (Linux et Windows) : on glisse un fichier .iso sur TAMGA (une
  distribution Linux, une sauvegarde…), on met un disque vierge, « Graver » — l'image est gravée telle quelle,
  pour installer ou démarrer un système depuis le disque. En ligne de commande : `tamga disque graver-iso
  <image.iso>`.

### Nouveautés de la 0.1.29

- **« Graver des fichiers sur un CD, DVD ou Blu-ray »** (Linux et Windows) : on ajoute des fichiers et des
  dossiers, TAMGA dit s'ils tiennent, prend le graveur qui a un disque vierge (avec plusieurs graveurs, une liste
  montre chacun et son disque) et grave un disque que tous les ordinateurs savent lire, puis l'éjecte. Un disque
  réinscriptible qui contient des fichiers n'est effacé que si l'on est d'accord. En ligne de commande :
  `tamga disque lecteurs`, `tamga disque graver <fichiers…>`.

### Nouveautés de la 0.1.28

- **Nouvelle famille « Graver et copier »** sur l'accueil, première fonction : **« Faire une image ISO d'un
  dossier »** (Linux et Windows). Un bouton pour choisir le dossier ; TAMGA dit la taille et sur quel disque
  l'image tiendra (CD, DVD, Blu-ray), propose le nom du disque, et fait l'image à côté du dossier. Linux :
  xorriso (installé par TAMGA s'il manque) ; Windows : IMAPI2, qui fait partie de Windows. En ligne de
  commande : `tamga disque iso <dossier>`. Les prochaines versions ajoutent la gravure, l'effacement, la copie
  d'un disque, l'ISO sur clé USB, le CD audio, le DVD vidéo et le VCD.

### Nouveautés de la 0.1.27

- **« Le lancer »** juste après une installation en un clic (un paquet, le dossier d'un programme, un
  programme Java) : le programme s'ouvre depuis son entrée du menu, sans avoir à le chercher. Un programme
  fait pour le terminal le dit en une phrase.

### Nouveautés de la 0.1.26

- **Logiciel installé en un clic** : après le choix d'un logiciel dans « Refaire le fichier d'un logiciel
  installé », une question et **« Faire son fichier d'installation (.deb) »** — refait au format de cet
  ordinateur, à partir de ses fichiers sur le disque (réglages compris), et rangé sans autre question. Les
  autres formats restent dans « En faire un paquet pour un autre système… ».

### Nouveautés de la 0.1.25

- **Accueil plus clair** : les boutons sont rangés en deux familles, chacune avec son titre — « Installer et
  garder à jour » (suivre un logiciel, mettre à jour mes AppImage, plusieurs paquets d'un coup, depuis le code
  source) et « Créer des paquets et des installateurs ».

### Nouveautés de la 0.1.24

- **Plusieurs fichiers glissés d'un coup** (Linux) : TAMGA demande d'abord « Que voulez-vous faire avec ces
  fichiers ? » — **« Les installer sur cet ordinateur »** les installe tous ensemble en un clic (convertis
  d'abord si besoin, un seul mot de passe), ou « Les convertir pour un autre système… » (l'écran de conversion
  par lot d'avant).

### Nouveautés de la 0.1.23

- **« Faire un paquet du dossier d'un programme » simplifié** (un jeu, un logiciel décompressé) : TAMGA dit en
  une phrase ce qui va se passer (« le programme sera rangé dans /opt/…, avec son entrée dans le menu et une
  commande ») et **« L'installer sur cet ordinateur »** fait tout, avec un seul mot de passe. « Modifier les
  informations… » montre le formulaire d'avant ; « En faire un paquet pour un autre système… », l'écran
  complet du paquet.

### Nouveautés de la 0.1.22

- **Assistant « Créer un installateur » simplifié** (programme Java .jar ou Windows .exe) : une seule question
  — « Que voulez-vous faire avec ce programme ? » — ce que TAMGA va créer, en mots simples, et trois boutons :
  **« L'installer sur cet ordinateur »** (programme Java sous Linux : le paquet est fabriqué puis installé, un
  seul mot de passe), « Créer l'installateur », et « Choisir les détails… » (l'assistant complet). Si Java ne
  peut pas être téléchargé, « Utiliser le Java de l'ordinateur » réessaie en un clic.

### Nouveautés de la 0.1.21

- **Signatures** : une AppImage signée par son éditeur affiche « ✓ Signée par l'éditeur » sur l'écran du
  paquet (et l'étiquette « Signée » dans « Mes AppImage ») ; une AppImage modifiée après sa signature affiche
  un avertissement en rouge. Une AppImage signée n'est mise à jour que par une version signée avec la même
  clé. Pour un logiciel suivi sur GitHub, TAMGA lit aussi les fichiers publiés à côté du programme (signature
  `.asc`/`.sig`, listes d'empreintes comme `SHA256SUMS` ou `.DIGEST`), trouve tout seul la clé de l'éditeur et
  vérifie tout avant d'installer.
- Corrigé : un logiciel suivi qui ne publie qu'une AppImage (KeePassXC…) est maintenant installé.

### Nouveautés de la 0.1.20

- **Installer en un clic depuis l'écran du paquet** : après avoir glissé un fichier sur TAMGA, une seule
  question — « Que voulez-vous faire avec ce paquet ? » — avec une phrase qui dit ce qui va se passer, et deux
  boutons : **« L'installer sur cet ordinateur »** (TAMGA le prépare pour votre système si besoin, puis
  l'installe) et « En faire un paquet pour un autre système… » (l'écran complet : formats, détails, options,
  dépendances).

### Nouveautés de la 0.1.19

- **Suivre le code source d'un projet** (GitHub, GitLab, Codeberg) : à chaque nouvelle version publiée,
  TAMGA la télécharge, installe ce qui manque, la fabrique, en fait un paquet et l'installe — **un seul mot
  de passe**. Sur l'écran du code source, « Le refaire à chaque nouvelle version » est coché pour les liens
  de projets ; sur l'écran des logiciels suivis, un projet qui ne publie pas de programme tout prêt pour
  Linux reçoit « Le fabriquer depuis son code source ». Pareil avec `tamga suivre ajouter <lien> --code`.
  Testé sur GitHub dans des machines virtuelles Fedora, openSUSE, Arch et Debian avec nsxiv depuis Codeberg.

### Nouveautés de la 0.1.18

- **Guide de TAMGA** (bouton « Guide » en haut, et lien « Nouveau ? » sous la zone de dépôt) : chaque
  fonction en trois lignes — ce que c'est, à quoi ça sert, comment faire — avec un bouton « Ouvrir » qui
  mène à la bonne page. Les fonctions sont rangées par niveau : **Facile**, **Un peu technique**, **Pour
  connaisseurs**. Sous Windows, le guide montre les fonctions de Windows. En 7 langues.

### Nouveautés de la 0.1.17

- **Mettre à jour mes AppImage** : TAMGA trouve les AppImage de cet ordinateur (dossier d'AppImageLauncher
  et les dossiers qu'il surveille, ~/Applications, Téléchargements, Bureau… et les dossiers que vous
  ajoutez), lit où paraissent leurs nouvelles versions (écrit dans l'AppImage elle-même, ou la page GitHub
  que vous donnez), télécharge la nouvelle version, **la vérifie** et la met **au même endroit et sous le
  même nom** — les raccourcis du menu marchent toujours. L'ancienne version est gardée de côté : « Lancer
  pour essayer », « Supprimer l'ancienne version » (elle part à la **Corbeille**) ou « Revenir à l'ancienne ».
  Un bouton par AppImage, et « Tout mettre à jour » ; une notification prévient des nouvelles versions.
  Pareil avec `tamga appimages`. Testé sur GitHub avec une vraie AppImage (linuxdeploy).

### Nouveautés de la 0.1.16

- **Installer un programme depuis son code source — un lien, un bouton, un mot de passe.** Collez le lien
  d'un projet GitHub, GitLab ou Codeberg, ou d'une archive .tar.gz / .zip (ou choisissez un dossier),
  cliquez sur « Lire » : TAMGA télécharge la dernière version publiée et dit en mots simples ce qu'il a
  reconnu et ce qu'il va faire. Cliquez sur **« Installer »** : TAMGA installe ce qui manque, fabrique le
  programme, en fait un paquet pour votre système et l'installe — **le mot de passe administrateur n'est
  demandé qu'une fois** pour toutes les étapes. Pendant le travail, les étapes s'affichent en mots simples
  et les lignes des commandes sont rangées dans « Détails ». Pareil avec `tamga capture <lien> --install`.
  Testé sur GitHub dans des machines virtuelles Fedora, openSUSE, Arch et Debian : fzf depuis son lien
  GitHub, installé avec une seule session administrateur.

### Nouveautés de la 0.1.15

- **« Logiciels suivis » simple et expliqué** : à quoi ça sert, comment faire en trois étapes, des exemples ;
  **une case** (l'adresse du logiciel) et **un bouton** (« Suivre »), avec « L'installer tout de suite »
  coché. TAMGA regarde d'abord l'adresse : dans un dépôt APT ou RPM, il liste les paquets et choisit celui
  dont le nom est dans ce que vous avez collé (VS Code → code), et il **trouve lui-même la clé de l'éditeur**
  — donnée par la source, ou trouvée sur un serveur de clés grâce à la signature du dépôt, ou sur le site du
  dépôt — et ne la garde **que si elle vérifie la signature du dépôt**. Nom du paquet, nom affiché et clé
  sont dans « Options avancées (facultatif) ». Pareil avec `tamga suivre ajouter <adresse>`. Testé sur GitHub
  avec les dépôts APT et RPM de VS Code donnés par leur seule adresse.

### Nouveautés de la 0.1.14

- **Le texte du système s'affiche en entier** en haut de la fenêtre (« Ce système : Fedora Linux 45
  (Workstation Edition) · famille Fedora — paquets .rpm »), sur deux lignes si la fenêtre est étroite.
- **Mode verbeux : le journal s'affiche dans TAMGA**, dans un panneau en bas de la fenêtre (Copier, Agrandir,
  Fermer) : plus besoin de terminal. C'est le choix par défaut ; un terminal peut toujours être choisi.
- **Les terminaux installés en AppImage sont trouvés** (Hyper, WezTerm, Ghostty, kitty, Alacritty) dans
  ~/Applications — ou le dossier choisi dans AppImageLauncher —, Téléchargements, Bureau, ~/.local/bin… Avec
  Hyper, qui ne sait pas lancer une commande tout seul, TAMGA l'ouvre et copie la commande : collez-la
  (Ctrl+Maj+V) et appuyez sur Entrée. Une commande écrite à la main pour Hyper (« hyper -e {cmd} ») est
  remplacée par Hyper lui-même.

### Nouveautés de la 0.1.13

- **Code source : les outils et bibliothèques qui manquent sont trouvés et installés.** TAMGA lit ce que
  demande le projet (debian/control, .spec, PKGBUILD, CMake, Meson, configure.ac, la documentation) et,
  pendant la fabrication, les messages d'erreur (« No package 'gtk+-3.0' found », « fatal error: SDL.h »,
  « cannot find -lImlib2 », « cmake: command not found »…). Il traduit chaque besoin en paquet de votre
  système et installe tout en une fois, avec **un seul mot de passe administrateur**, puis recommence la
  fabrication. Testé sur GitHub dans des machines virtuelles Fedora, openSUSE, Arch et Debian, en partant
  d'un système sans outils de fabrication, avec des projets d'essai et un vrai projet (nsxiv : Imlib2, X11,
  Xft, libexif).

### Nouveautés de la 0.1.12

- **Code source : TAMGA lit le projet** (« Faire un paquet d'un code source ou d'un .sh », ou
  `tamga capture`) pour savoir comment le fabriquer et l'installer, son nom et sa version. En plus
  d'autotools, CMake, Meson, Makefile et
  Python, il connaît maintenant les programmes **npm**, les applications **Electron**, **Rust** (Cargo),
  **Go**, **Qt** (qmake), **SCons** et **Java** (Gradle, Maven : le .jar est ensuite empaqueté comme tout
  programme Java). Pour un projet qu'il ne connaît pas, il **lit INSTALL, README, BUILDING…** et se sert
  des commandes qui y sont écrites. Il dit quels outils de fabrication manquent, et quels paquets du système
  la documentation demande. Testé sur GitHub avec des petits projets d'essai et de vrais projets (hexyl,
  fzf, cowsay) : fabriqués, empaquetés en .deb, installés et lancés.

### Nouveautés de la 0.1.11

- **Mises à jour par le système** (Logiciels suivis → « Mises à jour par le système », ou
  `tamga suivre systeme <nom>`) : les mises à jour d'un logiciel suivi arrivent maintenant avec celles du
  système — Logithèque, Discover, gestionnaire de mises à jour de Mint, `apt upgrade`, `dnf upgrade`,
  `zypper up`, `pacman -Syu` —, sans passer par TAMGA. Quand le dépôt de l'éditeur est fait pour votre système
  (dépôt APT sur Ubuntu ou Mint, dépôt RPM sur Fedora ou openSUSE) et que sa clé a été importée, TAMGA
  l'ajoute au système avec la clé, comme le ferait l'installation officielle. Sinon (logiciel publié
  seulement en .deb alors que vous êtes sur Fedora, projet GitHub, simple lien…), TAMGA tient un petit dépôt
  local sur l'ordinateur : un service système sans droits d'administrateur vérifie les nouvelles versions,
  les contrôle, les convertit et les y range, et le gestionnaire de mises à jour les voit comme les autres.
  « Annuler » enlève tout ce que TAMGA a ajouté ; le logiciel reste installé. Testé sur de vraies machines
  Fedora, openSUSE, Arch et Debian : un logiciel installé par TAMGA est mis à jour par dnf, zypper, pacman
  et apt quand sa nouvelle version paraît.

### Nouveautés de la 0.1.10

- **TamgaPort — rendre portable n'importe quel programme Windows, sur une clé USB** (TAMGA pour Windows →
  « Rendre un programme portable », ou `tamga port`). TAMGA note l'état de Windows, vous installez le
  programme comme d'habitude, puis TAMGA trouve ce qui a changé — son dossier, ses réglages, ses clés du
  registre — et le range sur la clé avec le menu **TamgaPort.exe**. Sur n'importe quel PC, le menu lance le
  programme : ses réglages viennent de la clé et y retournent à la fermeture, y compris ceux qu'il crée en
  tournant, et le PC retrouve exactement ce qu'il avait avant (ses propres réglages sous les mêmes noms
  aussi). Essayé sous Windows avec un programme qui compte ses lancements (registre et AppData) et avec
  Notepad++. Les programmes qui ont besoin d'un pilote, d'un service Windows ou d'une activation liée au PC
  ne peuvent pas devenir portables. (« TamgaPort » est un nom provisoire.)

### Nouveautés de la 0.1.9

- **Réparer un paquet** (ouvrez un .deb, un .rpm ou un paquet d'Arch, puis choisissez son propre format, ou
  `tamga repair`) : quand un programme ne démarre pas parce que son paquet a oublié une dépendance — par
  exemple le .deb de Freebuff, qui utilise la bibliothèque du son sans la demander —, TAMGA ajoute seulement
  les bibliothèques qui manquent. Le paquet garde son format, ses fichiers et ses scripts, et sa révision
  augmente pour qu'il remplace celui qui est abîmé. Sur Debian, Ubuntu ou Kali, apt dit à TAMGA ce
  qu'apportent déjà les dépendances déclarées.
- **Correction** : sur Ubuntu 24.04, la bibliothèque du son `libasound2` était traduite par le mauvais paquet
  (`liboss4-salsa-asound2` au lieu de `libasound2t64`) en convertissant vers .deb.

### Nouveautés de la 0.1.8

- **Programmes Electron en Snap et en Flatpak, essayés pour de vrai** : VS Code et Freebuff, convertis par
  TAMGA en Flatpak, en Snap fermé et en Snap classique, puis installés sur Ubuntu 24.04 et Fedora : leur
  fenêtre s'ouvre. Le Snap fermé d'un programme Electron reçoit maintenant l'accès « browser-support » dont
  Chromium a besoin. Un Snap classique, comme une AppImage, prend sur le bureau les bibliothèques du son,
  d'OpenGL et de GTK.
- **Correction** : une AppImage ou un Snap classique d'un programme qui utilise NSS (programmes Electron,
  navigateurs) contient maintenant les modules que NSS charge lui-même ; VS Code ne s'arrête plus sur Fedora.

### Nouveautés de la 0.1.7

- **Les paquets .rpm signés sont vérifiés avec la clé de l'éditeur** : quand vous suivez un logiciel dont le
  paquet .rpm est signé mais pas le dépôt (ou que vous suivez par un simple lien ou un projet GitHub), TAMGA
  vérifie la signature écrite dans le paquet lui-même, comme dnf. Un paquet signé avec une autre clé,
  modifié après sa signature, ou pas signé du tout alors que vous avez importé une clé, est refusé. Testé
  avec Google Chrome sur Fedora et openSUSE.

### Nouveautés de la 0.1.6

- **Clés des éditeurs venant de GnuPG** : TAMGA lit maintenant les fichiers de clés que fait GnuPG —
  `pubring.kbx` et les fichiers `.gpg` créés par `gpg --keyring … --import`, et les anciens trousseaux comme
  ceux de `/usr/share/keyrings` — et affiche le nom de l'éditeur à côté de l'empreinte de la clé. Avant, le
  nom pouvait manquer et une signature faite avec une sous-clé pouvait être refusée.
- **« Signé par l'éditeur » dit quelle clé a signé** (survolez l'étiquette), et une ligne d'APT avec
  `signed-by=/chemin/cle.gpg` reprend cette clé si elle est déjà sur l'ordinateur.

### Nouveautés de la 0.1.5

- **`tamga follow --help`** affiche maintenant l'aide de la commande de suivi, en anglais, français ou turc
  comme les autres commandes, et `tamga --help` la liste. En français, l'aide montre les mots français
  (`suivre ajouter`, `--paquet`…) ; les mots anglais (`follow add`, `--package`…) marchent aussi.

### Nouveautés de la 0.1.4

- **Suivre un logiciel** (accueil → « Suivre un logiciel », ou `tamga suivre`) : pour un logiciel que son éditeur
  ne publie que pour certaines distributions (par exemple seulement en .deb), TAMGA suit sa source — dépôt APT
  ou RPM signé, projet GitHub, fichier de mises à jour d'un programme Electron, ou simple lien —, importe la clé
  de l'éditeur, vérifie chaque téléchargement, convertit le logiciel pour cet ordinateur et l'installe. Il
  cherche ensuite les nouvelles versions en arrière-plan (10 minutes après le démarrage, puis toutes les
  12 heures) et vous prévient par une notification, ou les installe si vous le choisissez (Paramètres →
  Logiciels suivis). Testé sur de vraies machines Fedora, openSUSE et Arch avec VS Code (dépôts signés de
  Microsoft) et Freebuff.
- **Snap « fermé »** (dans le bac à sable), sur la base core24 : pareil sur toutes les distributions ; les
  programmes GTK utilisent la plateforme GNOME de Snap. Testé sur Ubuntu, Fedora, Debian, Arch et openSUSE.
- **Sons** : un petit son doux pour chaque action, jamais un son « gagné / perdu » pour un geste ordinaire
  (Paramètres → Sons : activés ou non, volume, écoute de tous les sons).
- **Programmes Electron** (VS Code, Discord, Freebuff…) mieux convertis, et la **base Flatpak suit le programme**
  (GNOME, KDE ou Freedesktop). Correction pour Arch : une bibliothèque absente pouvait être traduite par le
  mauvais paquet. Liste complète dans [CHANGELOG.md](CHANGELOG.md).

### Ce que fait TAMGA

| De ↓ / vers → | .deb | .rpm | Arch | .sh | AppImage | Snap | Flatpak | Slackware | tar | .slp |
|---|:---:|:---:|:---:|:---:|:---:|:---:|:---:|:---:|:---:|:---:|
| **.deb** (Debian, Ubuntu, Mint…) | — | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| **.rpm** (Fedora, RHEL, openSUSE…) | ✅ | — | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| **Arch** (.pkg.tar.zst, .pacman) | ✅ | ✅ | — | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| **.sh** créé par TAMGA | ✅ | ✅ | ✅ | — | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| **AppImage** (type 2) | ✅ | ✅ | ✅ | ✅ | — | ✅ | ✅ | ✅ | ✅ | ✅ |
| **Snap** (.snap) | ✅ | ✅ | ✅ | ✅ | ✅ | — | ✅ | ✅ | ✅ | ✅ |
| **Flatpak** (.flatpak) — avec le programme flatpak | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | — | ✅ | ✅ | ✅ |
| **Slackware** (.txz, .tgz, .tbz, .tlz) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | — | ✅ | ✅ |
| **archives tar** (.tar, .tar.gz, .tar.xz, .tar.bz2, .tar.zst, .tar.lz, .tar.lzma, .tar.Z, .tar.lz4) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | — | ✅ |
| **Stampede** (.slp) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | — |
| **Solaris** (.pkg, .pkg.gz) — lecture seule | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |

- **Installation directe**, comme AlienGUI : après la conversion, le bouton **Installer** installe le
  paquet avec le gestionnaire du système (apt, dnf, zypper, pacman, upgradepkg de Slackware) en
  demandant le mot de passe administrateur.
- **Conversion fidèle** : droits, propriétaires, liens symboliques et fichiers de configuration sont conservés.
- **Dépendances traduites** pour la distribution cible : TAMGA lit les bibliothèques réellement
  utilisées par les programmes (analyse ELF) et les interpréteurs dont ses scripts ont besoin
  (Python, Perl, Ruby, Node…), interroge le système local (paquet installé ? disponible dans les
  dépôts ?), puis ses tables de correspondance, et en option Repology.
- **Installateur .sh autonome** : vérifie l'architecture, la glibc et les bibliothèques, propose la
  commande d'installation adaptée (apt, dnf, zypper, pacman), garde une sauvegarde des fichiers
  remplacés et fournit un désinstallateur.
- **Scripts d'installation** d'origine adaptés au format cible (option avancée, désactivée par défaut).
- **Moteur 100 % Rust** : aucun besoin de dpkg, rpmbuild ou makepkg pour convertir.
- **Bibliothèques manquantes fournies automatiquement** : quand une bibliothèque utilisée par les
  programmes n'existe pas sur la distribution cible (par exemple ICU 70 sur Fedora), TAMGA la télécharge
  en HTTPS dans les dépôts officiels de la distribution d'origine du paquet (Debian, Ubuntu, Fedora,
  AlmaLinux/EPEL, openSUSE, Arch), vérifie son empreinte SHA-256 et la range dans `/usr/lib/tamga/<paquet>` ;
  les programmes du paquet la trouvent, le reste du système n'est pas touché. Testé en vrai : un .deb
  d'Ubuntu 22.04 sur Fedora, un paquet Arch sur Fedora, un .rpm d'AlmaLinux 9 sur Ubuntu 24.04.
- **Plusieurs paquets d'un coup** : choisissez ou déposez plusieurs fichiers, tous sont convertis vers le même format.
- **Galerie des machines** : la machine à laquelle le paquet est destiné (Raspberry Pi, cartes ARM, RISC-V,
  serveurs…) se choisit sur son dessin, en 64 ou 32 bits ; TAMGA montre les machines qui conviennent aux
  programmes du paquet, et le nom du fichier suit (`_arm64.deb`, `.aarch64.rpm`, `-aarch64.pkg.tar.zst`…).
- **Logiciels installés** (écran d'accueil) : la liste des logiciels installés sur l'ordinateur (dpkg, rpm,
  pacman, et ceux installés par un .sh de TAMGA) ; TAMGA refait le fichier d'installation de celui que vous
  choisissez à partir de ses fichiers sur le disque, dans son format ou un autre, sans rien toucher à
  l'ordinateur (`tamga repack`). Sous Windows, la liste « Applications » : un setup.exe ou une version portable
  est fait à partir du dossier du programme.
- **Installer plusieurs paquets** : un dossier (sous-dossiers compris), des fichiers ou une archive .tar.gz /
  .zip ; les paquets sont convertis au format du système si besoin, puis installés ensemble par une seule
  commande d'apt, dnf, zypper ou pacman, qui s'occupe de leur ordre (`tamga install`).
- **Dossier d'un programme → paquet** : un programme rangé dans un dossier reçoit un paquet qui le met dans
  /opt, avec une commande dans /usr/bin et son entrée de menu avec son icône (trouvée dans le dossier, ou faite
  avec ses initiales) (`tamga folder`).
- **Installation capturée** (comme checkinstall), pour un code source (configure, CMake, Meson, Makefile,
  Python) ou un script d'installation (.sh) : TAMGA le prépare, puis lance l'installation en administrateur
  dans une copie du système mise à l'écart (overlayfs). Rien n'est installé pour de vrai : TAMGA garde les
  fichiers nouveaux et en fait un vrai paquet, qui s'installe et se désinstalle proprement (`tamga capture`).
- **AppImage** : une AppImage est lue sans être lancée et devient un .deb, un .rpm, un paquet Arch… ; tout
  paquet peut devenir une AppImage, avec les bibliothèques dont il a besoin et le runtime officiel d'AppImage.
- **Snap et Flatpak** : tout paquet peut devenir un **Snap** (écrit par TAMGA lui-même), « classique » (le
  programme voit tout le système, comme une AppImage ; `sudo snap install --dangerous --classic ./fichier.snap`)
  ou **fermé** (dans le bac à sable, sur la base core24, pareil partout ; les programmes GTK utilisent la
  plateforme GNOME de Snap ; `sudo snap install --dangerous ./fichier.snap`), ou un **Flatpak** (sur la base de
  Flathub qui convient au programme : GNOME, KDE ou Freedesktop ; `flatpak install --user ./fichier.flatpak` ; il
  faut le programme flatpak). Les bibliothèques qui pourraient manquer ailleurs sont ajoutées. Les Snaps (même
  ceux du Snap Store) et les Flatpaks sont aussi relus.
- **Suivre un logiciel** : pour un logiciel publié seulement pour certaines distributions, TAMGA suit la source
  de l'éditeur (dépôt APT ou RPM signé, GitHub, fichier de mises à jour d'Electron, simple lien), vérifie chaque
  téléchargement avec la clé de l'éditeur ou l'empreinte publiée, le convertit, l'installe et vous prévient des
  nouvelles versions — ou le confie au gestionnaire de mises à jour du système, pour que ses mises à jour
  arrivent avec celles du système. Vous collez seulement l'adresse du logiciel : TAMGA trouve lui-même le
  paquet et la clé de l'éditeur.
- **Vérification du paquet** : TAMGA rouvre le paquet créé, puis le fait contrôler par l'outil officiel
  de la distribution (lintian, rpmlint, namcap) et explique le résultat en mots simples.
- **Dossier de construction** : au lieu d'un paquet fini, un dossier (fichiers + fiche d'informations)
  à retoucher à la main, puis à rouvrir dans TAMGA pour fabriquer le paquet.
- **Les autres options d'Alien** : corriger les droits des fichiers, choisir l'architecture, augmenter la révision de 1.
- **Paramètres** (bouton **⚙ Paramètres** en haut, ou **Ctrl+,**) : langue, thème sombre ou clair, taille de
  l'interface, mots en runes, dossier d'enregistrement, mises à jour, mode verbeux. Ils sont gardés dans un vrai
  fichier (`~/.config/tamga/settings.json`, `%APPDATA%\tamga\settings.json` sous Windows) qui reste après une mise à jour.
- **Mode verbeux** (Paramètres) : tout ce que fait TAMGA s'affiche en direct, **dans TAMGA** (un panneau en
  bas de la fenêtre, sans terminal) ou dans le terminal de votre choix (la liste complète des terminaux connus
  est proposée, Hyper compris, aussi en AppImage ; sous Windows : PowerShell, Windows Terminal ou Hyper), et
  s'enregistre dans `~/.cache/tamga/journal.log`.
- **Programmes Java (.jar)** : un .jar devient un vrai paquet Linux — commande dans `/usr/bin`, entrée de
  menu et icônes pour les programmes à fenêtres, Java déclaré en dépendance avec le bon nom pour chaque
  distribution. Option **Inclure Java** : TAMGA ajoute Java (Eclipse Temurin, téléchargé depuis adoptium.net
  et vérifié par SHA-256) dans le paquet, et le programme marche même là où Java n'est pas installé.
- **Assistant « Créer un installateur »** pour les débutants : déposez un .jar, vérifiez les informations
  trouvées par TAMGA (nom, version, éditeur, catégorie du menu, icône), cochez les fichiers voulus (.deb,
  .rpm, .rpm openSUSE, Arch, .sh) et TAMGA les fabrique tous d'un coup. Pas d'icône dans le .jar ? Choisissez
  une image (.png, .jpg, .ico…) ou laissez TAMGA en créer une avec les initiales du programme ; toutes les
  tailles nécessaires sont fabriquées. En mode texte : `tamga installer programme.jar --for deb,rpm,arch,sh --with-java`.
- **Installateurs Windows** (`setup.exe`) **et versions portables** (un seul .exe qui se lance sans rien
  installer), pour un programme Java (le Java pour Windows est toujours inclus) ou un **programme Windows**
  (un .exe, ou tout son dossier quand il a besoin des .dll posées à côté — nom, version, éditeur et icône sont
  lus dans le .exe). L'installateur parle 7 langues (choisie au démarrage), affiche la licence s'il y en a une,
  propose une installation **standard** ou **personnalisée** (dossier, pour moi ou pour tous les utilisateurs,
  composants, raccourcis Bureau et menu Démarrer, types de fichiers), apparaît dans les « Applications » de
  Windows et a son désinstallateur. Installation sans fenêtre pour les services informatiques :
  `setup.exe /S [/D=dossier] [/LANG=fr] [/ALLUSERS] [/NODESKTOP]`. En mode texte : `tamga windows programme.exe`
  ou `tamga installer programme.jar --for win-setup,win-portable`.
- **TamgaPort : n'importe quel programme Windows sur une clé USB**, avec ses réglages : TAMGA capture son
  installation, et le menu TamgaPort.exe de la clé le lance sur n'importe quel PC en laissant le PC propre
  (`tamga port start`, installez le programme, puis `tamga port finish --out E:\`).
- **Récupérer le programme Java** : quand un paquet ou un installateur contient un programme écrit en Java,
  TAMGA retrouve son .jar principal, sa classe de démarrage et les autres .jar dont il a besoin, et les réunit
  en **un seul .jar** qui se lance partout où Java est installé (`tamga jar paquet.deb`). Seul un programme
  écrit en Java peut devenir un .jar.
- **Installateurs Java d'autres éditeurs** (fichiers `.sh` et installateurs `.jar` de nombreux programmes Java) :
  leur contenu ne s'obtient qu'en les lançant. TAMGA ne le fait **qu'avec votre accord** (Paramètres : me demander à chaque fois — par
  défaut —, toujours autoriser, ou jamais), sans fenêtre, dans un dossier temporaire, sans droits
  administrateur et, si **bubblewrap** est installé, enfermé (système en lecture seule, sans Internet, sans
  accès à vos fichiers).
- **Mode texte** : `tamga convert paquet.deb --to rpm [--install]` (voir `tamga help` et le [guide de la ligne de commande](docs/CLI.md#tamga-en-ligne-de-commande)).
- **Mise à jour toute seule** : TAMGA cherche une nouvelle version sur sa page Releases de GitHub et
  l'installe (Paramètres → **Mises à jour** ; dans un terminal, `tamga update`).
- **Votre langue** : Paramètres → langue (Français, English, Türkçe, Español, Italiano, Português, العربية).
- **Runes turciques** : pendant le travail, un anneau de runes de l'Orkhon tourne autour du sceau.
  Chaque travail commence par un **saut dans l'hyperespace** (les runes jaillissent du sceau à la vitesse
  de la lumière), puis une **pluie de runes** où vos mots passent en or, dans le sens de lecture.
  **Paramètres → Runes** : ajoutez autant de mots que vous voulez (transcrits en runes pendant que vous écrivez,
  chaque voyelle est écrite, lecture de droite à gauche), choisissez pour chaque mot s'il apparaît dans
  l'**anneau**, dans la **pluie** ou dans les deux, revenez aux mots par défaut (TÜRK, ALLAH, TÜRKİYE,
  MOHAMED S.A.V., İSLAM) et regardez l'aperçu du voyage.
  Il se désactive, et rien ne bouge si le système demande moins d'animations.

### Captures d'écran

| | | |
|---|---|---|
| <img src="docs/screenshots/home.jpg" alt="Accueil"> Accueil | <img src="docs/screenshots/package.jpg" alt="Paquet"> Paquet et format voulu | <img src="docs/screenshots/dependencies.jpg" alt="Dépendances"> Dépendances |
| <img src="docs/screenshots/result.jpg" alt="Résultat"> Résultat | <img src="docs/screenshots/assistant-java.jpg" alt="Java"> Installateurs d'un programme Java | <img src="docs/screenshots/assistant-windows.jpg" alt="Programme Windows"> Installateurs d'un programme Windows |
| <img src="docs/screenshots/rune-voyage-jump.jpg" alt="Saut"> Saut dans l'hyperespace | <img src="docs/screenshots/rune-voyage-rain.jpg" alt="Pluie"> Pluie de runes | <img src="docs/screenshots/runes-words.jpg" alt="Vos mots"> Vos mots en runes (Paramètres) |
| <img src="docs/screenshots/settings.jpg" alt="Paramètres"> Paramètres | <img src="docs/screenshots/settings-light.jpg" alt="Thème clair"> Thème clair | |
| <img src="docs/screenshots/machines.jpg" alt="Machines"> Choisir la machine | <img src="docs/screenshots/installed.jpg" alt="Logiciels installés"> Logiciel installé → fichier d'installation | <img src="docs/screenshots/multi-install.jpg" alt="Plusieurs paquets"> Plusieurs paquets d'un coup |
| <img src="docs/screenshots/program-folder.jpg" alt="Dossier d'un programme"> Paquet du dossier d'un programme | <img src="docs/screenshots/capture.jpg" alt="Installation capturée"> Installation capturée | <img src="docs/screenshots/follow.jpg" alt="Logiciels suivis"> Logiciels suivis |
| <img src="docs/screenshots/windows-home.jpg" alt="Windows"> TAMGA pour Windows | <img src="docs/screenshots/windows-setup-type.jpg" alt="Installation"> Un setup.exe fait par TAMGA | <img src="docs/screenshots/windows-setup-license-ar.jpg" alt="Arabe"> …en 7 langues (arabe, de droite à gauche) |

### Installer TAMGA

**En une ligne** (toutes les distributions, x86_64 et ARM) : le script choisit le bon fichier pour votre
système (.deb, .rpm ou .sh), vérifie son empreinte SHA-256 et l'installe avec votre gestionnaire de paquets.

```bash
curl -fsSL https://raw.githubusercontent.com/davidharputoglu/tamga/main/install.sh | bash
```

Options : `… | bash -s -- --appimage` (AppImage dans votre dossier personnel, sans droits administrateur),
`--uninstall` (désinstaller), `--yes` (sans question). Ou téléchargez vous-même un fichier sur la page
[**Releases**](https://github.com/davidharputoglu/tamga/releases) du dépôt :

| Fichier | Pour | Commande |
|---|---|---|
| `TAMGA-0.1.49-1.x86_64.rpm` | Fedora, RHEL, openSUSE | `sudo dnf install ./TAMGA-0.1.49-1.x86_64.rpm` |
| `TAMGA_0.1.49_amd64.deb` | Debian, Ubuntu, Mint | `sudo apt install ./TAMGA_0.1.49_amd64.deb` |
| `TAMGA_0.1.49_amd64.AppImage` | toutes distributions | `chmod +x TAMGA_0.1.49_amd64.AppImage && ./TAMGA_0.1.49_amd64.AppImage` |
| `tamga-0.1.49-x86_64.sh` | toutes distributions | `sh tamga-0.1.49-x86_64.sh` |
| `tamga-0.1.49-source.tar.gz` | code source | voir « Compiler TAMGA » ci-dessous |

**Processeurs ARM** (Raspberry Pi, ordinateurs ARM) — les mêmes fichiers existent pour :
- **aarch64 / arm64** (64 bits) : `TAMGA_0.1.49_arm64.deb`, `TAMGA-0.1.49-1.aarch64.rpm`, `TAMGA_0.1.49_aarch64.AppImage`, `tamga-0.1.49-aarch64.sh`
- **armhf** (32 bits) : `TAMGA_0.1.49_armhf.deb`, `TAMGA-0.1.49-1.armhfp.rpm`, `tamga-0.1.49-armhf.sh` (pas d'AppImage)

Les versions publiées sur GitHub demandent une glibc 2.35 ou plus récente
(Debian 12, Ubuntu 22.04, Linux Mint 21, Raspberry Pi OS 12, Fedora 36+, openSUSE, Arch…).

**TAMGA pour Windows** (Windows 10 et 11, 64 bits) fabrique des installateurs Windows : déposez un .exe,
un .jar ou le dossier d'un programme, et obtenez son `setup.exe` et sa version portable. Il convertit aussi les
paquets Linux (.deb, .rpm, Arch, AppImage, Snap…) pour les installer sur un ordinateur Linux : un avertissement
explique ce qui ne peut se faire que là-bas (installer le paquet, le dossier de construction, Flatpak…).

| Fichier | Ce que c'est |
|---|---|
| `tamga-0.1.49-windows-x64-setup.exe` | installe TAMGA (pour vous, ou pour tous les utilisateurs) |
| `tamga-0.1.49-windows-x64-portable.exe` | lance TAMGA sans l'installer (clé USB…) |

Tous deux sont fabriqués par TAMGA lui-même. Ils ne sont pas encore signés : Windows peut afficher « Windows a
protégé votre ordinateur » — cliquez sur **Informations complémentaires** puis **Exécuter quand même**. TAMGA
utilise Microsoft Edge WebView2, inclus dans Windows 11 et dans Windows 10 à jour.

**Mises à jour** : au démarrage (puis toutes les 12 heures), TAMGA lit `latest.json` sur la page Releases.
Quand une construction plus récente est publiée, il télécharge le fichier qui correspond à sa façon d'être
installé, vérifie son empreinte SHA-256 et l'installe — sans aucune fenêtre pour l'AppImage et sous Windows
(installé pour vous, ou version portable). Une installation .deb, .rpm ou .sh, ou une installation Windows
pour tous les utilisateurs, demande les droits d'administrateur : TAMGA affiche alors un bouton **Installer la
mise à jour**. La nouvelle version démarre au lancement suivant (ou **Redémarrer maintenant**). Pour arrêter
ou chercher tout de suite : Paramètres → **Mises à jour**. Les versions installées avant cette fonction se
mettent à jour une fois à la main.

### En cas de problème

- **Fenêtre vide sous Linux** (carte NVIDIA, Wayland, machine virtuelle) : TAMGA coupe déjà l'accélération
  graphique qui en est la cause. Si la fenêtre reste vide, lancez-le avec
  `WEBKIT_DISABLE_COMPOSITING_MODE=1 tamga` et décrivez votre ordinateur dans une « issue ».
- **« Windows a protégé votre ordinateur »** : les fichiers ne sont pas encore signés —
  **Informations complémentaires** → **Exécuter quand même**.
- **Voir tout ce que fait TAMGA** : Paramètres → **Mode verbeux** (le journal s'affiche en bas de TAMGA, ou
  dans un terminal) ; en mode texte, `tamga convert … --verbose`. Avec **Hyper**, qui ne sait pas lancer une
  commande envoyée par un autre programme, TAMGA l'ouvre et copie la commande : collez-la (Ctrl+Maj+V) et
  appuyez sur Entrée.
- **Paramètres** : ils sont dans `~/.config/tamga/settings.json` (Windows : `%APPDATA%\tamga\settings.json`) ;
  Paramètres → **Avancé** montre le fichier et peut tout **réinitialiser**.

### Mode texte

| Commande | Ce qu'elle fait |
|---|---|
| `tamga analyze paquet.deb` | décrit un paquet (`--json` pour les scripts) |
| `tamga deps paquet.deb --to rpm` | dépendances traduites pour la cible |
| `tamga convert paquet.deb --to rpm` | convertit (`--install` pour installer aussitôt, plusieurs fichiers d'un coup) |
| `tamga installer programme.jar --for deb,rpm,win-setup` | tous les installateurs d'un programme Java |
| `tamga windows programme.exe` | `setup.exe` et version portable d'un programme Windows |
| `tamga jar paquet.deb` | récupère le programme Java d'un paquet en un seul .jar |
| `tamga install dossier/` | installe plusieurs paquets d'un coup (un dossier, des fichiers ou une archive .tar.gz / .zip) |
| `tamga installed` | liste les logiciels installés sur cet ordinateur |
| `tamga repack gimp` | refait le fichier d'installation d'un logiciel installé |
| `tamga folder ~/Jeux/MonJeu` | fait un paquet du dossier d'un programme |
| `tamga capture ~/src/programme-1.0` | installation capturée (code source ou script .sh), comme checkinstall |
| `tamga update` | cherche une nouvelle version de TAMGA et l'installe (`--check` : seulement chercher) |
| `tamga help capture` | explique une commande, avec ses options et des exemples |

Toutes les commandes, options et exemples sont expliqués dans le **[guide de la ligne de commande](docs/CLI.md#tamga-en-ligne-de-commande)**
(anglais, français, turc), affiché aussi par `man tamga` une fois TAMGA installée.

### Comment ces fichiers sont construits

GitHub les fabrique automatiquement (fichier `.github/workflows/installateurs.yml`) :

1. onglet **Actions** → **Installateurs TAMGA** → bouton **Run workflow** ;
2. ou en poussant une étiquette de version : `git tag v0.1.49 && git push origin v0.1.49`.

Quelques minutes plus tard, une nouvelle Release apparaît avec, pour x86_64, aarch64 et armhf, le .deb, le .rpm, l'AppImage,
le .sh (fabriqué par TAMGA lui-même à partir du .deb), le `setup.exe` et la version portable pour Windows
(compilés sous Windows, puis empaquetés par TAMGA lui-même), l'archive du code source et
le fichier `SHA256SUMS.txt`. Les mêmes fichiers peuvent être produits sur votre machine
avec `npm run build` (voir ci-dessous).

### Compiler TAMGA

**Fedora**
```bash
sudo dnf install webkit2gtk4.1-devel openssl-devel curl wget file \
    libappindicator-gtk3-devel librsvg2-devel libxdo-devel nodejs npm
sudo dnf group install development-tools
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

**Debian / Ubuntu**
```bash
sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file \
    libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev nodejs npm
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

**Puis, dans le dossier du projet**
```bash
npm install          # installe l'outil Tauri
npm run dev          # lance TAMGA en mode développement
npm run build        # fabrique les installateurs dans src-tauri/target/release/bundle/
```

Tests du moteur : `cd core && cargo test`.

**Installateurs Windows depuis Linux** : TAMGA inclut le lanceur Windows (`winstub/`) s'il est compilé avant :
```bash
rustup target add x86_64-pc-windows-gnu && sudo dnf install mingw64-gcc   # ou : sudo apt install gcc-mingw-w64-x86-64
(cd winstub && cargo build --release --target x86_64-pc-windows-gnu)
```

**TAMGA pour Windows** : sous Windows, avec Rust, Node.js et les outils de compilation de Visual Studio :
`powershell -ExecutionPolicy Bypass -File tools\build-windows.ps1` → `dist\tamga-0.1.49-windows-x64-setup.exe` et `…-portable.exe`.

### Organisation du code

```
core/          moteur de conversion (Rust, sans interface) + outil tamga-cli
  src/deb.rs, rpm.rs, pacman.rs, shell.rs,
  slack.rs, slp.rs, svr4.rs                 lecture/écriture de chaque format
  src/install.rs                            installation directe
  src/update.rs                             mise à jour de TAMGA (GitHub Releases, latest.json)
  src/prefs.rs                              fichier des paramètres (settings.json)
  src/terminal.rs                           terminaux du mode verbeux (Hyper compris)
  src/appimages.rs                          AppImage de cet ordinateur (dossier d'AppImageLauncher, ~/Applications…)
  src/appimageupdate.rs                     mise à jour des AppImage (zsync, GitHub), ancienne version gardée, Corbeille
  src/deps.rs, mapping.rs, distro.rs        traduction des dépendances
  src/java.rs, winprog.rs, winpack.rs       programmes Java, programmes Windows, setup.exe / portable
  src/appimage.rs                           lecture et création des AppImage
  src/snap.rs, flatpak.rs                   lecture et création des Snaps et des Flatpaks
  src/installed.rs, winapps.rs              logiciels installés (Linux, Windows) → fichier d'installation
  src/multi.rs                              plusieurs paquets installés d'un coup
  src/capture.rs, recipe.rs, builddeps.rs   dossier d'un programme → paquet, installation capturée, recettes,
                                            outils et bibliothèques de fabrication manquants
  src/sourcefetch.rs                        code source depuis un lien (GitHub, GitLab, Codeberg, archive, git)
  src/rootsession.rs                        session administrateur : un seul mot de passe pour toutes les étapes
  src/launch.rs                             « Le lancer » : programme qui vient d'être installé, depuis son entrée du menu
  src/disc.rs                               graver et copier : images ISO, disques de données, graveurs (xorriso sous Linux, IMAPI2 sous Windows)
  src/usb.rs                                une image sur une clé USB (vérifiée, écrite, relue)
  src/audiocd.rs                            CD audio : musique convertie par ffmpeg, pauses, CD-TEXT
  src/cover.rs                              pochettes : PDF à la vraie taille, traits de coupe et de pliage
  src/dvdvideo.rs                           DVD vidéo : ffmpeg, dvdauthor, image UDF, remplir le disque
  src/vcd.rs                                VCD, SVCD, CVD : ffmpeg, vcdimager, image CUE/BIN, remplir le CD
  src/videofile.rs                          fichiers DivX, MKV, MP4 sur un disque ; RPM Fusion / Packman pour ffmpeg
  src/discimg.rs                            images des autres programmes : .cue/.bin, .nrg, .ccd, .toc (lire, convertir, cdrdao)
  src/discimg/                              .mds/.mdf, .mdx, .cdi, .chd, .isz, .ecm, .daa/.gbi, .uif, .c2d, .cif, .b6t, .cso, .gz/.xz
  src/port.rs                               TamgaPort : capture d'une installation Windows → clé USB
  src/follow.rs, sysrepo.rs                 logiciels suivis ; mises à jour par le système (dépôt local)
  src/cli.rs, clihelp.rs                    ligne de commande, aide de chaque commande (tools/cli_docs.py)
sfx/           format des installateurs Windows (commun au moteur et au lanceur)
winstub/       lanceur Windows : assistant d'installation, désinstallateur, version portable, menu TamgaPort (Win32)
src-tauri/     application de bureau (pont entre l'interface et le moteur)
src/           interface (HTML, CSS, JavaScript) et traductions (locales/)
  src/runes.js, voyage.js                   runes de l'Orkhon, voyage en runes (saut, pluie de runes)
  src/machines.js                           galerie des machines (dessins faits par le code)
install.sh     installation en une ligne pour Linux
docs/          captures d'écran ; CLI.md et man/ : guide de la ligne de commande et pages de manuel (tools/cli_docs.py)
assets/        logo d'origine
```

### Licence

MIT — voir [LICENSE](LICENSE) · Avertissement : [DISCLAIMER.md](DISCLAIMER.md) ·
Confidentialité : [PRIVACY.md](PRIVACY.md).
Les runes utilisent la police Noto Sans Old Turkic, sous
[licence SIL Open Font 1.1](src/assets/fonts/OFL-NotoSansOldTurkic.txt).

---

<a id="turkce"></a>

## 🇹🇷 Türkçe

Alien gibi ama grafik arayüzlü akıllı Linux paket dönüştürücü:
**.deb ↔ .rpm ↔ Arch ↔ .sh ↔ AppImage ↔ Snap ↔ Flatpak ↔ Slackware ↔ tar ↔ .slp** (+ girdi olarak Solaris .pkg), her dağıtım için
bağımlılık çevirisiyle.

### 0.1.49 sürümündeki yenilikler

- **Video DVD'sinde diller ve altyazılar** (Linux): videoların tüm ses parçaları korunur ve dile göre sıralanır
  (Fransızca, İngilizce…); videoların içindeki ya da yanlarındaki .srt, .ass, .ssa, .vtt dosyalarındaki altyazılar
  kendiliğinden alınır, « + Altyazı » başkalarını ekler. Altyazıların boyutu ve rengi, baştan gösterilip
  gösterilmeyeceği. Menüde kumandayla seçmek için bir **« Diller » sayfası** (ses ve altyazı) olur.

### 0.1.48 sürümündeki yenilikler

- **Diskte video dosyaları** (Linux ve Windows): « Video diski yap » artık « DivX » DVD oynatıcıları için **DivX
  (AVI)**, televizyonlar, konsollar ve bilgisayarlar için **MKV (H.264)**, **MKV (HEVC)** ve **MP4 (H.264)** de yapar
  ve bunları bir veri diskine (CD, DVD ya da Blu-ray) yazar. TAMGA her videonun görüntü boyutunu ve kalitesini
  kendisi seçer (asla büyütülmez); **« Tüm diski doldur »** diskin tüm yerini kullanır. « Videoları bir klasöre
  kaydet… » USB bellek içindir.
- **Kodlayıcılar kendiliğinden kurulur**: ffmpeg'inde H.264 ve HEVC olmayan Fedora ve openSUSE'de TAMGA, RPM Fusion
  ya da Packman'ı eklemeden önce **bir kez** sorar (« Kur » düğmesi), sonra bunu kendisi yapar.
  Komut satırı: `tamga disc divx | mkv | hevc | mp4`.

### 0.1.47 sürümündeki yenilikler

- **VCD, SVCD ve CVD** (Linux): video DVD ekranı « Video diski yap (DVD, VCD, SVCD, CVD) » olur ve bir « Disk türü »
  seçimi gelir. Videolarınız salon oynatıcılarının (DVD oynatıcılarının da) okuduğu bir CD'ye gider: **VCD**
  (yaklaşık 80 dakika, video kaset kalitesi), **SVCD** (daha güzel görüntü, yaklaşık 35-60 dakika) ya da **CVD**
  (ikisinin arası). **« Tüm diski doldur »** SVCD ve CVD için de çalışır; VCD için gri olur ve ekran nedenini söyler
  (standardı sabit bir kalite koyar). Tek seferde yazın ya da **CUE/BIN kalıbını kaydedin**. ffmpeg, vcdimager ve
  cdrdao eksikse kurulur. Komut satırı: `tamga disc vcd | svcd | cvd`.

### 0.1.46 sürümündeki yenilikler

- **Video DVD menüsü** (Linux), satılan DVD'ler gibi: DVD başlığıyla bir ana sayfada açılır: « Tümünü oynat »,
  « Videolar » (her videonun resmi) ve « Bölümler » (her bölümün resmi), « Önceki », « Sonraki » ve « Menü » ile
  birden çok sayfa; kumandanın oklarıyla seçilir, seçilen düğme yanar. Hazır renkler, düz, geçişli ya da kendi
  resminizle arka plan, yazı tipleri, yazı ve seçili düğme renkleri, döngüde çalan **arka plan müziği**, her
  sayfanın önizlemesi. Film bitince DVD menüye döner.
- Windows: USB belleğe yazma, reddedilen bir yazmayı ya da okumayı birkaç kez yeniden dener (Rufus gibi).

### 0.1.45 sürümündeki yenilikler

- **Bir kapağı içe aktarıp doğru boyutta yeniden yapın**: « Kapak yap » içinde « Kapak içe aktar… » bir resmi (JPG,
  PNG, WebP, BMP, GIF, TIFF, ICO) ya da bir PDF'nin ilk sayfasını (Linux) okur. TAMGA ne olduğunu biçiminden tanır
  (CD ön yüzü, yuvarlak etiket, açık kitapçık, sırtlarıyla CD arkası, tam DVD ya da Blu-ray kapağı, yalnızca DVD ya
  da Blu-ray ön yüzü veya sade resim; « Bu… » menüsü düzeltir) ve her parçayı **panel panel** yeniden yapar: bir DVD
  kapağı Blu-ray kapağı olur (ön yüz ön yüze, sırt sırta, arka arkaya), bir CD ön yüzü, bir disk etiketi… Diğer
  uyarlama biçimleri: doldur, hepsini göster, uzat. TAMGA'nın yazıları üstüne konabilir (varsayılan olarak hayır).
- **« Bu parça resim ya da PDF olarak… »**: gösterilen parça PNG, JPG, WebP, BMP, TIFF ya da gerçek boyutta PDF olarak
  kaydedilir (PNG, WebP ve TIFF'te saydamlık korunur).

### 0.1.44 sürümündeki yenilikler

- **« Video DVD'si yap (ev oynatıcısı) »** (Linux): her türden video (MP4, MKV, AVI, MOV, telefon videoları…)
  televizyon için gerçek bir DVD olur. PAL ya da NTSC, bölümler (her videonun başında ve her 5 dakikada bir, ya da
  istediğiniz gibi), gerekirse siyah bantlar (görüntü asla kesilmez ya da bozulmaz), sessiz videoya sessizlik
  eklenir. TAMGA görüntü boyutunu ve kaliteyi kendisi seçer; **« Tüm diski doldur »** (varsayılan olarak işaretli,
  DeVeDe gibi) DVD'nin tüm yerini bir DVD'nin izin verdiği en yüksek kaliteye kadar kullanır. Yazın (0.1.41
  seçenekleriyle) ya da **ISO kalıbını kaydedin**. ffmpeg, dvdauthor ve genisoimage eksikse kurulur. Windows'ta
  ekran bunun şimdilik yalnızca Linux'ta olduğunu söyler. Komut satırı: `tamga disc dvd-video`.

### 0.1.43 sürümündeki yenilikler

- **« Kapak yap (CD, DVD, Blu-ray) »**, renkli, Nero CoverDesigner gibi: CD kitapçığı (12 × 12 cm), iki sırtıyla
  CD kutusunun arkası, diskin yuvarlak etiketi ve bir DVD ya da Blu-ray kutusunun kapağı. Hazır renk temaları, düz
  ya da iki renkli geçişli (beş yön) arka plan veya kendi resminiz, yazı renkleri, beş yazı tipi, bir fotoğraf;
  başlık, sanatçı ve fotoğraf önizlemede sürüklenerek taşınır; parça listesi ses CD'sinden (ya da yazılacak
  dosyalardan) kendiliğinden dolar. A4 sayfalarda kesme ve katlama çizgileriyle **gerçek boyutta PDF** olarak
  (%100 yazdırın), etiket ise diskin üzerine yazdıran yazıcılar için **PNG resmi** olarak kaydedilir.

### 0.1.42 sürümündeki yenilikler

- **« Ses CD'si yap (müzik) »** (Linux ve Windows): her türden müzik (MP3, FLAC, WAV, OGG, Opus, AAC/M4A, ALAC,
  WMA, AIFF, APE…) ya da videoların sesi her yerde çalan bir ses CD'si olur (müzik seti, araba). Parça ya da bütün
  bir klasör ekleyin (ya da TAMGA'nın üzerine bırakın), ↑ ↓ ile sıralayın, parçalar arası **duraklamayı** seçin
  (0 ile 10 sn arası, varsayılan 2 sn); **adlar** dosyalardan alınıp CD'ye yazılır (CD-TEXT, Linux); çubuk CD'de
  kullanılan ve kalan **dakikaları** gösterir. TAMGA her şeyi ffmpeg ile kendisi dönüştürür (eksikse kurulur;
  Windows: winget ile). Kopyalamaya karşı korumalı (DRM) parçalar açıkça reddedilir. Komut satırı:
  `tamga disc audio-cd`.

### 0.1.41 sürümündeki yenilikler

- **Nero'daki gibi yazma seçenekleri**, tüm diskler için (dosyalar ya da kalıp): yazıcının takılı diskle kabul
  ettiği tüm **hızlar** (ya da « en hızlı »), lazer kapalıyken **önce bir deneme** (hiçbir şey yazılmaz, sonra
  gerçek yazma; Linux, CD-R/RW ve DVD-R/RW), **yazdıktan sonra denetim** (disk yeniden okunup karşılaştırılır) ve
  art arda **birden çok disk** (TAMGA bir sonraki boş diski kendiliğinden bekler). Yazarken: **arabellekler**
  (TAMGA'nınki ve yazıcınınki; Windows: bir tane), gerçek hız (« 16x ») ve kalan süre. Burn-Proof, yazıcıda
  varsa her zaman açıktır. Komut satırı: `--speed 16x`, `--test`, `--verify`, `--copies N`, `tamga disc speeds`.

### 0.1.40 sürümündeki yenilikler

- **Windows kurulum bellekleri**: « Bir kalıbı USB belleğe koy » artık Windows 10 ve 11 kurulum .iso'larını (ve
  UEFI bilgisayarları başlatan diğer .iso'ları) da kabul ediyor. Bellek FAT32 ile biçimlendirilir, dosyalar
  kopyalanır ve FAT32 için fazla büyük olan install.wim, Windows kurulumunun okuyabilmesi için bölünür. Bellek
  UEFI bilgisayarları başlatır (2012'den sonra yapılanların neredeyse hepsi).

### 0.1.39 sürümündeki yenilikler

- **« Bir kalıbı USB belleğe koy (bilgisayar başlatmak için) »** (Linux ve Windows): bir Linux .iso'su (Ubuntu,
  Fedora, Mint, Debian…) ya da bir disk .img'si (Raspberry Pi…) belleğe olduğu gibi kopyalanır, sonra **yeniden
  okunup karşılaştırılır**. Yalnızca USB bellekler önerilir, sistem diski asla; « Bu bellekteki her şeyin
  silinmesini kabul ediyorum » işaretlenmeden hiçbir şey yazılmaz ve TAMGA yazmadan hemen önce bunun aynı bellek
  olduğunu yeniden denetler. Komut satırında: `tamga usb write ubuntu.iso --erase`.

### 0.1.38 sürümündeki yenilikler

- **DAEMON Tools kalıpları**: **.mdx** ve 2. sürüm **.mds** (DAEMON Tools, Alcohol 2.0), yazmak ya da dönüştürmek
  için — sıkıştırılmış ya da şifrelenmiş olanlar da, parolalı ya da parolasız (TAMGA parolayı sorar).

### 0.1.37 sürümündeki yenilikler

- Yazmak ya da dönüştürmek için daha da fazla kalıp: **.daa** (PowerISO), **.gbi** (gBurner), **.uif** (MagicISO) —
  parolayla korunanlar da —, **.c2d** (Roxio), **.cif** (Easy CD Creator), **.b5t/.b6t** (BlindWrite), **.cso**
  (PSP) ve **.gz** ya da **.xz** ile sıkıştırılmış kalıplar (« oyun.iso.gz »). Kalıbı yapan programın adı gösterilir.

### 0.1.36 sürümündeki yenilikler

- Yazarken **doluluk çubuğu**: yazılacak olanın takılı diskteki yere oranı (« 2,25 GB / 4,7 GB (DVD+R) — 2,45 GB
  boş »); sığdığında yeşil, %90'ın üzerinde turuncu, fazla dolduğunda kırmızı (ne kadar fazla olduğuyla). Disk
  yoksa yeterli olan en küçük diski hesaba katar.

### 0.1.35 sürümündeki yenilikler

- Yazmak ya da dönüştürmek için daha fazla kalıp: **.mds/.mdf** (Alcohol 120%), **.cdi** (DiscJuggler), **.isz**
  (UltraISO, parolayla korunanlar da: TAMGA parolayı sorar), **.ecm** ve **.chd** (MAME). Kopyalanmadan okunurlar.
  Komut satırı: korumalı bir kalıp için `--password`.

### 0.1.34 sürümündeki yenilikler

- **Diğer programların kalıpları** (Linux ve Windows): « Bir disk kalıbı yaz » artık **.cue/.bin** (CDRWIN,
  ImgBurn), **.nrg** (Nero), **.ccd/.img** (CloneCD) ve **.toc** (cdrdao) kalıplarını da yazar — dosya diski bir ISO
  kalıbı gibi; müzik CD'si, karışık CD, Video CD ya da oyun diski bir CD'ye tek seferde (Linux: cdrdao; Windows:
  müzik CD'leri).
- **« Bir disk kalıbını dönüştür »**: kalıp, Windows ve Linux'un çift tıklamayla açtığı bir **.iso** olur; müzik
  varsa **.bin + .cue** olur. Asıl kalıp değişmez. Komut satırı: `tamga disc image`, `tamga disc convert`,
  `tamga disc burn-image`.

### 0.1.33 sürümündeki yenilikler

- **« Bir diski ISO kalıbına kopyala »** (Linux ve Windows): bir veri CD'si, DVD'si ya da Blu-ray'i takın,
  « Diski kopyala » — TAMGA, diskin adıyla (İndirilenler'e) saklamak ya da daha sonra yeniden yazmak için tek
  bir .iso dosyası oluşturur. Tek seferde yazılmış bir disk bayt bayt kopyalanır (bilgisayarı başlatan bir disk
  bunu yapmaya devam eder); birkaç seferde yazılmış bir disk tüm dosyalarını korur. Kopyalamaya karşı korunan
  satın alınmış diskler kopyalanmaz. Komut satırı: `tamga disc copy`.

### 0.1.32 sürümündeki yenilikler

- Yazarken **« Diski kapat »** kutusu (varsayılan olarak işaretli): işaretliyse artık bir şey eklenemez ve disk
  her yerde okunur; işaretsizse disk açık kalır ve **daha sonra dosya eklenebilir** — TAMGA açık bırakılmış bir
  diski tanır ve « Dosyaları bu diske ekle » önerir (zaten yazılmış olanlar kalır). Komut satırı:
  `--no-close`, `--add`.

### 0.1.31 sürümündeki yenilikler

- **« Yeniden yazılabilir bir diski sil (RW) »** (Linux ve Windows): bir CD-RW, DVD±RW ya da BD-RE, yalnızca
  « …silinmesini kabul ediyorum » işaretlendikten sonra yeniden yazılmak üzere boşaltılır; sorun çıkaran bir
  disk için « Tam silme ». Komut satırı: `tamga disc erase`.

### 0.1.30 sürümündeki yenilikler

- **« Bir ISO kalıbını diske yaz »** (Linux ve Windows): bir .iso dosyası TAMGA'ya bırakılır (bir Linux
  dağıtımı, bir yedek…), boş bir disk takılır, « Yaz » — kalıp olduğu gibi yazılır; diskten bir sistem kurmak ya
  da başlatmak için. Komut satırı: `tamga disc burn-iso <kalıp.iso>`.

### 0.1.29 sürümündeki yenilikler

- **« Dosyaları CD, DVD ya da Blu-ray'e yaz »** (Linux ve Windows): dosya ve klasörler eklenir, TAMGA sığıp
  sığmadıklarını söyler, boş disk olan yazıcıyı seçer (birden çok yazıcı varsa bir liste her birini ve diskini
  gösterir) ve her bilgisayarın okuyabileceği bir disk yazar, sonra diski çıkarır. Dosya içeren yeniden
  yazılabilir bir disk yalnızca onay verilirse silinir. Komut satırı: `tamga disc drives`, `tamga disc burn
  <dosyalar…>`.

### 0.1.28 sürümündeki yenilikler

- Ana ekranda **yeni grup « Yaz ve kopyala »**, ilk işlev: **« Bir klasörün ISO kalıbını oluştur »** (Linux ve
  Windows). Klasörü seçmek için tek bir düğme; TAMGA boyutu ve kalıbın hangi diske sığdığını söyler (CD, DVD,
  Blu-ray), disk adını önerir ve kalıbı klasörün yanında oluşturur. Linux: xorriso (yoksa TAMGA kurar);
  Windows: Windows ile gelen IMAPI2. Komut satırı: `tamga disc iso <klasör>`. Sonraki sürümler disk yazma,
  silme, disk kopyalama, ISO'yu USB belleğe yazma, ses CD'si, video DVD'si ve VCD ekleyecek.

### 0.1.27 sürümündeki yenilikler

- **« Başlat »**: tek tıkla kurulumdan hemen sonra (bir paket, bir programın klasörü, bir Java programı)
  program, aramaya gerek kalmadan menü girdisinden açılır. Terminal için yapılmış bir program bunu tek
  cümleyle söyler.

### 0.1.26 sürümündeki yenilikler

- **Tek tıkla kurulu yazılım**: « Kurulu bir programın dosyasını yeniden oluştur » içinde bir program
  seçildikten sonra tek bir soru ve **« Kurulum dosyasını oluştur (.deb) »** — diskteki dosyalarından (ayarlar
  dahil) bu bilgisayarın biçiminde yeniden oluşturulur ve başka soru sorulmadan kaydedilir. Diğer biçimler
  « Başka bir sistem için ondan paket yap… » içinde.

### 0.1.25 sürümündeki yenilikler

- **Daha anlaşılır ana ekran**: düğmeler, her biri kendi başlığıyla iki gruba ayrıldı — « Kur ve güncel tut »
  (bir yazılımı izle, AppImage'larımı güncelle, birden çok paket, kaynak kodundan) ve « Paket ve kurulum
  dosyası oluştur ».

### 0.1.24 sürümündeki yenilikler

- **Aynı anda bırakılan birkaç dosya** (Linux): TAMGA önce « Bu dosyalarla ne yapmak istiyorsunuz? » diye sorar
  — **« Bu bilgisayara kur »** hepsini tek tıkla birlikte kurar (gerekirse önce dönüştürülür, tek parola), ya da
  « Başka bir sistem için dönüştür… » (eski toplu dönüştürme ekranı).

### 0.1.23 sürümündeki yenilikler

- **Daha basit « Bir programın klasöründen paket yap »** (bir oyun, açılmış bir yazılım): TAMGA ne olacağını
  tek cümleyle söyler (« program /opt/… içine yerleştirilir, menü girdisi ve bir komutla ») ve **« Bu
  bilgisayara kur »** her şeyi tek parolayla yapar. « Bilgileri değiştir… » eski formu gösterir; « Başka bir
  sistem için ondan paket yap… » tam paket ekranını.

### 0.1.22 sürümündeki yenilikler

- **Daha basit « Kurulum dosyası oluştur » sihirbazı** (Java .jar ya da Windows .exe programı): tek bir soru
  — « Bu programla ne yapmak istiyorsunuz? » — TAMGA'nın ne oluşturacağı, sade sözcüklerle, ve üç düğme:
  **« Bu bilgisayara kur »** (Linux'ta Java programı: paket yapılır ve kurulur, tek parola), « Kurulum dosyasını
  oluştur » ve « Ayrıntıları seç… » (tam sihirbaz). Java indirilemezse « Bilgisayarın Java'sını kullan » tek
  tıkla yeniden dener.

### 0.1.21 sürümündeki yenilikler

- **İmzalar**: yayıncısı tarafından imzalanmış bir AppImage, paket ekranında « ✓ Yayıncı tarafından imzalı »
  gösterir (« AppImage'larım » ekranında da « İmzalı » etiketi); imzalandıktan sonra değiştirilmiş bir AppImage
  kırmızı bir uyarı gösterir. İmzalı bir AppImage yalnızca aynı anahtarla imzalanmış bir sürümle güncellenir.
  GitHub'da takip edilen yazılımlar için TAMGA, programın yanında yayımlanan dosyaları da okur (imza
  `.asc`/`.sig`, `SHA256SUMS` veya `.DIGEST` gibi özet listeleri), yayıncının anahtarını kendisi bulur ve
  kurmadan önce her şeyi doğrular.
- Düzeltildi: yalnızca AppImage yayımlayan takip edilen bir yazılım (KeePassXC…) artık kuruluyor.

### 0.1.20 sürümündeki yenilikler

- **Paket ekranından tek tıkla kurulum**: TAMGA'ya bir dosya bıraktıktan sonra tek bir soru — « Bu paketle ne
  yapmak istiyorsunuz? » — ne olacağını söyleyen bir cümle ve iki düğme: **« Bu bilgisayara kur »** (TAMGA
  gerekirse onu sisteminize hazırlar, sonra kurar) ve « Başka bir sistem için ondan paket yap… » (tam ekran:
  biçimler, ayrıntılar, seçenekler, bağımlılıklar).

### 0.1.19 sürümündeki yenilikler

- **Bir projenin kaynak kodunu izleyin** (GitHub, GitLab, Codeberg): yayımlanan her yeni sürümde TAMGA onu
  indirir, eksikleri kurar, derler, paket yapar ve kurar — **tek parola**. Kaynak kod ekranında proje
  bağlantıları için « Her yeni sürümde yeniden yap » işaretlidir; izlenen yazılımlar ekranında Linux için hazır
  program yayımlamayan bir proje « Kaynak kodundan derle » seçeneğini alır. `tamga follow add <bağlantı> --code`
  ile de aynı. GitHub'da Fedora, openSUSE, Arch ve Debian sanal makinelerinde Codeberg'deki nsxiv ile denendi.

### 0.1.18 sürümündeki yenilikler

- **TAMGA rehberi** (üstteki « Rehber » düğmesi ve bırakma alanının altındaki « Yeni misiniz? » bağlantısı):
  her işlev üç satırda — ne olduğu, ne işe yaradığı, nasıl yapılacağı — ve sizi doğru sayfaya götüren bir
  « Aç » düğmesiyle. İşlevler düzeye göre sıralanır: **Kolay**, **Biraz teknik**, **Bilenler için**.
  Windows'ta rehber Windows işlevlerini gösterir. 7 dilde.

### 0.1.17 sürümündeki yenilikler

- **AppImage'larımı güncelle**: TAMGA bu bilgisayardaki AppImage'ları bulur (AppImageLauncher'ın klasörü ve
  izlediği klasörler, ~/Applications, İndirilenler, Masaüstü… ve eklediğiniz klasörler), yeni sürümlerinin
  nerede çıktığını okur (AppImage'ın içinde yazan ya da verdiğiniz GitHub sayfası), yeni sürümü indirir,
  **doğrular** ve onu **aynı yere, aynı adla** koyar — menü kısayolları çalışmaya devam eder. Eski sürüm
  bir kenarda saklanır: « Denemek için başlat », « Eski sürümü sil » (**Çöp**'e gider) ya da « Eskisine dön ».
  Her AppImage için bir düğme ve « Hepsini güncelle »; yeni sürümler bir bildirimle haber verilir.
  `tamga appimages` ile de aynı. GitHub'da gerçek bir AppImage (linuxdeploy) ile denendi.

### 0.1.16 sürümündeki yenilikler

- **Bir programı kaynak kodundan kurun — bir bağlantı, bir düğme, bir parola.** Bir GitHub, GitLab ya da
  Codeberg projesinin ya da bir .tar.gz / .zip arşivinin bağlantısını yapıştırın (ya da bir klasör seçin),
  « Oku »ya tıklayın: TAMGA yayımlanan son sürümü indirir ve neyi tanıdığını, ne yapacağını basit
  sözcüklerle söyler. **« Kur »**a tıklayın: TAMGA eksikleri kurar, programı derler, sisteminiz için bir paket
  yapar ve kurar — tüm adımlar için **yönetici parolası yalnızca bir kez sorulur**. Çalışırken adımlar basit
  sözcüklerle gösterilir, komut satırları « Ayrıntılar »da durur. `tamga capture <bağlantı> --install` ile de
  aynı. GitHub'da Fedora, openSUSE, Arch ve Debian sanal makinelerinde denendi: GitHub bağlantısından fzf,
  tek bir yönetici oturumuyla kuruldu.

### 0.1.15 sürümündeki yenilikler

- **« İzlenen yazılımlar » basit ve açıklamalı**: ne işe yaradığı, üç adımda nasıl yapılacağı, örnekler;
  **tek bir kutu** (yazılımın adresi) ve **tek bir düğme** (« İzle »), « Hemen kur » işaretli. TAMGA önce
  adrese bakar: bir APT ya da RPM deposunda paketleri listeler ve yapıştırdığınız metinde adı geçeni seçer
  (VS Code → code); **yayıncının anahtarını kendisi bulur** — kaynağın verdiği, ya da deponun imzası
  sayesinde bir anahtar sunucusunda ya da deponun sitesinde bulunan — ve onu **yalnızca deponun imzasını
  doğrularsa** saklar. Paket adı, görünen ad ve anahtar « Gelişmiş seçenekler (isteğe bağlı) » içindedir.
  `tamga follow add <adres>` ile de aynı. GitHub'da VS Code'un yalnızca adresiyle verilen APT ve RPM
  depolarıyla denendi.

### 0.1.14 sürümündeki yenilikler

- **Sistem yazısı pencerenin üstünde tam olarak gösterilir** (« Bu sistem: Fedora Linux 45 (Workstation
  Edition) · Fedora ailesi — .rpm paketleri »), pencere darsa iki satırda.
- **Ayrıntılı mod: günlük TAMGA'nın içinde gösterilir**, pencerenin altındaki bir panelde (Kopyala, Büyüt,
  Kapat): artık uçbirim gerekmez. Varsayılan seçim budur; yine de bir uçbirim seçilebilir.
- **AppImage olarak kurulmuş uçbirimler bulunur** (Hyper, WezTerm, Ghostty, kitty, Alacritty): ~/Applications
  — ya da AppImageLauncher'da seçilen klasör —, İndirilenler, Masaüstü, ~/.local/bin… Kendi başına komut
  çalıştıramayan Hyper'ı TAMGA açar ve komutu kopyalar: yapıştırın (Ctrl+Shift+V) ve Enter'a basın. Hyper
  için elle yazılmış bir komut (« hyper -e {cmd} ») Hyper'ın kendisiyle değiştirilir.

### 0.1.13 sürümündeki yenilikler

- **Kaynak kod: eksik derleme araçları ve kitaplıklar bulunur ve kurulur.** TAMGA projenin istediklerini
  (debian/control, .spec, PKGBUILD, CMake, Meson, configure.ac, belgeler) ve derleme sırasında hata
  iletilerini (« No package 'gtk+-3.0' found », « fatal error: SDL.h », « cannot find -lImlib2 »,
  « cmake: command not found »…) okur. Her ihtiyacı sisteminizin bir paketine çevirir ve hepsini bir kerede,
  **tek bir yönetici parolasıyla** kurar, sonra derlemeyi yeniden dener. GitHub'da Fedora, openSUSE, Arch ve
  Debian sanal makinelerinde, derleme araçları olmayan bir sistemden başlayarak deneme projeleriyle ve
  gerçek bir projeyle (nsxiv: Imlib2, X11, Xft, libexif) denendi.

### 0.1.12 sürümündeki yenilikler

- **Kaynak kod: TAMGA projeyi okur** (« Kaynak koddan ya da .sh'den paket yap » ya da `tamga capture`): nasıl derlenip
  kurulacağını, adını ve sürümünü bulur. autotools, CMake, Meson, Makefile ve Python'a ek olarak artık
  **npm** programlarını, **Electron** uygulamalarını, **Rust** (Cargo), **Go**, **Qt** (qmake), **SCons** ve
  **Java**'yı (Gradle, Maven: .jar sonra her Java programı gibi paketlenir) tanır. Tanımadığı bir projede
  **INSTALL, README, BUILDING… dosyalarını okur** ve orada yazan komutları kullanır. Hangi derleme
  araçlarının eksik olduğunu ve belgelerin hangi sistem paketlerini istediğini söyler. GitHub'da küçük
  deneme projeleriyle ve gerçek projelerle (hexyl, fzf, cowsay) denendi: derlendi, .deb olarak paketlendi,
  kuruldu ve çalıştırıldı.

### 0.1.11 sürümündeki yenilikler

- **Güncellemeler sistemden** (İzlenen yazılımlar → « Güncellemeler sistemden » ya da
  `tamga follow system <ad>`): izlenen bir yazılımın güncellemeleri artık sistemin kendi güncellemeleriyle
  gelir — Yazılım, Discover, Mint'in Güncelleme Yöneticisi, `apt upgrade`, `dnf upgrade`, `zypper up`,
  `pacman -Syu` —, TAMGA'dan geçmeden. Yayıncının deposu sisteminize uygunsa (Ubuntu ya da Mint'te APT
  deposu, Fedora ya da openSUSE'de RPM deposu) ve anahtarı içe aktarıldıysa, TAMGA bu depoyu resmî kurulumun
  yapacağı gibi anahtarıyla sisteme ekler. Değilse (Fedora'dayken yalnızca .deb olarak yayımlanan bir
  yazılım, GitHub projesi, basit bağlantı…), TAMGA bilgisayarda küçük bir yerel depo tutar: yönetici yetkisi
  olmayan bir sistem hizmeti yeni sürümleri arar, doğrular, dönüştürür ve oraya koyar; güncelleme
  yöneticisi bunları diğer güncellemeler gibi görür. « Geri al » TAMGA'nın eklediği her şeyi kaldırır;
  yazılım kurulu kalır. Gerçek Fedora, openSUSE, Arch ve Debian makinelerinde denendi: TAMGA'nın kurduğu
  bir yazılım, yeni sürümü çıkınca dnf, zypper, pacman ve apt tarafından güncellendi.

### 0.1.10 sürümündeki yenilikler

- **TamgaPort — herhangi bir Windows programını USB bellekte taşınabilir yapın** (Windows için TAMGA →
  « Bir programı taşınabilir yap » ya da `tamga port`). TAMGA Windows'un durumunu not eder, programı her
  zamanki gibi kurarsınız, sonra TAMGA nelerin değiştiğini — klasörünü, ayarlarını, kayıt defteri
  anahtarlarını — bulur ve **TamgaPort.exe** menüsüyle birlikte belleğe koyar. Herhangi bir bilgisayarda menü
  programı başlatır: ayarları bellekten gelir ve program kapanınca, çalışırken oluşturdukları da dahil, oraya
  geri döner; bilgisayar da önceki hâlini tam olarak geri alır (aynı adlardaki kendi ayarları da). Windows'ta,
  başlatılma sayısını sayan bir programla (kayıt defteri ve AppData) ve Notepad++ ile denendi. Sürücü,
  Windows hizmeti ya da bilgisayara bağlı etkinleştirme gerektiren programlar taşınabilir olamaz.
  (« TamgaPort » geçici bir addır.)

### 0.1.9 sürümündeki yenilikler

- **Bir paketi onar** (bir .deb, .rpm ya da Arch paketi açın, sonra kendi biçimini seçin ya da
  `tamga repair`): bir program, paketi bir bağımlılığı unuttuğu için başlamıyorsa — örneğin ses kütüphanesini
  istemeden kullanan Freebuff .deb'i — TAMGA yalnızca eksik kütüphaneleri ekler. Paket biçimini, dosyalarını
  ve betiklerini korur; bozuk olanın yerini alması için revizyonu artar. Debian, Ubuntu ya da Kali'de apt,
  bildirilen bağımlılıkların zaten neler getirdiğini TAMGA'ya söyler.
- **Düzeltme**: Ubuntu 24.04'te ses kütüphanesi `libasound2`, .deb'e dönüştürürken yanlış pakete
  çevriliyordu (`libasound2t64` yerine `liboss4-salsa-asound2`).

### 0.1.8 sürümündeki yenilikler

- **Snap ve Flatpak'te Electron programları, gerçekten denendi**: TAMGA'nın Flatpak'e, kapalı Snap'e ve klasik
  Snap'e dönüştürdüğü VS Code ve Freebuff, Ubuntu 24.04 ve Fedora'ya kuruldu: pencereleri açılıyor. Bir
  Electron programının kapalı Snap'i artık Chromium'un ihtiyaç duyduğu « browser-support » erişimini alır.
  Klasik bir Snap, bir AppImage gibi, ses, OpenGL ve GTK kütüphanelerini masaüstünden alır.
- **Düzeltme**: NSS kullanan bir programın (Electron programları, tarayıcılar) AppImage'ı ya da klasik Snap'i
  artık NSS'nin kendi yüklediği modülleri içerir; VS Code artık Fedora'da durmuyor.

### 0.1.7 sürümündeki yenilikler

- **İmzalı .rpm paketleri yayıncının anahtarıyla doğrulanır**: .rpm paketi imzalı olan ama deposu imzalı
  olmayan bir yazılımı izlediğinizde (ya da basit bir bağlantı veya GitHub projesiyle izlediğinizde) TAMGA,
  dnf gibi, paketin içindeki imzayı doğrular. Başka bir anahtarla imzalanmış, imzadan sonra değiştirilmiş ya
  da bir anahtar içe aktarmanıza rağmen hiç imzalanmamış bir paket reddedilir. Fedora ve openSUSE'de Google
  Chrome ile denendi.

### 0.1.6 sürümündeki yenilikler

- **GnuPG anahtarlıklarından yayıncı anahtarları**: TAMGA artık GnuPG'nin yaptığı anahtar dosyalarını okur —
  `pubring.kbx`, `gpg --keyring … --import` ile oluşturulan `.gpg` dosyaları ve `/usr/share/keyrings`
  içindekiler gibi eski anahtarlıklar — ve yayıncının adını anahtarın parmak izinin yanında gösterir. Önceden
  ad eksik olabiliyordu ve bir alt anahtarla yapılmış imza reddedilebiliyordu.
- **« Yayıncı tarafından imzalı » hangi anahtarın imzaladığını söyler** (etiketin üzerine gelin) ve
  `signed-by=/yol/anahtar.gpg` içeren bir APT satırı, bilgisayarda zaten varsa bu anahtarı kullanır.

### 0.1.5 sürümündeki yenilikler

- **`tamga follow --help`** artık izleme komutunun yardımını diğer komutlar gibi İngilizce, Fransızca ya da
  Türkçe gösterir ve `tamga --help` bu komutu listeler. Yardım İngilizce sözcükleri gösterir (`follow add`,
  `--package`…); Fransızca sözcükler (`suivre ajouter`, `--paquet`…) de çalışır.

### 0.1.4 sürümündeki yenilikler

- **Bir yazılımı izle** (ana ekran → « Bir yazılımı izle » ya da `tamga follow`): yayıncısının yalnızca bazı
  dağıtımlar için yayımladığı bir yazılım için (örneğin yalnızca .deb), TAMGA kaynağını izler — imzalı APT ya da
  RPM deposu, GitHub projesi, bir Electron programının güncelleme dosyası ya da basit bağlantı —, yayıncının
  anahtarını içe aktarır, her indirmeyi doğrular, yazılımı bu bilgisayar için dönüştürür ve kurar. Ardından yeni
  sürümleri arka planda arar (açılıştan 10 dakika sonra, sonra her 12 saatte bir) ve size bir bildirimle haber
  verir ya da isterseniz kurar (Ayarlar → İzlenen yazılımlar). Gerçek Fedora, openSUSE ve Arch makinelerinde VS
  Code (Microsoft'un imzalı depoları) ve Freebuff ile denendi.
- **« Kapalı » (strict) Snap**, core24 tabanı üzerinde: her dağıtımda aynı; GTK programları Snap'in GNOME
  platformunu kullanır. Ubuntu, Fedora, Debian, Arch ve openSUSE'de denendi.
- **Sesler**: her işlem için küçük, yumuşak bir ses; sıradan bir hareket için asla « kazandın / kaybettin » sesi
  yok (Ayarlar → Sesler: açık ya da kapalı, ses düzeyi, tümünü dinle).
- **Electron programları** (VS Code, Discord, Freebuff…) daha iyi dönüştürülür ve **Flatpak tabanı programa
  göre seçilir** (GNOME, KDE ya da Freedesktop). Arch düzeltmesi: eksik bir kütüphane yanlış pakete
  çevrilebiliyordu. Tam liste: [CHANGELOG.md](CHANGELOG.md).

### TAMGA ne yapar?

| Kaynak ↓ / Hedef → | .deb | .rpm | Arch | .sh | AppImage | Snap | Flatpak | Slackware | tar | .slp |
|---|:---:|:---:|:---:|:---:|:---:|:---:|:---:|:---:|:---:|:---:|
| **.deb** (Debian, Ubuntu, Mint…) | — | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| **.rpm** (Fedora, RHEL, openSUSE…) | ✅ | — | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| **Arch** (.pkg.tar.zst, .pacman) | ✅ | ✅ | — | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| TAMGA ile oluşturulmuş **.sh** | ✅ | ✅ | ✅ | — | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| **AppImage** (tip 2) | ✅ | ✅ | ✅ | ✅ | — | ✅ | ✅ | ✅ | ✅ | ✅ |
| **Snap** (.snap) | ✅ | ✅ | ✅ | ✅ | ✅ | — | ✅ | ✅ | ✅ | ✅ |
| **Flatpak** (.flatpak) — flatpak programıyla | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | — | ✅ | ✅ | ✅ |
| **Slackware** (.txz, .tgz, .tbz, .tlz) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | — | ✅ | ✅ |
| **tar arşivleri** (.tar, .tar.gz, .tar.xz, .tar.bz2, .tar.zst, .tar.lz, .tar.lzma, .tar.Z, .tar.lz4) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | — | ✅ |
| **Stampede** (.slp) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | — |
| **Solaris** (.pkg, .pkg.gz) — yalnızca okuma | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |

- **Doğrudan kurulum**, AlienGUI gibi: dönüştürmeden sonra **Kur** düğmesi paketi sistemin paket
  yöneticisiyle (apt, dnf, zypper, pacman, Slackware'in upgradepkg aracı) yönetici parolasını
  sorarak kurar.
- **Aslına uygun dönüştürme**: izinler, dosya sahipleri, sembolik bağlantılar ve yapılandırma
  dosyaları korunur.
- **Hedef dağıtıma göre çevrilen bağımlılıklar**: TAMGA, programların gerçekten kullandığı
  kütüphaneleri (ELF analizi) ve betiklerin ihtiyaç duyduğu yorumlayıcıları (Python, Perl, Ruby,
  Node…) okur, yerel sistemi sorgular (paket kurulu mu? depolarda var mı?), ardından kendi
  eşleştirme tablolarına ve isteğe bağlı olarak Repology'ye başvurur.
- **Bağımsız .sh kurulum dosyası**: mimariyi, glibc sürümünü ve kütüphaneleri denetler, uygun
  kurulum komutunu önerir (apt, dnf, zypper, pacman), değiştirilen dosyaları yedekler ve bir
  kaldırma aracı sunar.
- **Orijinal kurulum betikleri** hedef biçime uyarlanır (gelişmiş seçenek, varsayılan olarak kapalı).
- **%100 Rust motoru**: dönüştürmek için dpkg, rpmbuild veya makepkg gerekmez.
- **Eksik kütüphaneler kendiliğinden sağlanır**: programların kullandığı bir kütüphane hedef dağıtımda
  yoksa (örneğin Fedora'da ICU 70), TAMGA onu paketin kendi dağıtımının resmî depolarından (Debian, Ubuntu,
  Fedora, AlmaLinux/EPEL, openSUSE, Arch) HTTPS ile indirir, SHA-256 özetini denetler ve
  `/usr/lib/tamga/<paket>` içine yerleştirir; paketin programları onu bulur, sistemin geri kalanına
  dokunulmaz. Gerçek ortamda denendi: Fedora'da Ubuntu 22.04 .deb paketi, Fedora'da Arch paketi,
  Ubuntu 24.04'te AlmaLinux 9 .rpm paketi.
- **Aynı anda birkaç paket**: birkaç dosya seçin ya da bırakın, hepsi aynı biçime dönüştürülür.
- **Makine galerisi**: paketin hedeflediği makine (Raspberry Pi, ARM kartları, RISC-V, sunucular…) çizimi
  üzerinden, 64 ya da 32 bit olarak seçilir; TAMGA paketin programlarına uyan makineleri gösterir ve dosya adı
  buna uyar (`_arm64.deb`, `.aarch64.rpm`, `-aarch64.pkg.tar.zst`…).
- **Kurulu yazılımlar** (ana ekran): bilgisayarda kurulu yazılımların listesi (dpkg, rpm, pacman ve TAMGA .sh'i
  ile kurulanlar); TAMGA seçtiğiniz yazılımın kurulum dosyasını diskteki dosyalarından, kendi biçiminde ya da
  başka bir biçimde, bilgisayara dokunmadan yeniden oluşturur (`tamga repack`). Windows'ta « Uygulamalar »
  listesi: programın klasöründen bir setup.exe ya da taşınabilir sürüm yapılır.
- **Birden çok paket kurma**: bir klasör (alt klasörler dahil), dosyalar ya da bir .tar.gz / .zip arşivi;
  paketler gerekirse sistemin biçimine dönüştürülür, sonra sıralarını da halleden apt, dnf, zypper ya da
  pacman'ın tek bir komutuyla birlikte kurulur (`tamga install`).
- **Program klasörü → paket**: tek bir klasörde duran bir program, onu /opt'a koyan bir paket alır; /usr/bin'de
  bir komut ve simgesiyle (klasörde bulunan ya da baş harflerinden yapılan) menü girişi eklenir (`tamga folder`).
- **Kaydedilmiş kurulum** (checkinstall gibi), kaynak kod (configure, CMake, Meson, Makefile, Python) ya da bir
  kurulum betiği (.sh) için: TAMGA onu hazırlar, sonra kurulumu sistemin kenara ayrılmış bir kopyasında
  (overlayfs) yönetici olarak çalıştırır. Gerçekte hiçbir şey kurulmaz: TAMGA yeni dosyaları alır ve temizce
  kurulup kaldırılabilen gerçek bir paket yapar (`tamga capture`).
- **AppImage**: bir AppImage çalıştırılmadan okunur ve .deb, .rpm, Arch paketi… olur; her paket, ihtiyaç
  duyduğu kütüphaneler ve resmî AppImage çalışma ortamıyla bir AppImage olabilir.
- **Snap ve Flatpak**: her paket bir **Snap** (TAMGA'nın kendisi yazar), « classic » (program bir AppImage gibi
  tüm sistemi görür; `sudo snap install --dangerous --classic ./dosya.snap`) ya da **kapalı** (korumalı alanda,
  core24 tabanı üzerinde, her yerde aynı; GTK programları Snap'in GNOME platformunu kullanır;
  `sudo snap install --dangerous ./dosya.snap`), ya da bir **Flatpak** (programa uyan Flathub tabanı üzerinde:
  GNOME, KDE ya da Freedesktop; `flatpak install --user ./dosya.flatpak`; flatpak programı gerekir) olabilir.
  Başka yerlerde eksik olabilecek kütüphaneler eklenir. Snap'ler (Snap Store'dakiler dahil) ve Flatpak'lar da geri
  okunur.
- **Bir yazılımı izle**: yalnızca bazı dağıtımlar için yayımlanan bir yazılım için TAMGA yayıncının kaynağını
  (imzalı APT ya da RPM deposu, GitHub, Electron güncelleme dosyası, basit bağlantı) izler, her indirmeyi
  yayıncının anahtarıyla ya da yayımlanan özetle doğrular, dönüştürür, kurar ve yeni sürümleri size bildirir —
  ya da onu sistemin güncelleme yöneticisine devreder; güncellemeleri sisteminkilerle gelir.
  Yalnızca yazılımın adresini yapıştırırsınız: TAMGA paketi ve yayıncının anahtarını kendisi bulur.
- **Paket denetimi**: TAMGA oluşturulan paketi yeniden açar, sonra dağıtımın resmî denetim aracına
  (lintian, rpmlint, namcap) kontrol ettirir ve sonucu basit sözcüklerle açıklar.
- **Yapı klasörü**: bitmiş paket yerine elle düzenlenebilecek bir klasör (dosyalar + bilgi fişi);
  sonra paketi oluşturmak için TAMGA'da yeniden açılır.
- **Alien'in diğer seçenekleri**: dosya izinlerini düzeltme, mimariyi seçme, revizyonu 1 artırma.
- **Ayarlar** (üstteki **⚙ Ayarlar** düğmesi ya da **Ctrl+,**): dil, koyu ya da açık tema, arayüz boyutu,
  run sözcükleri, kayıt klasörü, güncellemeler, ayrıntılı mod. Güncellemeden sonra da kalan gerçek bir dosyada
  saklanır (`~/.config/tamga/settings.json`, Windows'ta `%APPDATA%\tamga\settings.json`).
- **Ayrıntılı mod** (Ayarlar): TAMGA'nın yaptığı her şey canlı gösterilir, **TAMGA'nın içinde** (pencerenin
  altında bir panel, uçbirim gerekmez) ya da seçtiğiniz uçbirimde (bilinen terminallerin tam listesi sunulur,
  Hyper dahil, AppImage olarak da; Windows'ta PowerShell, Windows Terminal ya da Hyper), ve
  `~/.cache/tamga/journal.log` dosyasına kaydedilir.
- **Java programları (.jar)**: bir .jar gerçek bir Linux paketine dönüşür — `/usr/bin` içinde komut,
  pencereli programlar için menü girdisi ve simgeler, her dağıtım için doğru adla Java bağımlılığı.
  **Java'yı dahil et** seçeneği: TAMGA, Java'yı (adoptium.net'ten indirilen ve SHA-256 ile denetlenen
  Eclipse Temurin) pakete ekler; program Java kurulu olmayan yerde bile çalışır.
- Yeni başlayanlar için **«Kurulum dosyası oluştur» yardımcısı**: bir .jar bırakın, TAMGA'nın bulduğu
  bilgileri (ad, sürüm, yayıncı, menü kategorisi, simge) kontrol edin, istediğiniz dosyaları işaretleyin
  (.deb, .rpm, openSUSE .rpm, Arch, .sh); TAMGA hepsini birden oluşturur. .jar'da simge yok mu? Bir resim
  seçin (.png, .jpg, .ico…) ya da TAMGA programın baş harfleriyle bir simge oluştursun; gereken tüm
  boyutlar kendiliğinden hazırlanır. Komut satırında: `tamga installer program.jar --for deb,rpm,arch,sh --with-java`.
- **Windows kurulum dosyaları** (`setup.exe`) **ve taşınabilir sürümler** (kurulum gerektirmeden çalışan tek bir
  .exe): bir Java programı (Windows için Java her zaman eklenir) ya da bir **Windows programı** için (bir .exe,
  ya da yanındaki .dll dosyalarına ihtiyaç duyuyorsa tüm klasörü — ad, sürüm, yayıncı ve simge .exe'den okunur).
  Kurulum programı 7 dil konuşur (başlangıçta seçilir), varsa lisansı gösterir, **standart** ya da **özel**
  kurulum sunar (klasör, yalnızca benim için ya da tüm kullanıcılar için, bileşenler, Masaüstü ve Başlat menüsü
  kısayolları, dosya türleri), Windows « Uygulamalar » listesinde görünür ve kaldırıcısıyla gelir. BT ekipleri
  için penceresiz kurulum: `setup.exe /S [/D=klasör] [/LANG=tr] [/ALLUSERS] [/NODESKTOP]`. Komut satırında:
  `tamga windows program.exe` ya da `tamga installer program.jar --for win-setup,win-portable`.
- **TamgaPort: herhangi bir Windows programı USB bellekte**, ayarlarıyla: TAMGA kurulumunu kaydeder, bellekteki
  TamgaPort.exe menüsü onu herhangi bir bilgisayarda başlatır ve bilgisayarı temiz bırakır (`tamga port start`,
  programı kurun, sonra `tamga port finish --out E:\`).
- **Java programını geri alma**: bir paket ya da kurulum programı Java ile yazılmış bir program içeriyorsa,
  TAMGA ana .jar dosyasını, başlangıç sınıfını ve gereken diğer .jar dosyalarını bulur ve hepsini Java kurulu
  her yerde çalışan **tek bir .jar** içinde birleştirir (`tamga jar paket.deb`). Yalnızca Java ile yazılmış
  bir program .jar olabilir.
- **Başka yayıncıların Java kurulum programları** (birçok Java programının `.sh` dosyaları ve `.jar` kurulum
  programları): içerikleri ancak çalıştırılarak alınabilir. TAMGA bunu **yalnızca sizin onayınızla** yapar (Ayarlar: her seferinde sor
  — varsayılan —, her zaman izin ver ya da asla), pencere açmadan, geçici bir klasörde, yönetici hakları
  olmadan ve **bubblewrap** kuruluysa kapatılmış olarak (salt okunur sistem, İnternet yok, dosyalarınıza
  erişim yok).
- **Komut satırı modu**: `tamga convert paket.deb --to rpm [--install]` (bkz. `tamga help` ve [komut satırı kılavuzu](docs/CLI.md#komut-satırında-tamga)).
- **Kendini günceller**: TAMGA, GitHub Releases sayfasında yeni sürüm arar ve kurar
  (Ayarlar → **Güncellemeler**; terminalde `tamga update`).
- **Diliniz**: Ayarlar → dil (Türkçe, Français, English, Español, Italiano, Português, العربية).
- **Köktürk runları**: TAMGA çalışırken mührün çevresinde Orhun runlarından bir halka döner. Her iş
  **hiperuzaya sıçramayla** başlar (runlar ışık hızında mühürden fırlar), ardından sözcüklerinizin altın
  renginde, okuma yönünde geçtiği bir **run yağmuru** gelir. **Ayarlar → Runlar**: istediğiniz kadar sözcük
  ekleyin (yazarken runlara çevrilir: her ünlü yazılır, sağdan sola okunur), her sözcüğün **halkada**, **yağmurda**
  ya da ikisinde de görünmesini seçin, varsayılan sözcüklere dönün (TÜRK, ALLAH, TÜRKİYE, MOHAMED S.A.V., İSLAM)
  ve yolculuğun önizlemesine bakın. Kapatılabilir; sistem daha az
  animasyon isterse hiçbir şey hareket etmez.

### Ekran görüntüleri

| | | |
|---|---|---|
| <img src="docs/screenshots/home.jpg" alt="Giriş"> Giriş | <img src="docs/screenshots/package.jpg" alt="Paket"> Paket ve hedef biçim | <img src="docs/screenshots/dependencies.jpg" alt="Bağımlılıklar"> Bağımlılıklar |
| <img src="docs/screenshots/result.jpg" alt="Sonuç"> Sonuç | <img src="docs/screenshots/assistant-java.jpg" alt="Java"> Bir Java programının kurulum dosyaları | <img src="docs/screenshots/assistant-windows.jpg" alt="Windows programı"> Bir Windows programının kurulum dosyaları |
| <img src="docs/screenshots/rune-voyage-jump.jpg" alt="Sıçrama"> Hiperuzaya sıçrama | <img src="docs/screenshots/rune-voyage-rain.jpg" alt="Yağmur"> Run yağmuru | <img src="docs/screenshots/runes-words.jpg" alt="Sözcükleriniz"> Runlarla sözcükleriniz (Ayarlar) |
| <img src="docs/screenshots/settings.jpg" alt="Ayarlar"> Ayarlar | <img src="docs/screenshots/settings-light.jpg" alt="Açık tema"> Açık tema | |
| <img src="docs/screenshots/machines.jpg" alt="Makineler"> Makine seçimi | <img src="docs/screenshots/installed.jpg" alt="Kurulu yazılımlar"> Kurulu yazılım → kurulum dosyası | <img src="docs/screenshots/multi-install.jpg" alt="Birden çok paket"> Birden çok paket bir arada |
| <img src="docs/screenshots/program-folder.jpg" alt="Program klasörü"> Program klasöründen paket | <img src="docs/screenshots/capture.jpg" alt="Kaydedilmiş kurulum"> Kaydedilmiş kurulum | <img src="docs/screenshots/follow.jpg" alt="İzlenen yazılımlar"> İzlenen yazılımlar |
| <img src="docs/screenshots/windows-home.jpg" alt="Windows"> Windows için TAMGA | <img src="docs/screenshots/windows-setup-type.jpg" alt="Kurulum"> TAMGA'nın ürettiği bir setup.exe | <img src="docs/screenshots/windows-setup-license-ar.jpg" alt="Arapça"> …7 dilde (Arapça, sağdan sola) |

### TAMGA'yı kurun

**Tek satırda** (tüm dağıtımlar, x86_64 ve ARM): betik sisteminiz için doğru dosyayı seçer (.deb, .rpm ya da
.sh), SHA-256 özetini doğrular ve paket yöneticinizle kurar.

```bash
curl -fsSL https://raw.githubusercontent.com/davidharputoglu/tamga/main/install.sh | bash
```

Seçenekler: `… | bash -s -- --appimage` (ev klasörünüze AppImage, yönetici hakkı gerekmez), `--uninstall`
(kaldır), `--yes` (soru sormadan). Ya da bir dosyayı [**Releases**](https://github.com/davidharputoglu/tamga/releases)
sayfasından kendiniz indirin:

| Dosya | Hangi sistem için | Komut |
|---|---|---|
| `TAMGA-0.1.49-1.x86_64.rpm` | Fedora, RHEL, openSUSE | `sudo dnf install ./TAMGA-0.1.49-1.x86_64.rpm` |
| `TAMGA_0.1.49_amd64.deb` | Debian, Ubuntu, Mint | `sudo apt install ./TAMGA_0.1.49_amd64.deb` |
| `TAMGA_0.1.49_amd64.AppImage` | tüm dağıtımlar | `chmod +x TAMGA_0.1.49_amd64.AppImage && ./TAMGA_0.1.49_amd64.AppImage` |
| `tamga-0.1.49-x86_64.sh` | tüm dağıtımlar | `sh tamga-0.1.49-x86_64.sh` |
| `tamga-0.1.49-source.tar.gz` | kaynak kod | aşağıdaki « TAMGA'yı derleme » bölümüne bakın |

**ARM işlemciler** (Raspberry Pi, ARM bilgisayarlar) — aynı dosyalar şunlar için de vardır:
- **aarch64 / arm64** (64 bit): `TAMGA_0.1.49_arm64.deb`, `TAMGA-0.1.49-1.aarch64.rpm`, `TAMGA_0.1.49_aarch64.AppImage`, `tamga-0.1.49-aarch64.sh`
- **armhf** (32 bit): `TAMGA_0.1.49_armhf.deb`, `TAMGA-0.1.49-1.armhfp.rpm`, `tamga-0.1.49-armhf.sh` (AppImage yok)

GitHub'da yayımlanan sürümler glibc 2.35 veya daha yenisini gerektirir
(Debian 12, Ubuntu 22.04, Linux Mint 21, Raspberry Pi OS 12, Fedora 36+, openSUSE, Arch…).

**Windows için TAMGA** (Windows 10 ve 11, 64 bit) Windows kurulum dosyaları üretir: bir .exe, bir .jar ya da
bir programın klasörünü bırakın, `setup.exe` dosyasını ve taşınabilir sürümünü alın. Linux paketlerini de (.deb,
.rpm, Arch, AppImage, Snap…) bir Linux bilgisayarına kurmak için dönüştürür: bir uyarı yalnızca orada
yapılabilenleri (paketi kurmak, yapım klasörü, Flatpak…) açıklar.

| Dosya | Nedir |
|---|---|
| `tamga-0.1.49-windows-x64-setup.exe` | TAMGA'yı kurar (sizin için ya da tüm kullanıcılar için) |
| `tamga-0.1.49-windows-x64-portable.exe` | TAMGA'yı kurmadan çalıştırır (USB bellek…) |

İkisini de TAMGA'nın kendisi üretir. Henüz imzalı değiller: Windows « Windows bilgisayarınızı korudu » diyebilir —
**Ek bilgi**'ye, ardından **Yine de çalıştır**'a tıklayın. TAMGA, Windows 11'de ve güncel Windows 10'da bulunan
Microsoft Edge WebView2'yi kullanır.

**Güncellemeler**: TAMGA açılışta (sonra her 12 saatte bir) Releases sayfasındaki `latest.json` dosyasını okur.
Daha yeni bir derleme yayımlandığında, kuruluş biçimine uyan dosyayı indirir, SHA-256 özetini doğrular ve
kurar — AppImage ve Windows'ta (sizin için kurulu ya da taşınabilir) hiçbir pencere açmadan. .deb, .rpm ya da
.sh kurulumu veya Windows'ta tüm kullanıcılar için kurulum yönetici hakları ister: TAMGA o zaman bir
**Güncellemeyi kur** düğmesi gösterir. Yeni sürüm bir sonraki açılışta başlar (ya da **Şimdi yeniden başlat**).
Kapatmak ya da hemen denetlemek için: Ayarlar → **Güncellemeler**. Bu özellikten önce kurulan sürümler bir kez
elle güncellenmelidir.

### Bir sorun olursa

- **Linux'ta boş pencere** (NVIDIA kartı, Wayland, sanal makine): TAMGA buna yol açan grafik hızlandırmayı
  zaten kapatır. Pencere hâlâ boşsa onu `WEBKIT_DISABLE_COMPOSITING_MODE=1 tamga` ile başlatın ve
  bilgisayarınızı bir « issue » içinde anlatın.
- **« Windows bilgisayarınızı korudu »**: dosyalar henüz imzalı değil — **Ek bilgi** → **Yine de çalıştır**.
- **TAMGA'nın yaptığı her şeyi görmek**: Ayarlar → **Ayrıntılı mod** (günlük TAMGA'nın altında ya da bir
  terminalde gösterilir); komut satırında `tamga convert … --verbose`. Başka bir programın gönderdiği komutu
  çalıştıramayan **Hyper** ile TAMGA onu açar ve komutu kopyalar: yapıştırın (Ctrl+Shift+V) ve Enter'a basın.
- **Ayarlar**: `~/.config/tamga/settings.json` dosyasındadır (Windows: `%APPDATA%\tamga\settings.json`);
  Ayarlar → **Gelişmiş** dosyayı gösterir ve her şeyi **sıfırlayabilir**.

### Komut satırı

| Komut | Ne yapar |
|---|---|
| `tamga analyze paket.deb` | bir paketi anlatır (betikler için `--json`) |
| `tamga deps paket.deb --to rpm` | hedef için çevrilmiş bağımlılıklar |
| `tamga convert paket.deb --to rpm` | dönüştürür (hemen kurmak için `--install`, birden çok dosya bir arada) |
| `tamga installer program.jar --for deb,rpm,win-setup` | bir Java programının tüm kurulum dosyaları |
| `tamga windows program.exe` | bir Windows programının `setup.exe` dosyası ve taşınabilir sürümü |
| `tamga jar paket.deb` | bir paketin Java programını tek bir .jar olarak alır |
| `tamga install klasör/` | birden çok paketi tek seferde kurar (bir klasör, dosyalar ya da bir .tar.gz / .zip arşivi) |
| `tamga installed` | bu bilgisayarda kurulu yazılımları listeler |
| `tamga repack gimp` | kurulu bir yazılımın kurulum dosyasını yeniden oluşturur |
| `tamga folder ~/Oyunlar/Oyunum` | bir programın klasöründen paket yapar |
| `tamga capture ~/src/program-1.0` | kaydedilmiş kurulum (kaynak kod ya da .sh betiği), checkinstall gibi |
| `tamga update` | TAMGA'nın yeni sürümünü arar ve kurar (`--check`: yalnızca ara) |
| `tamga help capture` | bir komutu seçenekleri ve örnekleriyle açıklar |

Tüm komutlar, seçenekler ve örnekler **[komut satırı kılavuzunda](docs/CLI.md#komut-satırında-tamga)** (İngilizce,
Fransızca, Türkçe) anlatılır; TAMGA kurulduktan sonra `man tamga` ile de görüntülenir.

### Kurulum dosyaları nasıl oluşturulur?

GitHub bunları otomatik olarak oluşturur (`.github/workflows/installateurs.yml` dosyası):

1. **Actions** sekmesi → **Installateurs TAMGA** → **Run workflow** düğmesi;
2. ya da bir sürüm etiketi göndererek: `git tag v0.1.49 && git push origin v0.1.49`.

Birkaç dakika sonra x86_64, aarch64 ve armhf için .deb, .rpm, AppImage, .sh (TAMGA'nın kendisi tarafından .deb'den üretilir),
Windows için `setup.exe` ve taşınabilir sürüm (Windows'ta derlenir, sonra TAMGA'nın kendisi tarafından paketlenir),
kaynak kod arşivi ve `SHA256SUMS.txt` dosyasını içeren yeni bir Release yayımlanır.
Aynı dosyaları kendi bilgisayarınızda `npm run build` ile de üretebilirsiniz (aşağıya bakın).

### TAMGA'yı derleme

**Fedora**
```bash
sudo dnf install webkit2gtk4.1-devel openssl-devel curl wget file \
    libappindicator-gtk3-devel librsvg2-devel libxdo-devel nodejs npm
sudo dnf group install development-tools
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

**Debian / Ubuntu**
```bash
sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file \
    libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev nodejs npm
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

**Ardından, proje klasöründe**
```bash
npm install          # Tauri aracını kurar
npm run dev          # TAMGA'yı geliştirme modunda başlatır
npm run build        # kurulum dosyalarını src-tauri/target/release/bundle/ içinde üretir
```

Motor testleri: `cd core && cargo test`.

**Linux'tan Windows kurulum dosyaları**: Windows başlatıcısı (`winstub/`) önce derlenirse TAMGA onu içerir:
```bash
rustup target add x86_64-pc-windows-gnu && sudo apt install gcc-mingw-w64-x86-64   # ya da: sudo dnf install mingw64-gcc
(cd winstub && cargo build --release --target x86_64-pc-windows-gnu)
```

**Windows için TAMGA**: Windows'ta Rust, Node.js ve Visual Studio derleme araçlarıyla:
`powershell -ExecutionPolicy Bypass -File tools\build-windows.ps1` → `dist\tamga-0.1.49-windows-x64-setup.exe` ve `…-portable.exe`.

### Kod düzeni

```
core/          dönüştürme motoru (Rust, arayüzsüz) + tamga-cli aracı
  src/deb.rs, rpm.rs, pacman.rs, shell.rs,
  slack.rs, slp.rs, svr4.rs                 her biçimin okunması/yazılması
  src/install.rs                            doğrudan kurulum
  src/update.rs                             TAMGA'nın kendini güncellemesi (GitHub Releases, latest.json)
  src/prefs.rs                              ayarlar dosyası (settings.json)
  src/terminal.rs                           ayrıntılı mod terminalleri (Hyper dahil)
  src/appimages.rs                          bu bilgisayardaki AppImage'lar (AppImageLauncher klasörü, ~/Applications…)
  src/appimageupdate.rs                     AppImage güncelleme (zsync, GitHub), eski sürüm saklanır, Çöp
  src/deps.rs, mapping.rs, distro.rs        bağımlılık çevirisi
  src/java.rs, winprog.rs, winpack.rs       Java programları, Windows programları, setup.exe / taşınabilir
  src/appimage.rs                           AppImage okuma ve oluşturma
  src/snap.rs, flatpak.rs                   Snap ve Flatpak okuma ve oluşturma
  src/installed.rs, winapps.rs              kurulu yazılımlar (Linux, Windows) → kurulum dosyası
  src/multi.rs                              birden çok paketin tek seferde kurulması
  src/capture.rs, recipe.rs, builddeps.rs   program klasörü → paket, kaydedilmiş kurulum, kaynak tarifleri,
                                            eksik derleme araçları ve kitaplıklar
  src/sourcefetch.rs                        bağlantıdan kaynak kod (GitHub, GitLab, Codeberg, arşiv, git)
  src/rootsession.rs                        yönetici oturumu: tüm adımlar için tek parola
  src/launch.rs                             « Başlat »: yeni kurulan program, menü girdisinden
  src/disc.rs                               yazma ve kopyalama: ISO kalıpları, veri diskleri, yazıcılar (Linux'ta xorriso, Windows'ta IMAPI2)
  src/usb.rs                                bir kalıp USB belleğe (denetlenir, yazılır, yeniden okunur)
  src/audiocd.rs                            ses CD'si: ffmpeg ile dönüştürülen müzik, duraklamalar, CD-TEXT
  src/cover.rs                              kapaklar: kesme ve katlama çizgili gerçek boyutta PDF
  src/dvdvideo.rs                           video DVD'si: ffmpeg, dvdauthor, UDF kalıbı, diski doldurma
  src/vcd.rs                                VCD, SVCD, CVD: ffmpeg, vcdimager, CUE/BIN kalıbı, CD'yi doldurma
  src/videofile.rs                          diskte DivX, MKV, MP4 dosyaları; ffmpeg için RPM Fusion / Packman
  src/discimg.rs                            diğer programların kalıpları: .cue/.bin, .nrg, .ccd, .toc (okuma, dönüştürme, cdrdao)
  src/discimg/                              .mds/.mdf, .mdx, .cdi, .chd, .isz, .ecm, .daa/.gbi, .uif, .c2d, .cif, .b6t, .cso, .gz/.xz
  src/port.rs                               TamgaPort: Windows kurulumunun kaydı → USB bellek
  src/follow.rs, sysrepo.rs                 izlenen yazılımlar; güncellemeler sistemden (yerel depo)
  src/cli.rs, clihelp.rs                    komut satırı, her komutun yardımı (tools/cli_docs.py)
sfx/           Windows kurulum dosyalarının biçimi (motor ve başlatıcı için ortak)
winstub/       Windows başlatıcısı: kurulum sihirbazı, kaldırıcı, taşınabilir sürüm, TamgaPort menüsü (Win32)
src-tauri/     masaüstü uygulaması (arayüz ile motor arasındaki köprü)
src/           arayüz (HTML, CSS, JavaScript) ve çeviriler (locales/)
  src/runes.js, voyage.js                   Orhun runları, run yolculuğu (sıçrama, run yağmuru)
  src/machines.js                           makine galerisi (kodla çizilen resimler)
install.sh     Linux için tek satırda kurulum
docs/          ekran görüntüleri; CLI.md ve man/: komut satırı kılavuzu ve kılavuz sayfaları (tools/cli_docs.py)
assets/        orijinal logo
```

### Lisans

MIT — bkz. [LICENSE](LICENSE) · Sorumluluk reddi: [DISCLAIMER.md](DISCLAIMER.md) ·
Gizlilik: [PRIVACY.md](PRIVACY.md) (bu iki belge Fransızcadır).
Runlar, [SIL Open Font License 1.1](src/assets/fonts/OFL-NotoSansOldTurkic.txt) lisanslı
Noto Sans Old Turkic yazı tipini kullanır.
