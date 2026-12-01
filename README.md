<p align="center"><img src="src/assets/logo.png" width="160" alt="TAMGA"></p>

<h1 align="center">TAMGA</h1>

<p align="center">
  <i>The seal that unites your Linux packages</i><br>
  <i>Le sceau qui unit vos paquets Linux</i><br>
  <i>Linux paketlerinizi birleştiren mühür</i>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/License-MIT-turquoise" alt="MIT">
  <img src="https://img.shields.io/badge/Rust-orange" alt="Rust">
  <img src="https://img.shields.io/badge/Tauri-blue" alt="Tauri">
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

---

<a id="english"></a>

## 🇬🇧 English

Smart Linux package converter, like Alien but with a graphical interface: **.deb ↔ .rpm ↔ Arch ↔ .sh ↔ Slackware ↔ tar ↔ .slp**
(+ Solaris .pkg as input), with dependency translation for each distribution.

### What TAMGA does

| From ↓ / To → | .deb | .rpm | Arch | .sh | Slackware | tar | .slp |
|---|:---:|:---:|:---:|:---:|:---:|:---:|:---:|
| **.deb** (Debian, Ubuntu, Mint…) | — | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| **.rpm** (Fedora, RHEL, openSUSE…) | ✅ | — | ✅ | ✅ | ✅ | ✅ | ✅ |
| **Arch** (.pkg.tar.zst, .pacman) | ✅ | ✅ | — | ✅ | ✅ | ✅ | ✅ |
| **.sh** made by TAMGA | ✅ | ✅ | ✅ | — | ✅ | ✅ | ✅ |
| **Slackware** (.txz, .tgz, .tbz, .tlz) | ✅ | ✅ | ✅ | ✅ | — | ✅ | ✅ |
| **tar archives** (.tar, .tar.gz, .tar.xz, .tar.bz2, .tar.zst, .tar.lz, .tar.lzma, .tar.Z, .tar.lz4) | ✅ | ✅ | ✅ | ✅ | ✅ | — | ✅ |
| **Stampede** (.slp) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | — |
| **Solaris** (.pkg, .pkg.gz) — read only | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |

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
- **Package check**: TAMGA reopens the created package, then lets the distribution's official checker
  (lintian, rpmlint, namcap) review it, and explains the result in plain words.
- **Build folder**: instead of a finished package, get a folder (files + an information sheet) to edit
  by hand, then open it again in TAMGA to build the package.
- **Alien's other options**: fix file permissions, choose the architecture, increase the release by 1.
- **Verbose mode** (Settings): everything TAMGA does is shown live in a terminal of your choice
  and saved in `~/.cache/tamga/journal.log`.
- **Java programs (.jar)**: a .jar becomes a real Linux package — command in `/usr/bin`, menu entry and
  icons for programs with windows, Java declared as a dependency with the right name for each distribution.
  Option **Include Java**: TAMGA adds Java (Eclipse Temurin, downloaded from adoptium.net and checked by
  SHA-256) to the package, so the program works even where Java is not installed.
- **“Create an installer” assistant** for beginners: drop a .jar, check the details TAMGA found (name,
  version, publisher, menu category, icon), tick the files you want (.deb, .rpm, openSUSE .rpm, Arch, .sh)
  and TAMGA builds them all at once. No icon in the .jar? Choose an image (.png, .jpg, .ico…) or let TAMGA
  create one with the program's initials; every size needed is made automatically. Command line:
  `tamga installer program.jar --for deb,rpm,arch,sh --with-java`. The Windows installer and portable
  version will come with TAMGA for Windows.
- **Recover the Java program**: when a package or an installer contains a program written in Java, TAMGA
  finds its main .jar, its start class and the other .jar files it needs, and merges them into **one .jar**
  that runs anywhere Java is installed (`tamga jar package.deb`). Only a Java program can become a .jar.
- **install4j and IzPack installers** (`.sh` files and installer `.jar` files of many Java programs): their
  content can only be obtained by running them. TAMGA does so **only with your consent** (Settings: ask every time — the default —,
  always allow, or never), without a window, in a temporary folder, without administrator rights and, when
  **bubblewrap** is installed, locked in (read-only system, no Internet, no access to your files).
- **Command-line mode**: `tamga convert package.deb --to rpm [--install]` (see `tamga --help-cli`).
- **Old Turkic runes**: while TAMGA works, the words *tamga* and *türük* written in the Orkhon
  script light up around the seal. With the rune button at the top, you can choose your own words:
  TAMGA writes them in runes for you.

### Install TAMGA

Download the installation files from the
[**Releases**](https://github.com/davidharputoglu/tamga/releases) page:

| File | For | Command |
|---|---|---|
| `TAMGA-0.1-1.x86_64.rpm` | Fedora, RHEL, openSUSE | `sudo dnf install ./TAMGA-0.1-1.x86_64.rpm` |
| `TAMGA_0.1_amd64.deb` | Debian, Ubuntu, Mint | `sudo apt install ./TAMGA_0.1_amd64.deb` |
| `TAMGA_0.1_amd64.AppImage` | all distributions | `chmod +x TAMGA_0.1_amd64.AppImage && ./TAMGA_0.1_amd64.AppImage` |
| `tamga-0.1-x86_64.sh` | all distributions | `sh tamga-0.1-x86_64.sh` |
| `tamga-0.1-source.tar.gz` | source code | see “Build TAMGA” below |

**ARM processors** (Raspberry Pi, ARM computers) — the same files exist for:
- **aarch64 / arm64** (64-bit): `TAMGA_0.1_arm64.deb`, `TAMGA-0.1-1.aarch64.rpm`, `TAMGA_0.1_aarch64.AppImage`, `tamga-0.1-aarch64.sh`
- **armhf** (32-bit): `TAMGA_0.1_armhf.deb`, `TAMGA-0.1-1.armhfp.rpm`, `tamga-0.1-armhf.sh` (no AppImage)

The versions published on GitHub need glibc 2.35 or newer
(Debian 12, Ubuntu 22.04, Linux Mint 21, Raspberry Pi OS 12, Fedora 36+, openSUSE, Arch…).

### How the installation files are built

GitHub builds them automatically (file `.github/workflows/installateurs.yml`):

1. **Actions** tab → **Installateurs TAMGA** → **Run workflow** button;
2. or by pushing a version tag: `git tag v0.1 && git push origin v0.1`.

A few minutes later, a new Release appears with, for x86_64, aarch64 and armhf, the .deb, the .rpm, the AppImage, the .sh
(made by TAMGA itself from the .deb), the source code archive and `SHA256SUMS.txt`.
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

### Code layout

```
core/          conversion engine (Rust, no interface) + tamga-cli tool
  src/deb.rs, rpm.rs, pacman.rs, shell.rs,
  slack.rs, slp.rs, svr4.rs                 reading/writing each format
  src/install.rs                            direct installation
  src/deps.rs, mapping.rs, distro.rs        dependency translation
src-tauri/     desktop application (bridge between the interface and the engine)
src/           interface (HTML, CSS, JavaScript) and translations (locales/)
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
**.deb ↔ .rpm ↔ Arch ↔ .sh ↔ Slackware ↔ tar ↔ .slp** (+ Solaris .pkg en entrée), avec traduction des
dépendances pour chaque distribution.

### Ce que fait TAMGA

| De ↓ / vers → | .deb | .rpm | Arch | .sh | Slackware | tar | .slp |
|---|:---:|:---:|:---:|:---:|:---:|:---:|:---:|
| **.deb** (Debian, Ubuntu, Mint…) | — | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| **.rpm** (Fedora, RHEL, openSUSE…) | ✅ | — | ✅ | ✅ | ✅ | ✅ | ✅ |
| **Arch** (.pkg.tar.zst, .pacman) | ✅ | ✅ | — | ✅ | ✅ | ✅ | ✅ |
| **.sh** créé par TAMGA | ✅ | ✅ | ✅ | — | ✅ | ✅ | ✅ |
| **Slackware** (.txz, .tgz, .tbz, .tlz) | ✅ | ✅ | ✅ | ✅ | — | ✅ | ✅ |
| **archives tar** (.tar, .tar.gz, .tar.xz, .tar.bz2, .tar.zst, .tar.lz, .tar.lzma, .tar.Z, .tar.lz4) | ✅ | ✅ | ✅ | ✅ | ✅ | — | ✅ |
| **Stampede** (.slp) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | — |
| **Solaris** (.pkg, .pkg.gz) — lecture seule | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |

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
- **Vérification du paquet** : TAMGA rouvre le paquet créé, puis le fait contrôler par l'outil officiel
  de la distribution (lintian, rpmlint, namcap) et explique le résultat en mots simples.
- **Dossier de construction** : au lieu d'un paquet fini, un dossier (fichiers + fiche d'informations)
  à retoucher à la main, puis à rouvrir dans TAMGA pour fabriquer le paquet.
- **Les autres options d'Alien** : corriger les droits des fichiers, choisir l'architecture, augmenter la révision de 1.
- **Mode verbeux** (Paramètres) : tout ce que fait TAMGA s'affiche en direct dans le terminal de votre
  choix et s'enregistre dans `~/.cache/tamga/journal.log`.
- **Programmes Java (.jar)** : un .jar devient un vrai paquet Linux — commande dans `/usr/bin`, entrée de
  menu et icônes pour les programmes à fenêtres, Java déclaré en dépendance avec le bon nom pour chaque
  distribution. Option **Inclure Java** : TAMGA ajoute Java (Eclipse Temurin, téléchargé depuis adoptium.net
  et vérifié par SHA-256) dans le paquet, et le programme marche même là où Java n'est pas installé.
- **Assistant « Créer un installateur »** pour les débutants : déposez un .jar, vérifiez les informations
  trouvées par TAMGA (nom, version, éditeur, catégorie du menu, icône), cochez les fichiers voulus (.deb,
  .rpm, .rpm openSUSE, Arch, .sh) et TAMGA les fabrique tous d'un coup. Pas d'icône dans le .jar ? Choisissez
  une image (.png, .jpg, .ico…) ou laissez TAMGA en créer une avec les initiales du programme ; toutes les
  tailles nécessaires sont fabriquées. En mode texte : `tamga installer programme.jar --for deb,rpm,arch,sh --with-java`.
  L'installateur Windows et la version portable arriveront avec TAMGA pour Windows.
- **Récupérer le programme Java** : quand un paquet ou un installateur contient un programme écrit en Java,
  TAMGA retrouve son .jar principal, sa classe de démarrage et les autres .jar dont il a besoin, et les réunit
  en **un seul .jar** qui se lance partout où Java est installé (`tamga jar paquet.deb`). Seul un programme
  écrit en Java peut devenir un .jar.
- **Installateurs install4j et IzPack** (fichiers `.sh` et installateurs `.jar` de nombreux programmes Java) :
  leur contenu ne s'obtient qu'en les lançant. TAMGA ne le fait **qu'avec votre accord** (Paramètres : me demander à chaque fois — par
  défaut —, toujours autoriser, ou jamais), sans fenêtre, dans un dossier temporaire, sans droits
  administrateur et, si **bubblewrap** est installé, enfermé (système en lecture seule, sans Internet, sans
  accès à vos fichiers).
- **Mode texte** : `tamga convert paquet.deb --to rpm [--install]` (voir `tamga --help-cli`).
- **Runes turciques** : pendant le travail, les mots *tamga* et *türük* écrits en alphabet de
  l'Orkhon s'illuminent autour du sceau. Le bouton runique en haut permet de choisir vos propres
  mots : TAMGA les écrit en runes pour vous.

### Installer TAMGA

Les fichiers d'installation se téléchargent sur la page
[**Releases**](https://github.com/davidharputoglu/tamga/releases) du dépôt :

| Fichier | Pour | Commande |
|---|---|---|
| `TAMGA-0.1-1.x86_64.rpm` | Fedora, RHEL, openSUSE | `sudo dnf install ./TAMGA-0.1-1.x86_64.rpm` |
| `TAMGA_0.1_amd64.deb` | Debian, Ubuntu, Mint | `sudo apt install ./TAMGA_0.1_amd64.deb` |
| `TAMGA_0.1_amd64.AppImage` | toutes distributions | `chmod +x TAMGA_0.1_amd64.AppImage && ./TAMGA_0.1_amd64.AppImage` |
| `tamga-0.1-x86_64.sh` | toutes distributions | `sh tamga-0.1-x86_64.sh` |
| `tamga-0.1-source.tar.gz` | code source | voir « Compiler TAMGA » ci-dessous |

**Processeurs ARM** (Raspberry Pi, ordinateurs ARM) — les mêmes fichiers existent pour :
- **aarch64 / arm64** (64 bits) : `TAMGA_0.1_arm64.deb`, `TAMGA-0.1-1.aarch64.rpm`, `TAMGA_0.1_aarch64.AppImage`, `tamga-0.1-aarch64.sh`
- **armhf** (32 bits) : `TAMGA_0.1_armhf.deb`, `TAMGA-0.1-1.armhfp.rpm`, `tamga-0.1-armhf.sh` (pas d'AppImage)

Les versions publiées sur GitHub demandent une glibc 2.35 ou plus récente
(Debian 12, Ubuntu 22.04, Linux Mint 21, Raspberry Pi OS 12, Fedora 36+, openSUSE, Arch…).

### Comment ces fichiers sont construits

GitHub les fabrique automatiquement (fichier `.github/workflows/installateurs.yml`) :

1. onglet **Actions** → **Installateurs TAMGA** → bouton **Run workflow** ;
2. ou en poussant une étiquette de version : `git tag v0.1 && git push origin v0.1`.

Quelques minutes plus tard, une nouvelle Release apparaît avec, pour x86_64, aarch64 et armhf, le .deb, le .rpm, l'AppImage,
le .sh (fabriqué par TAMGA lui-même à partir du .deb), l'archive du code source et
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

### Organisation du code

```
core/          moteur de conversion (Rust, sans interface) + outil tamga-cli
  src/deb.rs, rpm.rs, pacman.rs, shell.rs,
  slack.rs, slp.rs, svr4.rs                 lecture/écriture de chaque format
  src/install.rs                            installation directe
  src/deps.rs, mapping.rs, distro.rs        traduction des dépendances
src-tauri/     application de bureau (pont entre l'interface et le moteur)
src/           interface (HTML, CSS, JavaScript) et traductions (locales/)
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
**.deb ↔ .rpm ↔ Arch ↔ .sh ↔ Slackware ↔ tar ↔ .slp** (+ girdi olarak Solaris .pkg), her dağıtım için
bağımlılık çevirisiyle.

### TAMGA ne yapar?

| Kaynak ↓ / Hedef → | .deb | .rpm | Arch | .sh | Slackware | tar | .slp |
|---|:---:|:---:|:---:|:---:|:---:|:---:|:---:|
| **.deb** (Debian, Ubuntu, Mint…) | — | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| **.rpm** (Fedora, RHEL, openSUSE…) | ✅ | — | ✅ | ✅ | ✅ | ✅ | ✅ |
| **Arch** (.pkg.tar.zst, .pacman) | ✅ | ✅ | — | ✅ | ✅ | ✅ | ✅ |
| TAMGA ile oluşturulmuş **.sh** | ✅ | ✅ | ✅ | — | ✅ | ✅ | ✅ |
| **Slackware** (.txz, .tgz, .tbz, .tlz) | ✅ | ✅ | ✅ | ✅ | — | ✅ | ✅ |
| **tar arşivleri** (.tar, .tar.gz, .tar.xz, .tar.bz2, .tar.zst, .tar.lz, .tar.lzma, .tar.Z, .tar.lz4) | ✅ | ✅ | ✅ | ✅ | ✅ | — | ✅ |
| **Stampede** (.slp) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | — |
| **Solaris** (.pkg, .pkg.gz) — yalnızca okuma | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |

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
- **Paket denetimi**: TAMGA oluşturulan paketi yeniden açar, sonra dağıtımın resmî denetim aracına
  (lintian, rpmlint, namcap) kontrol ettirir ve sonucu basit sözcüklerle açıklar.
- **Yapı klasörü**: bitmiş paket yerine elle düzenlenebilecek bir klasör (dosyalar + bilgi fişi);
  sonra paketi oluşturmak için TAMGA'da yeniden açılır.
- **Alien'in diğer seçenekleri**: dosya izinlerini düzeltme, mimariyi seçme, revizyonu 1 artırma.
- **Ayrıntılı mod** (Ayarlar): TAMGA'nın yaptığı her şey seçtiğiniz uçbirimde canlı gösterilir ve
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
  Windows kurulum programı ve taşınabilir sürüm, Windows için TAMGA ile gelecek.
- **Java programını geri alma**: bir paket ya da kurulum programı Java ile yazılmış bir program içeriyorsa,
  TAMGA ana .jar dosyasını, başlangıç sınıfını ve gereken diğer .jar dosyalarını bulur ve hepsini Java kurulu
  her yerde çalışan **tek bir .jar** içinde birleştirir (`tamga jar paket.deb`). Yalnızca Java ile yazılmış
  bir program .jar olabilir.
- **install4j ve IzPack kurulum programları** (birçok Java programının `.sh` dosyaları ve `.jar` kurulum
  programları): içerikleri ancak çalıştırılarak alınabilir. TAMGA bunu **yalnızca sizin onayınızla** yapar (Ayarlar: her seferinde sor
  — varsayılan —, her zaman izin ver ya da asla), pencere açmadan, geçici bir klasörde, yönetici hakları
  olmadan ve **bubblewrap** kuruluysa kapatılmış olarak (salt okunur sistem, İnternet yok, dosyalarınıza
  erişim yok).
- **Komut satırı modu**: `tamga convert paket.deb --to rpm [--install]` (bkz. `tamga --help-cli`).
- **Köktürk runları**: TAMGA çalışırken, Orhun yazısıyla yazılmış *tamga* ve *türük* sözcükleri
  mührün çevresinde parlar. Üstteki run düğmesiyle kendi sözcüklerinizi seçebilirsiniz: TAMGA
  onları sizin için runlarla yazar.

### TAMGA'yı kurun

Kurulum dosyaları deponun [**Releases**](https://github.com/davidharputoglu/tamga/releases)
sayfasından indirilir:

| Dosya | Hangi sistem için | Komut |
|---|---|---|
| `TAMGA-0.1-1.x86_64.rpm` | Fedora, RHEL, openSUSE | `sudo dnf install ./TAMGA-0.1-1.x86_64.rpm` |
| `TAMGA_0.1_amd64.deb` | Debian, Ubuntu, Mint | `sudo apt install ./TAMGA_0.1_amd64.deb` |
| `TAMGA_0.1_amd64.AppImage` | tüm dağıtımlar | `chmod +x TAMGA_0.1_amd64.AppImage && ./TAMGA_0.1_amd64.AppImage` |
| `tamga-0.1-x86_64.sh` | tüm dağıtımlar | `sh tamga-0.1-x86_64.sh` |
| `tamga-0.1-source.tar.gz` | kaynak kod | aşağıdaki « TAMGA'yı derleme » bölümüne bakın |

**ARM işlemciler** (Raspberry Pi, ARM bilgisayarlar) — aynı dosyalar şunlar için de vardır:
- **aarch64 / arm64** (64 bit): `TAMGA_0.1_arm64.deb`, `TAMGA-0.1-1.aarch64.rpm`, `TAMGA_0.1_aarch64.AppImage`, `tamga-0.1-aarch64.sh`
- **armhf** (32 bit): `TAMGA_0.1_armhf.deb`, `TAMGA-0.1-1.armhfp.rpm`, `tamga-0.1-armhf.sh` (AppImage yok)

GitHub'da yayımlanan sürümler glibc 2.35 veya daha yenisini gerektirir
(Debian 12, Ubuntu 22.04, Linux Mint 21, Raspberry Pi OS 12, Fedora 36+, openSUSE, Arch…).

### Kurulum dosyaları nasıl oluşturulur?

GitHub bunları otomatik olarak oluşturur (`.github/workflows/installateurs.yml` dosyası):

1. **Actions** sekmesi → **Installateurs TAMGA** → **Run workflow** düğmesi;
2. ya da bir sürüm etiketi göndererek: `git tag v0.1 && git push origin v0.1`.

Birkaç dakika sonra x86_64, aarch64 ve armhf için .deb, .rpm, AppImage, .sh (TAMGA'nın kendisi tarafından .deb'den üretilir),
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

### Kod düzeni

```
core/          dönüştürme motoru (Rust, arayüzsüz) + tamga-cli aracı
  src/deb.rs, rpm.rs, pacman.rs, shell.rs,
  slack.rs, slp.rs, svr4.rs                 her biçimin okunması/yazılması
  src/install.rs                            doğrudan kurulum
  src/deps.rs, mapping.rs, distro.rs        bağımlılık çevirisi
src-tauri/     masaüstü uygulaması (arayüz ile motor arasındaki köprü)
src/           arayüz (HTML, CSS, JavaScript) ve çeviriler (locales/)
assets/        orijinal logo
```

### Lisans

MIT — bkz. [LICENSE](LICENSE) · Sorumluluk reddi: [DISCLAIMER.md](DISCLAIMER.md) ·
Gizlilik: [PRIVACY.md](PRIVACY.md) (bu iki belge Fransızcadır).
Runlar, [SIL Open Font License 1.1](src/assets/fonts/OFL-NotoSansOldTurkic.txt) lisanslı
Noto Sans Old Turkic yazı tipini kullanır.
