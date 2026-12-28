#!/usr/bin/env python3
"""Guide de la ligne de commande de TAMGA — une seule source pour :
  - docs/CLI.md (anglais, français, turc, dans cet ordre, comme le README) ;
  - les pages de manuel docs/man/tamga.1 (anglais), tamga.fr.1, tamga.tr.1 ;
  - core/src/clihelp.rs (« tamga help <commande> », dans la langue du système).

Utilisation : cd tools && python3 cli_docs.py
"""
import os
import textwrap

LANGS = ["en", "fr", "tr"]

T = {
    "title": {"en": "TAMGA command line", "fr": "TAMGA en ligne de commande", "tr": "Komut satırında TAMGA"},
    "intro": {
        "en": "Everything TAMGA does in its window can also be done in a terminal, with the `tamga` command "
              "(installed with TAMGA). Warnings and errors are shown in your terminal's language, the other messages in French and English. `tamga help <command>` explains one "
              "command in your language, and `man tamga` shows this guide.",
        "fr": "Tout ce que TAMGA fait dans sa fenêtre peut aussi se faire dans un terminal, avec la commande `tamga` "
              "(installée avec TAMGA). Les avertissements et les erreurs s'affichent dans la langue du terminal, les autres messages en français et en anglais. `tamga help <commande>` explique une "
              "commande dans votre langue, et `man tamga` affiche ce guide.",
        "tr": "TAMGA'nın penceresinde yaptığı her şey bir terminalde de `tamga` komutuyla yapılabilir (TAMGA ile birlikte "
              "kurulur). Uyarılar ve hatalar terminalin dilinde, diğer iletiler Fransızca ve İngilizce gösterilir. `tamga help <komut>` bir komutu kendi dilinizde açıklar, "
              "`man tamga` bu kılavuzu gösterir.",
    },
    "commands": {"en": "Commands", "fr": "Commandes", "tr": "Komutlar"},
    "syntax": {"en": "Usage", "fr": "Utilisation", "tr": "Kullanım"},
    "options": {"en": "Options", "fr": "Options", "tr": "Seçenekler"},
    "examples": {"en": "Examples", "fr": "Exemples", "tr": "Örnekler"},
    "global": {"en": "Options for every command", "fr": "Options valables partout", "tr": "Tüm komutlar için seçenekler"},
    "formats": {"en": "Formats", "fr": "Formats", "tr": "Biçimler"},
    "formats_text": {
        "en": "Read: .deb, .rpm, Arch (.pkg.tar.zst…), TAMGA .sh, AppImage, Snap, Flatpak (with the flatpak program), Slackware (.txz .tgz…), tar archives, Stampede .slp, "
              "Solaris .pkg, Java programs (.jar), install4j and IzPack installers (with `--allow-installer`).\n\n"
              "Written (`--to`): `deb`, `rpm`, `arch`, `sh`, `appimage`, `snap`, `flatpak`, `slack`, `tar`, `slp`.\n\n"
              "Snap: « classic » by default (installed with `sudo snap install --dangerous --classic`), or « strict » with `--snap-strict` (installed with `sudo snap install --dangerous`). Flatpak: needs the flatpak program; its base (Freedesktop 25.08, or GNOME 50 for GTK programs, KDE for Qt programs) comes from Flathub when it is installed (`flatpak install --user`).",
        "fr": "Lus : .deb, .rpm, Arch (.pkg.tar.zst…), .sh de TAMGA, AppImage, Snap, Flatpak (avec le programme flatpak), Slackware (.txz .tgz…), archives tar, Stampede .slp, "
              "Solaris .pkg, programmes Java (.jar), installateurs install4j et IzPack (avec `--allow-installer`).\n\n"
              "Écrits (`--to`) : `deb`, `rpm`, `arch`, `sh`, `appimage`, `snap`, `flatpak`, `slack`, `tar`, `slp`.\n\n"
              "Snap : « classique » par défaut (installé avec `sudo snap install --dangerous --classic`), ou « fermé » avec `--snap-strict` (installé avec `sudo snap install --dangerous`). Flatpak : il faut le programme flatpak ; sa base (Freedesktop 25.08, ou GNOME 50 pour les programmes GTK, KDE pour les programmes Qt) vient de Flathub à l'installation (`flatpak install --user`).",
        "tr": "Okunanlar: .deb, .rpm, Arch (.pkg.tar.zst…), TAMGA .sh, AppImage, Snap, Flatpak (flatpak programıyla), Slackware (.txz .tgz…), tar arşivleri, Stampede .slp, "
              "Solaris .pkg, Java programları (.jar), install4j ve IzPack yükleyicileri (`--allow-installer` ile).\n\n"
              "Yazılanlar (`--to`): `deb`, `rpm`, `arch`, `sh`, `appimage`, `snap`, `flatpak`, `slack`, `tar`, `slp`.\n\n"
              "Snap: varsayılan olarak « classic » (`sudo snap install --dangerous --classic` ile kurulur) ya da `--snap-strict` ile « kapalı » (`sudo snap install --dangerous` ile kurulur). Flatpak: flatpak programı gerekir; tabanı (Freedesktop 25.08, GTK programları için GNOME 50, Qt programları için KDE) kurulurken Flathub'dan gelir (`flatpak install --user`).",
    },
    "files": {"en": "Files", "fr": "Fichiers", "tr": "Dosyalar"},
    "files_text": {
        "en": "`~/.config/tamga/settings.json`: settings shared with the window. `~/.cache/tamga/journal.log`: detailed log (`--verbose`).",
        "fr": "`~/.config/tamga/settings.json` : réglages, communs avec la fenêtre. `~/.cache/tamga/journal.log` : journal détaillé (`--verbose`).",
        "tr": "`~/.config/tamga/settings.json`: pencereyle ortak ayarlar. `~/.cache/tamga/journal.log`: ayrıntılı günlük (`--verbose`).",
    },
}

GLOBAL = [
    ("--verbose, -v", {"en": "show everything TAMGA does (also written to ~/.cache/tamga/journal.log)",
                       "fr": "affiche tout ce que fait TAMGA (aussi écrit dans ~/.cache/tamga/journal.log)",
                       "tr": "TAMGA'nın yaptığı her şeyi gösterir (~/.cache/tamga/journal.log'a da yazılır)"}),
    ("--json", {"en": "machine-readable output (analyze, deps, installed, system, update)",
                "fr": "sortie lisible par un programme (analyze, deps, installed, system, update)",
                "tr": "programların okuyabileceği çıktı (analyze, deps, installed, system, update)"}),
    ("--version", {"en": "TAMGA's version", "fr": "version de TAMGA", "tr": "TAMGA'nın sürümü"}),
    ("help [command]", {"en": "general help, or help for one command", "fr": "aide générale, ou aide d'une commande", "tr": "genel yardım ya da bir komutun yardımı"}),
]

# Options de conversion (convert, repack, folder, capture).
CONVERT_OPTS = [
    ("--to <format>", {"en": "format to create: deb, rpm, arch, sh, appimage, snap, flatpak, slack, tar, slp",
                       "fr": "format à créer : deb, rpm, arch, sh, appimage, snap, flatpak, slack, tar, slp",
                       "tr": "oluşturulacak biçim: deb, rpm, arch, sh, appimage, snap, flatpak, slack, tar, slp"}),
    ("--out <folder|file>", {"en": "where to save (several packages: always a folder)",
                             "fr": "où enregistrer (plusieurs paquets : toujours un dossier)",
                             "tr": "nereye kaydedileceği (birden çok paket: her zaman bir klasör)"}),
    ("--distro <auto|debian|fedora|suse|arch|any>", {"en": "target distribution for dependency names (auto: this computer)",
                                                     "fr": "distribution visée pour les noms des dépendances (auto : cet ordinateur)",
                                                     "tr": "bağımlılık adları için hedef dağıtım (auto: bu bilgisayar)"}),
    ("--arch <arch>", {"en": "architecture of the created package: x86_64, aarch64 (Raspberry Pi 64-bit), armv7 (32-bit), i686, riscv64, ppc64le, s390x, noarch",
                       "fr": "architecture du paquet créé : x86_64, aarch64 (Raspberry Pi 64 bits), armv7 (32 bits), i686, riscv64, ppc64le, s390x, noarch",
                       "tr": "oluşturulan paketin mimarisi: x86_64, aarch64 (64 bit Raspberry Pi), armv7 (32 bit), i686, riscv64, ppc64le, s390x, noarch"}),
    ("--name N, --version V, --release R", {"en": "change the package name, version or release",
                                           "fr": "change le nom, la version ou la révision du paquet",
                                           "tr": "paketin adını, sürümünü ya da düzeltme numarasını değiştirir"}),
    ("--bump", {"en": "release + 1", "fr": "révision + 1", "tr": "düzeltme numarası + 1"}),
    ("--compress <gz|xz|bz2|zst|none>", {"en": "compression of tar and Slackware packages", "fr": "compression des archives tar et paquets Slackware", "tr": "tar ve Slackware paketlerinin sıkıştırması"}),
    ("--scripts", {"en": "keep the installation scripts of the original package", "fr": "garde les scripts d'installation du paquet d'origine", "tr": "özgün paketin kurulum betiklerini korur"}),
    ("--online", {"en": "look up dependencies online and bundle the libraries the target lacks",
                  "fr": "cherche les dépendances en ligne et fournit les bibliothèques absentes de la cible",
                  "tr": "bağımlılıkları çevrim içi arar ve hedefte olmayan kütüphaneleri pakete ekler"}),
    ("--no-bundle", {"en": "do not bundle missing libraries", "fr": "ne fournit pas les bibliothèques manquantes", "tr": "eksik kütüphaneleri eklemez"}),
    ("--no-usrmerge", {"en": "keep /bin, /lib… as they are (no move to /usr)", "fr": "garde /bin, /lib… tels quels (pas de passage vers /usr)", "tr": "/bin, /lib… olduğu gibi kalır (/usr'a taşınmaz)"}),
    ("--fixperms", {"en": "clean file permissions and owners", "fr": "remet des droits et propriétaires « propres »", "tr": "dosya izinlerini ve sahiplerini düzeltir"}),
    ("--folder", {"en": "write an editable build folder instead of the package", "fr": "écrit un dossier de construction modifiable au lieu du paquet", "tr": "paket yerine düzenlenebilir bir yapım klasörü yazar"}),
    ("--test", {"en": "check the created package (TAMGA, then lintian, rpmlint or namcap)", "fr": "vérifie le paquet créé (TAMGA, puis lintian, rpmlint ou namcap)", "tr": "oluşturulan paketi denetler (TAMGA, sonra lintian, rpmlint ya da namcap)"}),
    ("--snap-strict", {"en": "Snap: a strict snap (in its sandbox, on the core24 base: the same on every distribution) instead of a classic one; its libraries come from Ubuntu 24.04",
                       "fr": "Snap : un snap fermé (dans son bac à sable, sur la base core24 : pareil sur toutes les distributions) au lieu d'un classique ; ses bibliothèques viennent d'Ubuntu 24.04",
                       "tr": "Snap: classic yerine kapalı bir snap (kendi kum havuzunda, core24 tabanında: tüm dağıtımlarda aynı); kütüphaneleri Ubuntu 24.04'ten gelir"}),
    ("--with-java", {"en": "Java program: include Java (Eclipse Temurin) in the package", "fr": "programme Java : inclut Java (Eclipse Temurin) dans le paquet", "tr": "Java programı: Java'yı (Eclipse Temurin) pakete ekler"}),
    ("--allow-installer", {"en": "allow TAMGA to run an install4j or IzPack installer unattended (temporary folder, no admin rights)",
                           "fr": "autorise TAMGA à lancer un installateur install4j ou IzPack en mode silencieux (dossier temporaire, sans droits administrateur)",
                           "tr": "TAMGA'nın install4j ya da IzPack yükleyicisini sessizce çalıştırmasına izin verir (geçici klasör, yönetici hakkı olmadan)"}),
    ("--install", {"en": "install the created package right away (sudo)", "fr": "installe aussitôt le paquet créé (sudo)", "tr": "oluşturulan paketi hemen kurar (sudo)"}),
]

# Mots des options, traduits (les noms des options eux-mêmes restent les mêmes partout).
PLACEHOLDERS = {
    "<folder|file>": {"fr": "<dossier|fichier>", "tr": "<klasör|dosya>"},
    "<folder>": {"fr": "<dossier>", "tr": "<klasör>"},
    "<format>": {"fr": "<format>", "tr": "<biçim>"},
    "<arch>": {"fr": "<architecture>", "tr": "<mimari>"},
    "<program>": {"fr": "<programme>", "tr": "<program>"},
    "[command]": {"fr": "[commande]", "tr": "[komut]"},
}


def key(k, lang):
    # Une option peut avoir un nom par langue : {"en": "--package NAME", "fr": "--paquet NOM"}.
    if isinstance(k, dict):
        return k.get(lang, k["en"])
    for en, tr in PLACEHOLDERS.items():
        if lang in tr:
            k = k.replace(en, tr[lang])
    return k


def cname(c, lang):
    # Nom de la commande dans cette langue (« follow » en anglais, « suivre » en français).
    return c.get("names", {}).get(lang, c["name"])


def ex(cmd, lang):
    return cmd.get(lang, cmd["en"]) if isinstance(cmd, dict) else cmd


def cell(text):
    # Une barre verticale coupe les tableaux de GitHub, même entre accents graves.
    return text.replace("|", "\\|")


def colon(word, lang):
    return f"{word} :" if lang == "fr" else f"{word}:"


def opt(names):
    return [o for o in CONVERT_OPTS if o[0].split()[0] in names]

CMDS = [
    {
        "name": "convert",
        "syntax": {"en": "tamga convert <package>… --to <format> [options]", "fr": "tamga convert <paquet>… --to <format> [options]", "tr": "tamga convert <paket>… --to <biçim> [seçenekler]"},
        "desc": {"en": "Converts one or more packages (or a build folder) to another format. Dependencies are translated for the target distribution. Also works on Windows (choose the distribution with --distro); there, the package cannot be installed (--install), the build folder (--folder) is not available and an AppImage gets no libraries: TAMGA explains this before converting.",
                 "fr": "Convertit un ou plusieurs paquets (ou un dossier de construction) vers un autre format. Les dépendances sont traduites pour la distribution visée. Marche aussi sous Windows (choisissez la distribution avec --distro) ; là, le paquet ne peut pas être installé (--install), le dossier de construction (--folder) n'est pas disponible et une AppImage n'a pas de bibliothèques : TAMGA l'explique avant de convertir.",
                 "tr": "Bir ya da birden çok paketi (veya bir yapım klasörünü) başka bir biçime dönüştürür. Bağımlılıklar hedef dağıtıma göre çevrilir. Windows'ta da çalışır (dağıtımı --distro ile seçin); orada paket kurulamaz (--install), yapım klasörü (--folder) kullanılamaz ve AppImage'a kütüphane eklenemez: TAMGA bunu dönüştürmeden önce açıklar."},
        "options": CONVERT_OPTS,
        "examples": [
            ("tamga convert app.rpm --to deb", {"en": "an .rpm for Debian, Ubuntu, Linux Mint", "fr": "un .rpm pour Debian, Ubuntu, Linux Mint", "tr": "Debian, Ubuntu, Linux Mint için bir .rpm"}),
            ("tamga convert app.deb --to rpm --install", {"en": "convert, then install", "fr": "convertit, puis installe", "tr": "dönüştürür, sonra kurar"}),
            ("tamga convert a.deb b.deb c.deb --to arch --out packages/", {"en": "several packages at once", "fr": "plusieurs paquets d'un coup", "tr": "birden çok paket bir arada"}),
            ("tamga convert app.deb --to appimage", {"en": "one file that runs everywhere", "fr": "un seul fichier qui se lance partout", "tr": "her yerde çalışan tek bir dosya"}),
            ("tamga convert app.deb --to snap", {"en": "a Snap (classic)", "fr": "un Snap (classique)", "tr": "bir Snap (classic)"}),
            ("tamga convert app.deb --to snap --snap-strict", {"en": "a strict Snap, the same on every distribution", "fr": "un Snap fermé, pareil sur toutes les distributions", "tr": "tüm dağıtımlarda aynı, kapalı bir Snap"}),
            ("tamga convert app.rpm --to flatpak", {"en": "a Flatpak (needs the flatpak program)", "fr": "un Flatpak (il faut le programme flatpak)", "tr": "bir Flatpak (flatpak programı gerekir)"}),
            ("tamga convert script-tools.rpm --to deb --arch aarch64", {"en": "for a Raspberry Pi in 64-bit mode (programs without compiled code)", "fr": "pour un Raspberry Pi en 64 bits (programmes sans code compilé)", "tr": "64 bit kipte bir Raspberry Pi için (derlenmiş kod içermeyen programlar)"}),
            ("tamga convert my-folder/ --to deb", {"en": "a build folder converts back", "fr": "un dossier de construction se reconvertit", "tr": "bir yapım klasörü yeniden dönüştürülür"}),
        ],
    },
    {
        "name": "analyze",
        "syntax": {"en": "tamga analyze <package> [--json]", "fr": "tamga analyze <paquet> [--json]", "tr": "tamga analyze <paket> [--json]"},
        "desc": {"en": "Shows what a package contains: name, version, architecture, files, programs, libraries used, minimum glibc, declared dependencies.",
                 "fr": "Montre ce que contient un paquet : nom, version, architecture, fichiers, programmes, bibliothèques utilisées, glibc minimale, dépendances déclarées.",
                 "tr": "Bir paketin içeriğini gösterir: ad, sürüm, mimari, dosyalar, programlar, kullanılan kütüphaneler, en düşük glibc, belirtilen bağımlılıklar."},
        "options": [], "examples": [("tamga analyze app.AppImage", {"en": "also works for AppImages, without running them", "fr": "marche aussi pour les AppImage, sans les lancer", "tr": "AppImage'lar için de, onları çalıştırmadan çalışır"})],
    },
    {
        "name": "deps",
        "syntax": {"en": "tamga deps <package> --to <format> [--distro …] [--online] [--json]", "fr": "tamga deps <paquet> --to <format> [--distro …] [--online] [--json]", "tr": "tamga deps <paket> --to <biçim> [--distro …] [--online] [--json]"},
        "desc": {"en": "Lists the dependencies the converted package will need, and which ones are installed, available or missing.",
                 "fr": "Liste les dépendances dont le paquet converti aura besoin, et lesquelles sont installées, disponibles ou introuvables.",
                 "tr": "Dönüştürülen paketin ihtiyaç duyacağı bağımlılıkları ve hangilerinin kurulu, bulunabilir ya da eksik olduğunu listeler."},
        "options": opt(["--to", "--distro", "--online"]), "examples": [("tamga deps app.rpm --to deb --online", {"en": "", "fr": "", "tr": ""})],
    },
    {
        "name": "install",
        "syntax": {"en": "tamga install <packages|folder|archive>… [--yes]", "fr": "tamga install <paquets|dossier|archive>… [--yes]", "tr": "tamga install <paketler|klasör|arşiv>… [--yes]"},
        "desc": {"en": "Installs several packages at once, with a single command of the package manager (apt, dnf, zypper, pacman), which takes care of their order and of the dependencies between them. Give a folder (sub-folders included), files, or directly a .tar.gz / .zip archive that contains packages. Packages that are not in this system's format are converted first.",
                 "fr": "Installe plusieurs paquets d'un coup, avec une seule commande du gestionnaire de paquets (apt, dnf, zypper, pacman), qui s'occupe de leur ordre et des dépendances entre eux. Donnez un dossier (sous-dossiers compris), des fichiers, ou directement une archive .tar.gz / .zip qui contient des paquets. Les paquets qui ne sont pas au format du système sont d'abord convertis.",
                 "tr": "Birden çok paketi tek seferde, paket yöneticisinin (apt, dnf, zypper, pacman) tek bir komutuyla kurar; sıralarını ve aralarındaki bağımlılıkları o halleder. Bir klasör (alt klasörler dahil), dosyalar ya da doğrudan paket içeren bir .tar.gz / .zip arşivi verin. Sistemin biçiminde olmayan paketler önce dönüştürülür."},
        "options": [("--yes, -y", {"en": "do not ask before installing", "fr": "ne demande pas avant d'installer", "tr": "kurmadan önce sormaz"})],
        "examples": [
            ("tamga install LibreOffice_25.8_Linux_x86-64_deb/DEBS/", {"en": "every .deb of a folder", "fr": "tous les .deb d'un dossier", "tr": "bir klasördeki tüm .deb'ler"}),
            ("tamga install LibreOffice_25.8_Linux_x86-64_deb.tar.gz", {"en": "directly from the downloaded archive", "fr": "directement depuis l'archive téléchargée", "tr": "doğrudan indirilen arşivden"}),
            ("tamga install *.rpm", {"en": "on Linux Mint: converted to .deb, then installed together", "fr": "sous Linux Mint : convertis en .deb, puis installés ensemble", "tr": "Linux Mint'te: .deb'e dönüştürülür, sonra birlikte kurulur"}),
        ],
    },
    {
        "name": "installed",
        "syntax": {"en": "tamga installed [text] [--json]", "fr": "tamga installed [texte] [--json]", "tr": "tamga installed [metin] [--json]"},
        "desc": {"en": "Lists the software installed on this computer: from the package manager (dpkg, rpm, pacman) and from TAMGA .sh installers (★: in the applications menu). On Windows: the \"Apps\" list, with each program's folder.",
                 "fr": "Liste les logiciels installés sur cet ordinateur : ceux du gestionnaire de paquets (dpkg, rpm, pacman) et ceux des installateurs .sh de TAMGA (★ : dans le menu des applications). Sous Windows : la liste « Applications », avec le dossier de chaque programme.",
                 "tr": "Bu bilgisayarda kurulu yazılımları listeler: paket yöneticisinden (dpkg, rpm, pacman) ve TAMGA .sh yükleyicilerinden gelenler (★: uygulama menüsünde). Windows'ta: her programın klasörüyle « Uygulamalar » listesi."},
        "options": [], "examples": [("tamga installed office", {"en": "only those whose name or summary contains « office »", "fr": "seulement ceux dont le nom ou le résumé contient « office »", "tr": "yalnızca adı ya da özeti « office » içerenler"})],
    },
    {
        "name": "repack",
        "syntax": {"en": "tamga repack <software> [--to <format>] [--out …] [convert options]", "fr": "tamga repack <logiciel> [--to <format>] [--out …] [options de convert]", "tr": "tamga repack <yazılım> [--to <biçim>] [--out …] [convert seçenekleri]"},
        "desc": {"en": "Rebuilds the installation file of installed software from its files on disk (changed settings included), its information and its scripts. By default in its own format (.deb on Debian, Ubuntu, Linux Mint; .rpm on Fedora, openSUSE…), or another one with --to. Nothing is changed on the computer. Programs installed with `make install` or another script are not known to the system: use `tamga capture`.",
                 "fr": "Refait le fichier d'installation d'un logiciel installé à partir de ses fichiers sur le disque (réglages modifiés compris), de ses informations et de ses scripts. Par défaut dans son format (.deb sous Debian, Ubuntu, Linux Mint ; .rpm sous Fedora, openSUSE…), ou un autre avec --to. Rien n'est modifié sur l'ordinateur. Les programmes installés par `make install` ou un autre script ne sont pas connus du système : utilisez `tamga capture`.",
                 "tr": "Kurulu bir yazılımın kurulum dosyasını diskteki dosyalarından (değiştirilmiş ayarlar dahil), bilgilerinden ve betiklerinden yeniden oluşturur. Varsayılan olarak kendi biçiminde (Debian, Ubuntu, Linux Mint'te .deb; Fedora, openSUSE'de .rpm…) ya da --to ile başka bir biçimde. Bilgisayarda hiçbir şey değiştirilmez. `make install` ya da başka bir betikle kurulan programları sistem bilmez: `tamga capture` kullanın."},
        "options": opt(["--to", "--out", "--arch"]),
        "examples": [
            ("tamga repack gimp", {"en": "gimp_….deb in the Downloads folder", "fr": "gimp_….deb dans le dossier Téléchargements", "tr": "İndirilenler klasöründe gimp_….deb"}),
            ("tamga repack gimp --to appimage", {"en": "the same program as an AppImage", "fr": "le même programme en AppImage", "tr": "aynı program AppImage olarak"}),
            ("tamga repack tamga:monappli --to deb", {"en": "a program installed by a TAMGA .sh", "fr": "un programme installé par un .sh de TAMGA", "tr": "bir TAMGA .sh'i ile kurulmuş bir program"}),
        ],
    },
    {
        "name": "folder",
        "syntax": {"en": "tamga folder <program folder> [--to <format>] [--name N] [--version V] [--exe program] [--title T] [--dest /path] [--out …]",
                   "fr": "tamga folder <dossier du programme> [--to <format>] [--name N] [--version V] [--exe programme] [--title T] [--dest /chemin] [--out …]",
                   "tr": "tamga folder <program klasörü> [--to <biçim>] [--name N] [--version V] [--exe program] [--title T] [--dest /yol] [--out …]"},
        "desc": {"en": "Makes a package from a program that lives entirely in one folder (an unpacked game or program). Installed, it goes back to the same place if it was already in /opt or /usr/local, otherwise to /opt/<name> (or where --dest says), with a command in /usr/bin and its menu entry with its icon.",
                 "fr": "Fait un paquet d'un programme rangé tout entier dans un dossier (un jeu ou un logiciel décompressé). Une fois installé, il retrouve le même endroit s'il était déjà dans /opt ou /usr/local, sinon il va dans /opt/<nom> (ou là où dit --dest), avec une commande dans /usr/bin et son entrée de menu avec son icône.",
                 "tr": "Tamamı tek bir klasörde duran bir programdan (açılmış bir oyun ya da yazılım) paket yapar. Kurulunca, zaten /opt ya da /usr/local içindeyse aynı yere döner, yoksa /opt/<ad>'a (ya da --dest'in gösterdiği yere) gider; /usr/bin'de bir komut ve simgesiyle menü girişi eklenir."},
        "options": opt(["--to", "--out"]) + [
            ("--exe <program>", {"en": "program to start (relative to the folder)", "fr": "programme à lancer (relatif au dossier)", "tr": "başlatılacak program (klasöre göre)"}),
            ("--title T", {"en": "name shown in the menu", "fr": "nom affiché dans le menu", "tr": "menüde görünen ad"}),
            ("--dest <folder>", {"en": "where the program goes once installed (default: same place, or /opt/<name>)", "fr": "où va le programme une fois installé (par défaut : même endroit, ou /opt/<nom>)", "tr": "kurulduktan sonra programın gideceği yer (varsayılan: aynı yer ya da /opt/<ad>)"}),
        ],
        "examples": [("tamga folder ~/Jeux/SuperJeu-2.1", {"en": "superjeu_2.1-1_amd64.deb (version read from the folder name)", "fr": "superjeu_2.1-1_amd64.deb (version lue dans le nom du dossier)", "tr": "superjeu_2.1-1_amd64.deb (sürüm klasör adından okunur)"})],
    },
    {
        "name": "capture",
        "syntax": {"en": "tamga capture <source folder|script.sh|link> [--install] [--build \"command\"] [--run \"command\"] [--to <format>] [--name N] [--version V] [--out …]",
                   "fr": "tamga capture <dossier de code source|script.sh|lien> [--install] [--build \"commande\"] [--run \"commande\"] [--to <format>] [--name N] [--version V] [--out …]",
                   "tr": "tamga capture <kaynak kod klasörü|betik.sh|bağlantı> [--install] [--build \"komut\"] [--run \"komut\"] [--to <biçim>] [--name N] [--version V] [--out …]"},
        "desc": {"en": "Captured installation, like checkinstall. The build command (--build, e.g. `./configure --prefix=/usr && make`) runs as you. The install command (--run, e.g. `make install` or `sh ./install.sh`) runs as administrator in a copy of the system set aside (overlayfs): nothing is really installed. TAMGA keeps the NEW files it would have added and makes a real package of them, which can be installed and removed cleanly. Files already on the system (e.g. /etc/hosts) are never taken. TAMGA reads the project's own files to find the commands, its name and its version: autotools (configure, configure.ac, autogen.sh), CMake, Meson, Makefile, Python (pyproject.toml, setup.py, requirements.txt), npm (package.json with \"bin\"), Electron (electron-builder), Cargo (Rust), Go, qmake (Qt), SCons, install.sh; Gradle and Maven build a .jar that TAMGA then packages like any Java program. For other projects, it takes the commands written in INSTALL, README or BUILDING (following the \"cd\" between them). It says which build tools are missing, and which system packages the documentation asks for.",
                 "fr": "Installation capturée, comme checkinstall. La préparation (--build, par ex. `./configure --prefix=/usr && make`) est lancée en tant que vous. L'installation (--run, par ex. `make install` ou `sh ./install.sh`) est lancée en administrateur dans une copie du système mise à l'écart (overlayfs) : rien n'est installé pour de vrai. TAMGA garde les fichiers NOUVEAUX qu'elle aurait posés et en fait un vrai paquet, qui s'installe et se désinstalle proprement. Les fichiers déjà présents sur le système (ex. /etc/hosts) ne sont jamais repris. TAMGA lit les fichiers du projet pour trouver les commandes, son nom et sa version : autotools (configure, configure.ac, autogen.sh), CMake, Meson, Makefile, Python (pyproject.toml, setup.py, requirements.txt), npm (package.json avec « bin »), Electron (electron-builder), Cargo (Rust), Go, qmake (Qt), SCons, install.sh ; Gradle et Maven fabriquent un .jar que TAMGA empaquette ensuite comme tout programme Java. Pour les autres projets, il reprend les commandes écrites dans INSTALL, README ou BUILDING (en suivant les « cd » entre elles). Il dit quels outils de fabrication manquent, et quels paquets du système la documentation demande.",
                 "tr": "checkinstall gibi kaydedilmiş kurulum. Hazırlık komutu (--build, örn. `./configure --prefix=/usr && make`) sizin adınıza çalışır. Kurulum komutu (--run, örn. `make install` ya da `sh ./install.sh`) sistemin kenara ayrılmış bir kopyasında (overlayfs) yönetici olarak çalışır: gerçekte hiçbir şey kurulmaz. TAMGA koyacağı YENİ dosyaları alır ve temizce kurulup kaldırılabilen gerçek bir paket yapar. Sistemde zaten bulunan dosyalar (örn. /etc/hosts) asla alınmaz. TAMGA komutları, adı ve sürümü bulmak için projenin kendi dosyalarını okur: autotools (configure, configure.ac, autogen.sh), CMake, Meson, Makefile, Python (pyproject.toml, setup.py, requirements.txt), npm (« bin » içeren package.json), Electron (electron-builder), Cargo (Rust), Go, qmake (Qt), SCons, install.sh; Gradle ve Maven bir .jar üretir, TAMGA onu her Java programı gibi paketler. Diğer projelerde INSTALL, README ya da BUILDING içinde yazan komutları alır (aralarındaki « cd »leri izleyerek). Hangi derleme araçlarının eksik olduğunu ve belgelerin hangi sistem paketlerini istediğini söyler."},
        "options": opt(["--to", "--out"]) + [
            ("--build \"…\"", {"en": "build command (run as you)", "fr": "commande de préparation (lancée en tant que vous)", "tr": "hazırlık komutu (sizin adınıza)"}),
            ("--run \"…\"", {"en": "install command (captured)", "fr": "commande d'installation (capturée)", "tr": "kurulum komutu (kaydedilir)"}),
            ("--install", {"en": "install right away, all in one go and with one password: missing tools, build, package for this computer (kept in Downloads), installation", "fr": "installer tout de suite, en une fois et avec un seul mot de passe : outils manquants, fabrication, paquet pour cet ordinateur (gardé dans Téléchargements), installation", "tr": "hemen kur, tek seferde ve tek parolayla: eksik araçlar, derleme, bu bilgisayar için paket (İndirilenler'de saklanır), kurulum"}),
            ("--json", {"en": "only show what TAMGA understood of the project (commands, name, version, missing tools, documentation), without running anything", "fr": "seulement montrer ce que TAMGA a compris du projet (commandes, nom, version, outils manquants, documentation), sans rien lancer", "tr": "yalnızca TAMGA'nın projeden anladıklarını göster (komutlar, ad, sürüm, eksik araçlar, belgeler), hiçbir şey çalıştırmadan"}),
        ],
        "examples": [
            ("tamga capture ~/src/hello-2.12.1", {"en": "configure, make, then make install captured → hello_2.12.1-1_amd64.deb", "fr": "configure, make, puis make install capturé → hello_2.12.1-1_amd64.deb", "tr": "configure, make, sonra kaydedilen make install → hello_2.12.1-1_amd64.deb"}),
            ("tamga capture monappli-1.4-installer.sh --to rpm", {"en": "a home-made installer script", "fr": "un script d'installation « maison »", "tr": "« ev yapımı » bir kurulum betiği"}),
            ("tamga capture https://github.com/junegunn/fzf --install", {"en": "a link: TAMGA downloads the latest published version, installs Go, builds fzf, makes the package and installs it (one password)", "fr": "un lien : TAMGA télécharge la dernière version publiée, installe Go, fabrique fzf, fait le paquet et l'installe (un seul mot de passe)", "tr": "bir bağlantı: TAMGA yayımlanan son sürümü indirir, Go'yu kurar, fzf'yi derler, paketi yapar ve kurar (tek parola)"}),
            ("tamga capture ~/src/hexyl", {"en": "a Rust program (Cargo.toml): cargo build, then its programs installed in /usr/bin", "fr": "un programme Rust (Cargo.toml) : cargo build, puis ses programmes installés dans /usr/bin", "tr": "bir Rust programı (Cargo.toml): cargo build, sonra programları /usr/bin içine kurulur"}),
        ],
    },
    {
        "name": "port",
        "syntax": {"en": "tamga port start | finish [--out E:\\] [--name N] [--exe X.exe] | list E:\\",
                   "fr": "tamga port start | finish [--out E:\\] [--name N] [--exe X.exe] | list E:\\",
                   "tr": "tamga port start | finish [--out E:\\] [--name N] [--exe X.exe] | list E:\\"},
        "desc": {"en": "Windows only. TamgaPort: makes a Windows program portable, on a USB drive. \"start\" notes the state of Windows; you then install the program as usual; \"finish\" finds what changed (its folder, its main program, its settings, its registry keys) and, with --out, puts it on the drive with the TamgaPort.exe menu. On any PC, the menu (or TamgaPort.exe \"<program>\") starts the program: its settings come from the drive and go back there when it closes, and the PC gets back what it had before. Programs that need a driver, a Windows service or an activation tied to the PC cannot become portable.",
                 "fr": "Windows seulement. TamgaPort : rend un programme Windows portable, sur une clé USB. « start » note l'état de Windows ; installez ensuite le programme comme d'habitude ; « finish » trouve ce qui a changé (son dossier, son programme principal, ses réglages, ses clés du registre) et, avec --out, le range sur la clé avec le menu TamgaPort.exe. Sur n'importe quel PC, le menu (ou TamgaPort.exe « <programme> ») lance le programme : ses réglages viennent de la clé et y retournent à sa fermeture, et le PC retrouve ce qu'il avait avant. Les programmes qui ont besoin d'un pilote, d'un service Windows ou d'une activation liée au PC ne peuvent pas devenir portables.",
                 "tr": "Yalnızca Windows. TamgaPort: bir Windows programını USB bellekte taşınabilir yapar. « start » Windows'un durumunu not eder; sonra programı her zamanki gibi kurun; « finish » nelerin değiştiğini (klasörünü, ana programını, ayarlarını, kayıt defteri anahtarlarını) bulur ve --out ile TamgaPort.exe menüsüyle birlikte belleğe koyar. Herhangi bir bilgisayarda menü (ya da TamgaPort.exe « <program> ») programı başlatır: ayarları bellekten gelir ve program kapanınca oraya döner, bilgisayar da önceki hâlini geri alır. Sürücü, Windows hizmeti ya da bilgisayara bağlı etkinleştirme gerektiren programlar taşınabilir olamaz."},
        "options": [
            ("--out E:\\", {"en": "the USB drive (or a folder): TamgaPort\\<program> and TamgaPort.exe are written there", "fr": "la clé USB (ou un dossier) : TamgaPort\\<programme> et TamgaPort.exe y sont écrits", "tr": "USB bellek (ya da bir klasör): TamgaPort\\<program> ve TamgaPort.exe oraya yazılır"}),
            ("--name N", {"en": "name of the portable program (default: the one Windows shows)", "fr": "nom du programme portable (par défaut : celui que montre Windows)", "tr": "taşınabilir programın adı (varsayılan: Windows'un gösterdiği)"}),
            ("--exe X.exe", {"en": "program to start, if not the one of its shortcut", "fr": "programme à lancer, si ce n'est pas celui de son raccourci", "tr": "başlatılacak program, kısayolundaki değilse"}),
        ],
        "examples": [
            ("tamga port start", {"en": "then install the program as usual", "fr": "puis installez le programme comme d'habitude", "tr": "sonra programı her zamanki gibi kurun"}),
            ("tamga port finish --out E:\\", {"en": "→ E:\\TamgaPort\\Notepad++\\ and E:\\TamgaPort.exe", "fr": "→ E:\\TamgaPort\\Notepad++\\ et E:\\TamgaPort.exe", "tr": "→ E:\\TamgaPort\\Notepad++\\ ve E:\\TamgaPort.exe"}),
        ],
    },
    {
        "name": "repair",
        "aliases": ["reparer", "réparer"],
        "syntax": {"en": "tamga repair <package.deb|.rpm|.pkg.tar.zst> … [--distro D] [--out folder] [--online] [--install]",
                   "fr": "tamga repair <paquet.deb|.rpm|.pkg.tar.zst> … [--distro D] [--out dossier] [--online] [--install]",
                   "tr": "tamga repair <paket.deb|.rpm|.pkg.tar.zst> … [--distro D] [--out klasör] [--online] [--install]"},
        "desc": {"en": "Repairs a package that forgot some of its dependencies (\"reparer\" also works): its program uses a library, but the package does not ask for it, so the program does not start (for example a .deb that needs libasound2 without declaring it). TAMGA reads the libraries the programs really use, keeps the package's own dependencies, and adds only the missing ones; on Debian, Ubuntu or Kali it asks apt which packages the declared dependencies already bring in. The package keeps its format, its files and its scripts; its revision goes up by one so that it replaces the damaged one already installed. Only .deb, .rpm and Arch packages declare dependencies.",
                 "fr": "Répare un paquet qui a oublié certaines de ses dépendances (« reparer » marche aussi) : son programme utilise une bibliothèque que le paquet ne demande pas, et ne démarre pas (par exemple un .deb qui a besoin de libasound2 sans le dire). TAMGA lit les bibliothèques réellement utilisées par les programmes, garde les dépendances du paquet et n'ajoute que celles qui manquent ; sur Debian, Ubuntu ou Kali, il demande à apt ce qu'apportent déjà les dépendances déclarées. Le paquet garde son format, ses fichiers et ses scripts ; sa révision augmente de un pour qu'il remplace celui, abîmé, qui est déjà installé. Seuls les paquets .deb, .rpm et Arch déclarent des dépendances.",
                 "tr": "Bazı bağımlılıklarını unutmuş bir paketi onarır (« reparer » da çalışır): programı, paketin istemediği bir kütüphaneyi kullanır ve başlamaz (örneğin libasound2'ye ihtiyaç duyup bunu belirtmeyen bir .deb). TAMGA programların gerçekten kullandığı kütüphaneleri okur, paketin kendi bağımlılıklarını korur ve yalnızca eksik olanları ekler; Debian, Ubuntu ya da Kali'de bildirilen bağımlılıkların zaten neler getirdiğini apt'ye sorar. Paket biçimini, dosyalarını ve betiklerini korur; zaten kurulu olan bozuk paketin yerini alması için revizyonu bir artar. Yalnızca .deb, .rpm ve Arch paketleri bağımlılık bildirir."},
        "options": opt(["--distro", "--out", "--online", "--install"]),
        "examples": [
            ("tamga repair Freebuff-0_0_211-linux-amd64.deb", {"en": "adds libasound2t64, libgbm1… → freebuff_0.0.211-1_amd64.deb", "fr": "ajoute libasound2t64, libgbm1… → freebuff_0.0.211-1_amd64.deb", "tr": "libasound2t64, libgbm1… ekler → freebuff_0.0.211-1_amd64.deb"}),
            ("tamga repair monappli.rpm --install", {"en": "repair, then install with dnf or zypper", "fr": "réparer, puis installer avec dnf ou zypper", "tr": "onar, sonra dnf ya da zypper ile kur"}),
        ],
    },
    {
        "name": "appimages",
        "aliases": [],
        "names": {"en": "appimages", "fr": "appimages", "tr": "appimages"},
        "syntax": {"en": "tamga appimages [list | check | update [FILE…] | restore FILE | remove-old FILE | source FILE https://github.com/… | folder PATH] [--json]",
                   "fr": "tamga appimages [liste | verifier | maj [FICHIER…] | ancienne FICHIER | corbeille FICHIER | source FICHIER https://github.com/… | dossier CHEMIN] [--json]",
                   "tr": "tamga appimages [list | check | update [DOSYA…] | restore DOSYA | remove-old DOSYA | source DOSYA https://github.com/… | folder YOL] [--json]"},
        "desc": {"en": "Updates your AppImages (the French words also work: \"liste\", \"verifier\", \"maj\"…). TAMGA looks in AppImageLauncher's folder (and the folders it watches, read in ~/.config/appimagelauncher.cfg), ~/Applications, ~/AppImages, Downloads, Desktop, ~/.local/bin, ~/bin, /opt and the folders you add. Many AppImages say where their new versions appear (zsync or GitHub releases); for the others, give the GitHub project with \"source\". TAMGA compares the file's checksum with the latest version's, downloads the new one, checks it, and puts it in place of the old one — same folder, same name, so menu shortcuts keep working. The old version is kept aside: \"restore\" brings it back, \"remove-old\" sends it to the Trash.",
                 "fr": "Met à jour vos AppImage (les mots anglais marchent aussi : « list », « check », « update »…). TAMGA regarde dans le dossier d'AppImageLauncher (et les dossiers qu'il surveille, lus dans ~/.config/appimagelauncher.cfg), ~/Applications, ~/AppImages, Téléchargements, Bureau, ~/.local/bin, ~/bin, /opt et les dossiers que vous ajoutez. Beaucoup d'AppImage disent où paraissent leurs nouvelles versions (zsync ou versions GitHub) ; pour les autres, donnez le projet GitHub avec « source ». TAMGA compare l'empreinte du fichier avec celle de la dernière version, télécharge la nouvelle, la vérifie et la met à la place de l'ancienne — même dossier, même nom : les raccourcis du menu marchent toujours. L'ancienne version est gardée de côté : « ancienne » la remet, « corbeille » la met à la Corbeille.",
                 "tr": "AppImage'larınızı günceller (Fransızca sözcükler de çalışır: « liste », « verifier », « maj »…). TAMGA AppImageLauncher'ın klasörüne (ve izlediği klasörlere, ~/.config/appimagelauncher.cfg dosyasından okunur), ~/Applications, ~/AppImages, İndirilenler, Masaüstü, ~/.local/bin, ~/bin, /opt ve eklediğiniz klasörlere bakar. Birçok AppImage yeni sürümlerinin nerede çıktığını söyler (zsync ya da GitHub sürümleri); diğerleri için « source » ile GitHub projesini verin. TAMGA dosyanın özetini son sürümünkiyle karşılaştırır, yenisini indirir, doğrular ve eskisinin yerine koyar — aynı klasör, aynı ad: menü kısayolları çalışmaya devam eder. Eski sürüm bir kenarda saklanır: « restore » onu geri getirir, « remove-old » Çöp'e taşır."},
        "options": [
            ({"en": "--json", "fr": "--json", "tr": "--json"}, {"en": "with list and check: machine-readable result", "fr": "avec liste et verifier : résultat lisible par un programme", "tr": "list ve check ile: programların okuyabileceği sonuç"}),
        ],
        "examples": [
            ({"en": "tamga appimages check", "fr": "tamga appimages verifier"}, {"en": "which AppImages have a new version", "fr": "quelles AppImage ont une nouvelle version", "tr": "hangi AppImage'ların yeni sürümü var"}),
            ({"en": "tamga appimages update", "fr": "tamga appimages maj"}, {"en": "update all of them (the old versions are kept aside)", "fr": "toutes les mettre à jour (les anciennes versions sont gardées de côté)", "tr": "hepsini güncelle (eski sürümler bir kenarda saklanır)"}),
            ({"en": "tamga appimages source Obsidian-1.7.7.AppImage https://github.com/obsidianmd/obsidian-releases", "fr": "tamga appimages source Obsidian-1.7.7.AppImage https://github.com/obsidianmd/obsidian-releases"}, {"en": "tell TAMGA where an AppImage's updates appear", "fr": "dire à TAMGA où paraissent les mises à jour d'une AppImage", "tr": "TAMGA'ya bir AppImage'ın güncellemelerinin nerede çıktığını söyle"}),
        ],
    },
    {
        "name": "disque",
        "aliases": ["disc"],
        "names": {"en": "disc", "fr": "disque", "tr": "disc"},
        "syntax": {"en": "tamga disc drives | speeds [--drive ID] | burn <files or folders…> [--drive ID] [--name NAME] [--add | --erase] [--no-close] [--speed 16x] [--test | --test-only] [--verify] [--copies N] [--yes] | burn-image <image> [--drive ID] [--erase] [--no-close] [--speed 16x] [--test | --test-only] [--verify] [--copies N] [--yes] | audio-cd <tracks or folders…> [--pause N] [--title T] [--artist A] [--no-cd-text] [--list] [--drive ID] [--erase] [--speed 16x] [--test] [--copies N] [--yes] | dvd-video <videos or folders…> [--ntsc] [--normal-quality] [--chapters N] [--title T] [--subtitles-on] [--iso FILE.iso] [--list] [--drive ID] [--erase] [--speed 8x] [--test] [--verify] [--copies N] [--yes] | vcd | svcd | cvd <videos or folders…> [--ntsc] [--normal-quality] [--title T] [--image FILE.cue] [--list] [--drive ID] [--erase] [--speed 16x] [--test] [--copies N] [--yes] | divx | mkv | hevc | mp4 <videos or folders…> [--normal-quality] [--title T] [--folder FOLDER] [--list] [--drive ID] [--erase] [--speed 16x] [--test] [--verify] [--copies N] [--yes] | erase [--drive ID] [--full] [--yes] | copy [--drive ID] [--out FILE.iso] | image <image> | convert <image> [--out FILE] | iso <folder> [--name NAME] [--out FILE.iso] [--yes]",
                   "fr": "tamga disque lecteurs | vitesses [--graveur ID] | graver <fichiers ou dossiers…> [--graveur ID] [--nom NOM] [--ajouter | --effacer] [--ne-pas-cloturer] [--vitesse 16x] [--essai | --essai-seul] [--verifier] [--copies N] [--oui] | graver-image <image> [--graveur ID] [--effacer] [--ne-pas-cloturer] [--vitesse 16x] [--essai | --essai-seul] [--verifier] [--copies N] [--oui] | cd-audio <morceaux ou dossiers…> [--pause N] [--titre T] [--artiste A] [--sans-titres] [--liste] [--graveur ID] [--effacer] [--vitesse 16x] [--essai] [--copies N] [--oui] | dvd-video <vidéos ou dossiers…> [--ntsc] [--qualite-normale] [--chapitres N] [--titre T] [--sous-titres-affiches] [--iso FICHIER.iso] [--liste] [--graveur ID] [--effacer] [--vitesse 8x] [--essai] [--verifier] [--copies N] [--oui] | vcd | svcd | cvd <vidéos ou dossiers…> [--ntsc] [--qualite-normale] [--titre T] [--image FICHIER.cue] [--liste] [--graveur ID] [--effacer] [--vitesse 16x] [--essai] [--copies N] [--oui] | divx | mkv | hevc | mp4 <vidéos ou dossiers…> [--qualite-normale] [--titre T] [--dossier DOSSIER] [--liste] [--graveur ID] [--effacer] [--vitesse 16x] [--essai] [--verifier] [--copies N] [--oui] | effacer [--graveur ID] [--complet] [--oui] | copier [--lecteur ID] [--out FICHIER.iso] | image <image> | convertir <image> [--out FICHIER] | iso <dossier> [--nom NOM] [--out FICHIER.iso] [--oui]",
                   "tr": "tamga disc drives | speeds [--drive KİMLİK] | burn <dosyalar ya da klasörler…> [--drive KİMLİK] [--name AD] [--add | --erase] [--no-close] [--speed 16x] [--test | --test-only] [--verify] [--copies N] [--yes] | burn-image <kalıp> [--drive KİMLİK] [--erase] [--no-close] [--speed 16x] [--test | --test-only] [--verify] [--copies N] [--yes] | audio-cd <parçalar ya da klasörler…> [--pause N] [--title T] [--artist A] [--no-cd-text] [--list] [--drive KİMLİK] [--erase] [--speed 16x] [--test] [--copies N] [--yes] | dvd-video <videolar ya da klasörler…> [--ntsc] [--normal-quality] [--chapters N] [--title T] [--subtitles-on] [--iso DOSYA.iso] [--list] [--drive KİMLİK] [--erase] [--speed 8x] [--test] [--verify] [--copies N] [--yes] | vcd | svcd | cvd <videolar ya da klasörler…> [--ntsc] [--normal-quality] [--title T] [--image DOSYA.cue] [--list] [--drive KİMLİK] [--erase] [--speed 16x] [--test] [--copies N] [--yes] | divx | mkv | hevc | mp4 <videolar ya da klasörler…> [--normal-quality] [--title T] [--folder KLASÖR] [--list] [--drive KİMLİK] [--erase] [--speed 16x] [--test] [--verify] [--copies N] [--yes] | erase [--drive KİMLİK] [--full] [--yes] | copy [--drive KİMLİK] [--out DOSYA.iso] | image <kalıp> | convert <kalıp> [--out DOSYA] | iso <klasör> [--name AD] [--out DOSYA.iso] [--yes]"},
        "desc": {"en": "Burn and copy (the French words also work: \"tamga disque\", \"--nom\"…). \"iso\" makes an ISO image of a folder: one .iso file holding the whole folder, to burn later, put on a USB drive or open in a virtual machine; the folder is not changed. Linux: ISO 9660 level 3 (files over 4 GB), Rock Ridge and Joliet, made by xorriso (installed with --yes if missing). Windows: ISO 9660 and UDF, made by IMAPI2, which comes with Windows. TAMGA says the smallest disc the image fits on (CD, DVD, Blu-ray…). \"drives\" lists the CD, DVD and Blu-ray burners and the disc in each. \"burn\" burns files and folders to a data disc (CD, DVD, Blu-ray) readable by every computer, then ejects it; without --drive, TAMGA takes the burner holding a blank disc. A rewritable disc that already holds files is only erased with --erase. The disc is closed at the end (nothing more can be added, it reads everywhere), unless --no-close: it then stays open, and --add later adds files to it (those already burned stay). \"burn-image\" (or \"burn-iso\") burns a disc image as it is: .iso (a Linux distribution, a backup…), and the images of other programs: .cue/.bin (CDRWIN, ImgBurn), .nrg (Nero), .ccd/.img (CloneCD), .toc (cdrdao), .mds/.mdf (Alcohol 120%), .cdi (DiscJuggler), .isz (UltraISO), .daa (PowerISO), .gbi (gBurner), .uif (MagicISO), .mdx (DAEMON Tools, Alcohol 2.0) — --password for a protected one —, .ecm, .chd (MAME), .c2d (Roxio), .cif (Easy CD Creator), .b5t/.b6t (BlindWrite), .cso (PSP), and the same images compressed in .gz or .xz (.iso.gz, .bin.xz…). A disc of files is burned like an ISO image; an audio CD, a mixed CD, a Video CD or a game disc is burned onto a CD in one go, sector by sector (Linux: cdrdao, installed with --yes if missing; Windows: audio CDs only, with IMAPI2). Burn options, like Nero: --speed (\"speeds\" lists those the burner accepts with the disc in it), --test (a test first with the laser off, nothing written; Linux, CD-R/RW and DVD-R/RW), --verify (the disc read back and compared after burning), --copies N (TAMGA waits for each blank disc by itself); protection against write interruptions (Burn-Proof and others) is always on when the burner has it. \"audio-cd\" (or \"music\") makes an audio CD that plays everywhere (hi-fi, car): music tracks of every kind (MP3, FLAC, WAV, OGG, Opus, AAC/M4A, ALAC, WMA, AIFF, APE…) or the sound of videos, converted to CD music by ffmpeg (installed with --yes if missing; Windows: with winget), in the order given (a folder gives its tracks in name order); --pause N puts N seconds of silence between tracks (0 to 10, 2 by default); the titles are written on the CD (CD-TEXT, Linux) from the tags of the files, --title and --artist name the CD; --list only shows the tracks and the total time. Copy-protected tracks (DRM) are refused clearly. \"dvd-video\" (Linux) turns videos of every kind into a DVD for a living-room player: PAL by default (--ntsc for North America and Japan), one title playing every video in turn, a chapter at the start of each video and every 5 minutes (--chapters N; 0: one per video only); TAMGA picks the picture size and the quality by itself and fills the whole disc (as DeVeDe does) up to the highest quality a DVD allows, --normal-quality keeps a normal quality; black bars when needed, never a cut or stretched picture; a silent video gets silence. Every sound track of the videos is kept (8 at most: French, English…), and their text subtitles (inside the video, or .srt, .ass, .ssa, .vtt files next to it with the same name, such as film.fr.srt), grouped by language into the tracks of the DVD; --subtitles-on shows the first subtitles from the start. ffmpeg, dvdauthor and genisoimage are installed with --yes if missing. --iso FILE.iso only saves the disc image; --list shows the videos and what TAMGA will choose. \"vcd\", \"svcd\" and \"cvd\" (Linux) put the videos on a CD for a living-room player (old DVD players read them too): VCD (352×288, about 80 minutes, a fixed quality set by its standard), SVCD (480×576, nicer, 35 to 60 minutes) or CVD (352×576, in between); SVCD and CVD fill the whole CD as well, --normal-quality keeps a normal quality. ffmpeg, vcdimager and cdrdao are installed with --yes if missing. --image FILE.cue only saves the disc image (.cue + .bin). \"divx\", \"mkv\", \"hevc\" and \"mp4\" (Linux and Windows) turn the videos into files that DivX DVD players, TVs, consoles and computers read, burned on a data disc (CD, DVD, Blu-ray): DivX in AVI (Xvid marked DX50, MP3 sound, up to 720×576, at most 30 frames per second), MKV H.264, MKV HEVC (H.265) or MP4 H.264 (AAC sound, up to 1920×1080, never enlarged); TAMGA picks the picture size and the quality of each video by itself and fills the whole disc (the inserted disc, or a 4.7 GB DVD), up to the highest quality of the format; --normal-quality keeps a normal quality. --folder FOLDER only saves the converted videos (for a USB stick). ffmpeg is installed with --yes if missing; on Fedora and openSUSE, whose ffmpeg has no H.264 nor HEVC, --yes adds RPM Fusion or Packman and installs the complete ffmpeg. \"image\" says what an image holds. \"convert\" turns an image into a .iso (disc of files), or into .bin + .cue when there is music (one .bin per track); the original image is not changed, the result goes next to it. \"erase\" empties a rewritable disc (CD-RW, DVD±RW, BD-RE) to use it again; --full rewrites every sector (longer, for a disc that causes trouble). \"copy\" copies a data CD, DVD or Blu-ray into an ISO image (Downloads, named after the disc); a disc burned in one go is copied sector by sector (a startable disc stays startable). Store-bought discs protected against copying and audio CDs are not copied.",
                 "fr": "Graver et copier (les mots anglais marchent aussi : « tamga disc », « --name »…). « iso » fait une image ISO d'un dossier : un seul fichier .iso qui contient tout le dossier, à graver plus tard, à mettre sur une clé USB ou à ouvrir dans une machine virtuelle ; le dossier n'est pas modifié. Linux : ISO 9660 niveau 3 (fichiers de plus de 4 Go), Rock Ridge et Joliet, faits par xorriso (installé avec --oui s'il manque). Windows : ISO 9660 et UDF, faits par IMAPI2, qui fait partie de Windows. TAMGA dit sur quel disque l'image tient (CD, DVD, Blu-ray…). « lecteurs » liste les graveurs de CD, DVD et Blu-ray et le disque de chacun. « graver » grave des fichiers et des dossiers sur un disque de données (CD, DVD, Blu-ray) lisible par tous les ordinateurs, puis l'éjecte ; sans --graveur, TAMGA prend le graveur qui a un disque vierge. Un disque réinscriptible qui contient déjà des fichiers n'est effacé qu'avec --effacer. Le disque est clôturé à la fin (plus rien ne pourra y être ajouté, il se lit partout), sauf avec --ne-pas-cloturer : il reste alors ouvert, et --ajouter y ajoute plus tard des fichiers (ceux déjà gravés restent). « graver-image » (ou « graver-iso ») grave une image de disque telle quelle : .iso (une distribution Linux, une sauvegarde…), et les images des autres programmes : .cue/.bin (CDRWIN, ImgBurn), .nrg (Nero), .ccd/.img (CloneCD), .toc (cdrdao), .mds/.mdf (Alcohol 120 %), .cdi (DiscJuggler), .isz (UltraISO), .daa (PowerISO), .gbi (gBurner), .uif (MagicISO), .mdx (DAEMON Tools, Alcohol 2.0) — --mot-de-passe pour une image protégée —, .ecm, .chd (MAME), .c2d (Roxio), .cif (Easy CD Creator), .b5t/.b6t (BlindWrite), .cso (PSP), et ces mêmes images compressées en .gz ou .xz (.iso.gz, .bin.xz…). Un disque de fichiers est gravé comme une image ISO ; un CD audio, un CD mixte, un Vidéo CD ou un disque de jeu est gravé sur un CD d'un seul coup, secteur par secteur (Linux : cdrdao, installé avec --oui s'il manque ; Windows : CD audio seulement, avec IMAPI2). Options de gravure, comme dans Nero : --vitesse (« vitesses » donne celles que le graveur accepte avec le disque mis), --essai (un essai d'abord, laser éteint, rien n'est écrit ; Linux, CD-R/RW et DVD-R/RW), --verifier (le disque relu et comparé après la gravure), --copies N (TAMGA attend tout seul chaque disque vierge) ; la protection contre les coupures d'écriture (Burn-Proof et autres) est mise d'office quand le graveur la connaît. « cd-audio » (ou « musique ») fait un CD audio qui se lit partout (chaîne hi-fi, voiture) : des morceaux de toutes sortes (MP3, FLAC, WAV, OGG, Opus, AAC/M4A, ALAC, WMA, AIFF, APE…) ou le son de vidéos, convertis en musique de CD par ffmpeg (installé avec --oui s'il manque ; Windows : avec winget), dans l'ordre donné (un dossier donne ses morceaux dans l'ordre des noms) ; --pause N met N secondes de silence entre les morceaux (0 à 10, 2 d'office) ; les titres sont écrits sur le CD (CD-TEXT, Linux) d'après les étiquettes des fichiers, --titre et --artiste nomment le CD ; --liste montre seulement les morceaux et la durée totale. Les morceaux protégés contre la copie (DRM) sont refusés clairement. « dvd-video » (Linux) fait de vidéos de toutes sortes un DVD pour lecteur de salon : PAL d'office (--ntsc pour l'Amérique du Nord et le Japon), un titre qui enchaîne toutes les vidéos, un chapitre au début de chaque vidéo et toutes les 5 minutes (--chapitres N ; 0 : un par vidéo seulement) ; TAMGA choisit tout seul la taille de l'image et la qualité et remplit tout le disque (comme DeVeDe) jusqu'à la qualité la plus haute d'un DVD, --qualite-normale garde une qualité normale ; bandes noires s'il le faut, jamais d'image coupée ni déformée ; une vidéo sans son reçoit un silence. Toutes les pistes de son des vidéos sont gardées (8 au plus : français, anglais…), et leurs sous-titres en texte (dans la vidéo, ou fichiers .srt, .ass, .ssa, .vtt posés à côté avec le même nom, comme film.fr.srt), rangés par langue dans les pistes du DVD ; --sous-titres-affiches montre les premiers sous-titres dès le début. ffmpeg, dvdauthor et genisoimage sont installés avec --oui s'ils manquent. --iso FICHIER.iso enregistre seulement l'image du disque ; --liste montre les vidéos et ce que TAMGA choisira. « vcd », « svcd » et « cvd » (Linux) mettent les vidéos sur un CD pour lecteur de salon (les lecteurs de DVD les lisent aussi) : VCD (352×288, environ 80 minutes, une qualité fixe imposée par sa norme), SVCD (480×576, plus beau, 35 à 60 minutes) ou CVD (352×576, entre les deux) ; le SVCD et le CVD remplissent aussi tout le CD, --qualite-normale garde une qualité normale. ffmpeg, vcdimager et cdrdao sont installés avec --oui s'ils manquent. --image FICHIER.cue enregistre seulement l'image du disque (.cue + .bin). « divx », « mkv », « hevc » et « mp4 » (Linux et Windows) font des vidéos des fichiers que lisent les lecteurs de DVD DivX, les télés, les consoles et les ordinateurs, gravés sur un disque de données (CD, DVD, Blu-ray) : DivX en AVI (Xvid marqué DX50, son MP3, jusqu'à 720×576, 30 images par seconde au plus), MKV H.264, MKV HEVC (H.265) ou MP4 H.264 (son AAC, jusqu'à 1920×1080, jamais agrandi) ; TAMGA choisit tout seul la taille de l'image et la qualité de chaque vidéo et remplit tout le disque (le disque mis, ou un DVD de 4,7 Go), jusqu'à la qualité la plus haute du format ; --qualite-normale garde une qualité normale. --dossier DOSSIER enregistre seulement les vidéos converties (pour une clé USB). ffmpeg est installé avec --oui s'il manque ; sous Fedora et openSUSE, dont le ffmpeg n'a ni H.264 ni HEVC, --oui ajoute RPM Fusion ou Packman et installe le ffmpeg complet. « image » dit ce que contient une image. « convertir » transforme une image en .iso (disque de fichiers), ou en .bin + .cue s'il y a de la musique (un .bin par piste) ; l'image d'origine ne change pas, le résultat va à côté. « effacer » vide un disque réinscriptible (CD-RW, DVD±RW, BD-RE) pour le réutiliser ; --complet réécrit chaque secteur (plus long, pour un disque qui pose problème). « copier » copie un CD, DVD ou Blu-ray de données dans une image ISO (dans Téléchargements, au nom du disque) ; un disque gravé en une fois est copié secteur par secteur (un disque qui démarre reste démarrable). Les disques du commerce protégés contre la copie et les CD audio ne sont pas copiés.",
                 "tr": "Yazma ve kopyalama (Fransızca sözcükler de çalışır: « tamga disque », « --nom »…). « iso » bir klasörün ISO kalıbını oluşturur: klasörün tamamını tutan tek bir .iso dosyası; daha sonra yazdırmak, USB belleğe koymak ya da sanal makinede açmak için. Klasör değiştirilmez. Linux: ISO 9660 düzey 3 (4 GB'tan büyük dosyalar), Rock Ridge ve Joliet; xorriso ile yapılır (yoksa --yes ile kurulur). Windows: ISO 9660 ve UDF; Windows ile gelen IMAPI2 ile yapılır. TAMGA kalıbın hangi diske sığdığını söyler (CD, DVD, Blu-ray…). « drives » CD, DVD ve Blu-ray yazıcılarını ve her birindeki diski listeler. « burn » dosya ve klasörleri her bilgisayarın okuyabileceği bir veri diskine (CD, DVD, Blu-ray) yazar, sonra diski çıkarır; --drive verilmezse TAMGA boş disk olan yazıcıyı seçer. Zaten dosya içeren yeniden yazılabilir bir disk yalnızca --erase ile silinir. Disk sonunda kapatılır (artık bir şey eklenemez, her yerde okunur); --no-close verilirse açık kalır ve daha sonra --add ile dosya eklenir (zaten yazılmış olanlar kalır). « burn-image » (ya da « burn-iso ») bir disk kalıbını olduğu gibi yazar: .iso (bir Linux dağıtımı, bir yedek…) ve diğer programların kalıpları: .cue/.bin (CDRWIN, ImgBurn), .nrg (Nero), .ccd/.img (CloneCD), .toc (cdrdao), .mds/.mdf (Alcohol 120%), .cdi (DiscJuggler), .isz (UltraISO), .daa (PowerISO), .gbi (gBurner), .uif (MagicISO), .mdx (DAEMON Tools, Alcohol 2.0) — korumalı olan için --password —, .ecm, .chd (MAME), .c2d (Roxio), .cif (Easy CD Creator), .b5t/.b6t (BlindWrite), .cso (PSP) ve .gz ya da .xz ile sıkıştırılmış aynı kalıplar (.iso.gz, .bin.xz…). Dosya diski bir ISO kalıbı gibi yazılır; ses CD'si, karışık CD, Video CD ya da oyun diski bir CD'ye tek seferde, sektör sektör yazılır (Linux: cdrdao, yoksa --yes ile kurulur; Windows: yalnızca ses CD'leri, IMAPI2 ile). Nero'daki gibi yazma seçenekleri: --speed (« speeds » yazıcının takılı diskle kabul ettiği hızları listeler), --test (önce lazer kapalı bir deneme, hiçbir şey yazılmaz; Linux, CD-R/RW ve DVD-R/RW), --verify (yazdıktan sonra disk yeniden okunup karşılaştırılır), --copies N (TAMGA her boş diski kendiliğinden bekler); yazma kesintilerine karşı koruma (Burn-Proof ve benzerleri) yazıcıda varsa her zaman açıktır. « audio-cd » (ya da « music ») her yerde çalan bir ses CD'si yapar (müzik seti, araba): her türden parça (MP3, FLAC, WAV, OGG, Opus, AAC/M4A, ALAC, WMA, AIFF, APE…) ya da videoların sesi, ffmpeg ile CD müziğine dönüştürülür (eksikse --yes ile kurulur; Windows: winget ile), verilen sırayla (bir klasör parçalarını ad sırasıyla verir); --pause N parçalar arasına N saniye sessizlik koyar (0 ile 10 arası, varsayılan 2); adlar dosyaların etiketlerinden CD'ye yazılır (CD-TEXT, Linux), --title ve --artist CD'yi adlandırır; --list yalnızca parçaları ve toplam süreyi gösterir. Kopyalamaya karşı korumalı (DRM) parçalar açıkça reddedilir. « dvd-video » (Linux) her türden videoyu ev oynatıcısı için bir DVD'ye dönüştürür: varsayılan PAL (Kuzey Amerika ve Japonya için --ntsc), tüm videoları sırayla oynatan tek bir başlık, her videonun başında ve her 5 dakikada bir bölüm (--chapters N; 0: yalnızca video başına bir); TAMGA görüntü boyutunu ve kaliteyi kendisi seçer ve tüm diski doldurur (DeVeDe gibi), bir DVD'nin en yüksek kalitesine kadar; --normal-quality normal kaliteyi korur; gerekirse siyah bantlar, görüntü asla kesilmez ya da bozulmaz; sessiz bir videoya sessizlik eklenir. Videoların tüm ses parçaları korunur (en çok 8: Fransızca, İngilizce…) ve metin altyazıları (videonun içinde ya da yanında aynı adla duran .srt, .ass, .ssa, .vtt dosyaları, örneğin film.fr.srt) dile göre DVD'nin parçalarına yerleştirilir; --subtitles-on ilk altyazıyı baştan gösterir. ffmpeg, dvdauthor ve genisoimage eksikse --yes ile kurulur. --iso DOSYA.iso yalnızca disk kalıbını kaydeder; --list videoları ve TAMGA'nın seçeceklerini gösterir. « vcd », « svcd » ve « cvd » (Linux) videoları ev oynatıcısı için bir CD'ye koyar (DVD oynatıcıları da okur): VCD (352×288, yaklaşık 80 dakika, standardının koyduğu sabit bir kalite), SVCD (480×576, daha güzel, 35-60 dakika) ya da CVD (352×576, ikisinin arası); SVCD ve CVD de tüm CD'yi doldurur, --normal-quality normal kaliteyi korur. ffmpeg, vcdimager ve cdrdao eksikse --yes ile kurulur. --image DOSYA.cue yalnızca disk kalıbını kaydeder (.cue + .bin). « divx », « mkv », « hevc » ve « mp4 » (Linux ve Windows) videoları DivX DVD oynatıcılarının, televizyonların, konsolların ve bilgisayarların okuduğu dosyalara dönüştürür ve bir veri diskine (CD, DVD, Blu-ray) yazar: AVI içinde DivX (DX50 işaretli Xvid, MP3 ses, 720×576'ya kadar, saniyede en çok 30 kare), MKV H.264, MKV HEVC (H.265) ya da MP4 H.264 (AAC ses, 1920×1080'e kadar, asla büyütülmez); TAMGA her videonun görüntü boyutunu ve kalitesini kendisi seçer ve tüm diski doldurur (takılı disk ya da 4,7 GB'lık bir DVD), biçimin en yüksek kalitesine kadar; --normal-quality normal kaliteyi korur. --folder KLASÖR yalnızca dönüştürülen videoları kaydeder (USB bellek için). ffmpeg eksikse --yes ile kurulur; ffmpeg'inde H.264 ve HEVC olmayan Fedora ve openSUSE'de --yes, RPM Fusion ya da Packman'ı ekler ve tam ffmpeg'i kurar. « image » bir kalıbın neler içerdiğini söyler. « convert » bir kalıbı .iso'ya (dosya diski) ya da müzik varsa .bin + .cue'ya (her parça için bir .bin) dönüştürür; asıl kalıp değişmez, sonuç yanına kaydedilir. « erase » yeniden yazılabilir bir diski (CD-RW, DVD±RW, BD-RE) yeniden kullanmak için boşaltır; --full her sektörü yeniden yazar (daha uzun, sorun çıkaran bir disk için). « copy » bir veri CD'si, DVD'si ya da Blu-ray'ini bir ISO kalıbına kopyalar (İndirilenler'e, diskin adıyla); tek seferde yazılmış bir disk sektör sektör kopyalanır (açılış diski açılış diski olarak kalır). Kopyalamaya karşı korunan satın alınmış diskler ve ses CD'leri kopyalanmaz."},
        "options": [
            ({"en": "--name NAME", "fr": "--nom NOM", "tr": "--name AD"}, {"en": "name of the disc (capitals, digits and _, 32 at most); without it: from the folder's name", "fr": "nom du disque (majuscules, chiffres et _, 32 au plus) ; sans lui : d'après le nom du dossier", "tr": "diskin adı (büyük harfler, rakamlar ve _, en çok 32); verilmezse klasörün adından"}),
            ({"en": "--out FILE.iso", "fr": "--out FICHIER.iso", "tr": "--out DOSYA.iso"}, {"en": "where to save the image; without it: next to the folder", "fr": "où ranger l'image ; sans lui : à côté du dossier", "tr": "kalıbın kaydedileceği yer; verilmezse klasörün yanına"}),
            ({"en": "--drive ID", "fr": "--graveur ID (ou --lecteur)", "tr": "--drive KİMLİK"}, {"en": "the burner or drive (as shown by \"drives\": /dev/sr0 on Linux)", "fr": "le graveur ou le lecteur (comme le montre « lecteurs » : /dev/sr0 sous Linux)", "tr": "yazıcı ya da okuyucu (« drives » çıktısındaki gibi: Linux'ta /dev/sr0)"}),
            ({"en": "--add", "fr": "--ajouter", "tr": "--add"}, {"en": "with burn: add the files to a disc left open (those already burned stay)", "fr": "avec graver : ajouter les fichiers à un disque resté ouvert (ceux déjà gravés restent)", "tr": "burn ile: dosyaları açık bırakılmış bir diske ekle (zaten yazılmış olanlar kalır)"}),
            ({"en": "--password WORD", "fr": "--mot-de-passe MOT", "tr": "--password PAROLA"}, {"en": "the password of a protected image (.isz, .daa, .gbi, .uif, .mdx), chosen when it was made", "fr": "le mot de passe d'une image protégée (.isz, .daa, .gbi, .uif, .mdx), choisi quand elle a été faite", "tr": "korumalı bir kalıbın (.isz, .daa, .gbi, .uif, .mdx) oluşturulurken seçilen parolası"}),
            ({"en": "--no-close", "fr": "--ne-pas-cloturer", "tr": "--no-close"}, {"en": "leave the disc open, to add files later (without it: closed, readable everywhere)", "fr": "laisser le disque ouvert, pour y ajouter des fichiers plus tard (sans elle : clôturé, lisible partout)", "tr": "diski açık bırak, daha sonra dosya eklemek için (verilmezse: kapatılır, her yerde okunur)"}),
            ({"en": "--erase", "fr": "--effacer", "tr": "--erase"}, {"en": "with burn: erase a rewritable disc that already holds files", "fr": "avec graver : effacer un disque réinscriptible qui contient déjà des fichiers", "tr": "burn ile: zaten dosya içeren yeniden yazılabilir bir diski sil"}),
            ({"en": "--speed 16x", "fr": "--vitesse 16x", "tr": "--speed 16x"}, {"en": "burn speed: 16 or 16x (times), 4234k (kB/s), max (the fastest, without it); \"speeds\" lists those the burner accepts with the disc in it", "fr": "vitesse de gravure : 16 ou 16x (fois), 4234k (ko/s), max (la plus rapide, sans elle) ; « vitesses » donne celles que le graveur accepte avec le disque mis", "tr": "yazma hızı: 16 ya da 16x (kat), 4234k (kB/sn), max (en hızlı, verilmezse); « speeds » yazıcının takılı diskle kabul ettiği hızları listeler"}),
            ({"en": "--test", "fr": "--essai", "tr": "--test"}, {"en": "a test first, laser off (nothing is written), then the real burn (Linux; CD-R/RW and DVD-R/RW only); --test-only: the test alone", "fr": "un essai d'abord, laser éteint (rien n'est écrit), puis la vraie gravure (Linux ; CD-R/RW et DVD-R/RW seulement) ; --essai-seul : l'essai seul", "tr": "önce lazer kapalı bir deneme (hiçbir şey yazılmaz), sonra gerçek yazma (Linux; yalnızca CD-R/RW ve DVD-R/RW); --test-only: yalnızca deneme"}),
            ({"en": "--verify", "fr": "--verifier", "tr": "--verify"}, {"en": "read the disc back after burning and compare it (a damaged disc is found)", "fr": "relire le disque après la gravure et le comparer (un disque abîmé est repéré)", "tr": "yazdıktan sonra diski yeniden oku ve karşılaştır (bozuk disk bulunur)"}),
            ({"en": "--copies N", "fr": "--copies N", "tr": "--copies N"}, {"en": "burn N discs one after the other: TAMGA waits for the next blank disc by itself", "fr": "graver N disques l'un après l'autre : TAMGA attend tout seul le disque vierge suivant", "tr": "N diski art arda yaz: TAMGA bir sonraki boş diski kendiliğinden bekler"}),
            ({"en": "--pause N", "fr": "--pause N", "tr": "--pause N"}, {"en": "with audio-cd: seconds of silence between tracks (0 to 10; without it: 2)", "fr": "avec cd-audio : secondes de silence entre les morceaux (0 à 10 ; sans elle : 2)", "tr": "audio-cd ile: parçalar arası sessizlik saniyesi (0 ile 10 arası; verilmezse 2)"}),
            ({"en": "--title T / --artist A", "fr": "--titre T / --artiste A", "tr": "--title T / --artist A"}, {"en": "with audio-cd: title and artist of the CD (CD-TEXT); --no-cd-text: no titles on the CD", "fr": "avec cd-audio : titre et artiste du CD (CD-TEXT) ; --sans-titres : pas de titres sur le CD", "tr": "audio-cd ile: CD'nin adı ve sanatçısı (CD-TEXT); --no-cd-text: CD'ye ad yazılmaz"}),
            ({"en": "--list", "fr": "--liste", "tr": "--list"}, {"en": "with audio-cd: only show the tracks and the total time", "fr": "avec cd-audio : montrer seulement les morceaux et la durée totale", "tr": "audio-cd ile: yalnızca parçaları ve toplam süreyi göster"}),
            ({"en": "--ntsc", "fr": "--ntsc", "tr": "--ntsc"}, {"en": "with dvd-video, vcd, svcd, cvd: NTSC (North America, Japan); without it: PAL", "fr": "avec dvd-video, vcd, svcd, cvd : NTSC (Amérique du Nord, Japon) ; sans elle : PAL", "tr": "dvd-video, vcd, svcd, cvd ile: NTSC (Kuzey Amerika, Japonya); verilmezse: PAL"}),
            ({"en": "--normal-quality", "fr": "--qualite-normale", "tr": "--normal-quality"}, {"en": "with dvd-video, svcd, cvd, divx, mkv, hevc, mp4: normal quality instead of filling the whole disc", "fr": "avec dvd-video, svcd, cvd, divx, mkv, hevc, mp4 : qualité normale au lieu de remplir tout le disque", "tr": "dvd-video, svcd, cvd, divx, mkv, hevc, mp4 ile: tüm diski doldurmak yerine normal kalite"}),
            ({"en": "--chapters N", "fr": "--chapitres N", "tr": "--chapters N"}, {"en": "with dvd-video: a chapter every N minutes (0: one per video only; without it: 5)", "fr": "avec dvd-video : un chapitre toutes les N minutes (0 : un par vidéo seulement ; sans elle : 5)", "tr": "dvd-video ile: her N dakikada bir bölüm (0: yalnızca video başına bir; verilmezse 5)"}),
            ({"en": "--subtitles-on", "fr": "--sous-titres-affiches", "tr": "--subtitles-on"}, {"en": "with dvd-video: the first subtitles shown from the start", "fr": "avec dvd-video : les premiers sous-titres affichés dès le début", "tr": "dvd-video ile: ilk altyazı baştan gösterilir"}),
            ({"en": "--iso FILE.iso", "fr": "--iso FICHIER.iso", "tr": "--iso DOSYA.iso"}, {"en": "with dvd-video: only save the DVD image", "fr": "avec dvd-video : enregistrer seulement l'image du DVD", "tr": "dvd-video ile: yalnızca DVD kalıbını kaydet"}),
            ({"en": "--folder FOLDER", "fr": "--dossier DOSSIER", "tr": "--folder KLASÖR"}, {"en": "with divx, mkv, hevc, mp4: only save the converted videos in this folder", "fr": "avec divx, mkv, hevc, mp4 : enregistrer seulement les vidéos converties dans ce dossier", "tr": "divx, mkv, hevc, mp4 ile: yalnızca dönüştürülen videoları bu klasöre kaydet"}),
            ({"en": "--image FILE.cue", "fr": "--image FICHIER.cue", "tr": "--image DOSYA.cue"}, {"en": "with vcd, svcd, cvd: only save the CD image (.cue + .bin)", "fr": "avec vcd, svcd, cvd : enregistrer seulement l'image du CD (.cue + .bin)", "tr": "vcd, svcd, cvd ile: yalnızca CD kalıbını kaydet (.cue + .bin)"}),
            ({"en": "--full", "fr": "--complet", "tr": "--full"}, {"en": "with erase: full erase (every sector)", "fr": "avec effacer : effacement complet (chaque secteur)", "tr": "erase ile: tam silme (her sektör)"}),
            ({"en": "--yes", "fr": "--oui", "tr": "--yes"}, {"en": "do not ask (erase without asking; install xorriso if it is missing on Linux)", "fr": "ne rien demander (effacer sans demander ; installer xorriso s'il manque, sous Linux)", "tr": "sormadan yap (sormadan sil; Linux'ta eksikse xorriso'yu kur)"}),
        ],
        "examples": [
            ({"en": "tamga disc burn ~/Pictures/Holidays ~/Documents/letter.pdf", "fr": "tamga disque graver ~/Images/Vacances ~/Documents/lettre.pdf"}, {"en": "a folder and a file burned to the blank disc", "fr": "un dossier et un fichier gravés sur le disque vierge", "tr": "bir klasör ve bir dosya boş diske yazılır"}),
            ({"en": "tamga disc burn ~/Documents --no-close", "fr": "tamga disque graver ~/Documents --ne-pas-cloturer"}, {"en": "disc left open…", "fr": "disque laissé ouvert…", "tr": "disk açık bırakılır…"}),
            ({"en": "tamga disc burn ~/Pictures/New --add", "fr": "tamga disque graver ~/Images/Nouvelles --ajouter"}, {"en": "…and files added to it later", "fr": "…et fichiers ajoutés plus tard", "tr": "…ve daha sonra dosya eklenir"}),
            ({"en": "tamga disc burn-iso debian-13.2.0-amd64-netinst.iso", "fr": "tamga disque graver-iso debian-13.2.0-amd64-netinst.iso"}, {"en": "a Linux installation disc", "fr": "un disque d'installation de Linux", "tr": "bir Linux kurulum diski"}),
            ({"en": "tamga disc burn ~/Music --speed 8x --test --verify", "fr": "tamga disque graver ~/Musique --vitesse 8x --essai --verifier"}, {"en": "at 8x, a test first, checked afterwards", "fr": "à 8x, un essai d'abord, vérifié après", "tr": "8x hızda, önce deneme, sonra denetim"}),
            ({"en": "tamga disc burn-image party.iso --copies 5", "fr": "tamga disque graver-image fete.iso --copies 5"}, {"en": "five discs of the same image", "fr": "cinq disques de la même image", "tr": "aynı kalıptan beş disk"}),
            ({"en": "tamga disc audio-cd ~/Music/Album", "fr": "tamga disque cd-audio ~/Musique/Album"}, {"en": "an album on an audio CD, titles included", "fr": "un album sur un CD audio, titres compris", "tr": "bir albüm ses CD'sine, adlarıyla birlikte"}),
            ({"en": "tamga disc audio-cd *.mp3 --pause 0 --title \"Party\" --list", "fr": "tamga disque cd-audio *.mp3 --pause 0 --titre \"Fête\" --liste"}, {"en": "tracks run on; total time shown before burning", "fr": "morceaux enchaînés ; durée totale montrée avant de graver", "tr": "parçalar art arda; yazmadan önce toplam süre gösterilir"}),
            ({"en": "tamga disc dvd-video ~/Videos/Holidays", "fr": "tamga disque dvd-video ~/Vidéos/Vacances"}, {"en": "holiday videos on a DVD for the TV (PAL, the whole disc filled)", "fr": "les vidéos des vacances sur un DVD pour la télé (PAL, tout le disque rempli)", "tr": "tatil videoları televizyon için bir DVD'ye (PAL, tüm disk dolu)"}),
            ({"en": "tamga disc dvd-video film.mkv --ntsc --iso film.iso", "fr": "tamga disque dvd-video film.mkv --ntsc --iso film.iso"}, {"en": "only the NTSC DVD image, to burn later", "fr": "seulement l'image du DVD en NTSC, à graver plus tard", "tr": "yalnızca NTSC DVD kalıbı, sonra yazmak için"}),
            ({"en": "tamga disc speeds", "fr": "tamga disque vitesses"}, {"en": "the speeds of the burner with the disc in it", "fr": "les vitesses du graveur avec le disque mis", "tr": "takılı diskle yazıcının hızları"}),
            ({"en": "tamga disc erase", "fr": "tamga disque effacer"}, {"en": "empty the rewritable disc in the burner", "fr": "vider le disque réinscriptible du graveur", "tr": "yazıcıdaki yeniden yazılabilir diski boşalt"}),
            ({"en": "tamga disc copy", "fr": "tamga disque copier"}, {"en": "the disc in the drive copied into an ISO image", "fr": "le disque du lecteur copié dans une image ISO", "tr": "okuyucudaki disk bir ISO kalıbına kopyalanır"}),
            ({"en": "tamga disc drives", "fr": "tamga disque lecteurs"}, {"en": "the burners and their discs", "fr": "les graveurs et leurs disques", "tr": "yazıcılar ve diskleri"}),
            ({"en": "tamga disc iso ~/Pictures/Holidays", "fr": "tamga disque iso ~/Images/Vacances"}, {"en": "Holidays.iso next to the folder", "fr": "Vacances.iso à côté du dossier", "tr": "klasörün yanında Holidays.iso"}),
            ({"en": "tamga disc iso ./site --name MY_SITE --out /tmp/site.iso", "fr": "tamga disque iso ./site --nom MON_SITE --out /tmp/site.iso"}, {"en": "chosen name and place", "fr": "nom et emplacement choisis", "tr": "seçilen ad ve yer"}),
        ],
    },
    {
        "name": "cle",
        "aliases": ["usb", "clé"],
        "names": {"en": "usb", "fr": "cle", "tr": "usb"},
        "syntax": {"en": "tamga usb list | image <image> | write <image> [--stick ID] --erase [--yes]",
                   "fr": "tamga cle liste | image <image> | ecrire <image> [--cle ID] --effacer [--oui]",
                   "tr": "tamga usb list | image <kalıp> | write <kalıp> [--stick KİMLİK] --erase [--yes]"},
        "desc": {"en": "Put an image on a USB stick, to start a computer with it (the French words also work: \"tamga cle ecrire\", \"--effacer\"…). A Linux .iso (Ubuntu, Fedora, Mint, Debian…) or a disk .img (Raspberry Pi…) is copied as it is to the stick, then read back and compared with the image. Everything on the stick is erased, so --erase is needed. Only USB drives are offered, never the system disk; with several sticks, --stick chooses one. Just before writing, TAMGA checks again that it is the same stick (size, serial number). The administrator password is asked (Linux: sudo; Windows: the \"Do you want to allow…\" window). A Windows installation .iso (10, 11), or another .iso that starts UEFI computers without being a copy of a disk, is prepared differently: the stick is formatted in FAT32 and the files are copied; install.wim, too big for FAT32, is split into install.swm, install2.swm… (Windows Setup reads them). Such a stick starts UEFI computers (nearly all since 2012). Linux needs dosfstools and wimlib for this: --yes installs them.",
                 "fr": "Mettre une image sur une clé USB, pour démarrer un ordinateur avec (les mots anglais marchent aussi : « tamga usb write », « --erase »…). Une .iso de Linux (Ubuntu, Fedora, Mint, Debian…) ou une image de disque .img (Raspberry Pi…) est copiée telle quelle sur la clé, puis relue et comparée à l'image. Tout ce qu'il y a sur la clé est effacé : il faut --effacer. Seules les clés et disques USB sont proposés, jamais le disque du système ; avec plusieurs clés, --cle en choisit une. Juste avant d'écrire, TAMGA vérifie encore que c'est la même clé (taille, numéro de série). Le mot de passe d'administrateur est demandé (Linux : sudo ; Windows : la fenêtre « Voulez-vous autoriser… »). Une .iso d'installation de Windows (10, 11), ou une autre .iso qui démarre les ordinateurs UEFI sans être la copie d'un disque, est préparée autrement : la clé est formatée en FAT32 et les fichiers sont copiés ; install.wim, trop gros pour FAT32, est découpé en install.swm, install2.swm… (l'installation de Windows les lit). Cette clé démarre les ordinateurs UEFI (presque tous depuis 2012). Linux a besoin pour cela de dosfstools et de wimlib : --oui les installe.",
                 "tr": "Bir bilgisayarı başlatmak için bir kalıbı USB belleğe koyar (Fransızca sözcükler de çalışır: « tamga cle ecrire », « --effacer »…). Bir Linux .iso'su (Ubuntu, Fedora, Mint, Debian…) ya da bir disk kalıbı .img (Raspberry Pi…) olduğu gibi belleğe kopyalanır, sonra yeniden okunup kalıpla karşılaştırılır. Bellekteki her şey silinir: --erase gerekir. Yalnızca USB bellekler ve diskler önerilir, sistem diski asla; birden çok bellek varsa --stick birini seçer. Yazmadan hemen önce TAMGA bunun aynı bellek olduğunu yeniden denetler (boyut, seri numarası). Yönetici parolası sorulur (Linux: sudo; Windows: « İzin vermek istiyor musunuz… » penceresi). Bir Windows kurulum .iso'su (10, 11) ya da bir diskin kopyası olmadan UEFI bilgisayarları başlatan başka bir .iso farklı hazırlanır: bellek FAT32 ile biçimlendirilir ve dosyalar kopyalanır; FAT32 için fazla büyük olan install.wim, install.swm, install2.swm… olarak bölünür (Windows kurulumu bunları okur). Bu bellek UEFI bilgisayarları başlatır (2012'den beri neredeyse hepsi). Linux bunun için dosfstools ve wimlib ister: --yes bunları kurar."},
        "options": [
            ({"en": "--stick ID", "fr": "--cle ID", "tr": "--stick KİMLİK"}, {"en": "the stick (as shown by \"list\": /dev/sdb on Linux, disk:2 on Windows)", "fr": "la clé (comme la montre « liste » : /dev/sdb sous Linux, disk:2 sous Windows)", "tr": "bellek (« list » komutunun gösterdiği gibi: Linux'ta /dev/sdb, Windows'ta disk:2)"}),
            ({"en": "--yes", "fr": "--oui", "tr": "--yes"}, {"en": "Linux: install what is missing without asking (dosfstools, wimlib, for a Windows installation stick)", "fr": "Linux : installer ce qui manque sans demander (dosfstools, wimlib, pour une clé d'installation de Windows)", "tr": "Linux: eksik olanı sormadan kur (bir Windows kurulum belleği için dosfstools, wimlib)"}),
            ({"en": "--erase", "fr": "--effacer", "tr": "--erase"}, {"en": "with write: you agree that everything on the stick is erased (without it, nothing is written)", "fr": "avec ecrire : tu acceptes que tout ce qu'il y a sur la clé soit effacé (sans lui, rien n'est écrit)", "tr": "write ile: bellekteki her şeyin silinmesini kabul edersiniz (verilmezse hiçbir şey yazılmaz)"}),
        ],
        "examples": [
            ({"en": "tamga usb list", "fr": "tamga cle liste"}, {"en": "the USB sticks plugged in", "fr": "les clés USB branchées", "tr": "takılı USB bellekler"}),
            ({"en": "tamga usb image ubuntu-24.04.3-desktop-amd64.iso", "fr": "tamga cle image ubuntu-24.04.3-desktop-amd64.iso"}, {"en": "does this image start from a stick?", "fr": "cette image démarre-t-elle depuis une clé ?", "tr": "bu kalıp bellekten başlar mı?"}),
            ({"en": "tamga usb write ubuntu-24.04.3-desktop-amd64.iso --erase", "fr": "tamga cle ecrire ubuntu-24.04.3-desktop-amd64.iso --effacer"}, {"en": "a stick that starts Ubuntu", "fr": "une clé qui démarre Ubuntu", "tr": "Ubuntu'yu başlatan bir bellek"}),
            ({"en": "tamga usb write Fedora-Workstation-Live-43.iso --stick /dev/sdc --erase", "fr": "tamga cle ecrire Fedora-Workstation-Live-43.iso --cle /dev/sdc --effacer"}, {"en": "on the chosen stick", "fr": "sur la clé choisie", "tr": "seçilen belleğe"}),
            ({"en": "tamga usb write Win11_25H2_French_x64.iso --erase --yes", "fr": "tamga cle ecrire Win11_25H2_French_x64.iso --effacer --oui"}, {"en": "a Windows 11 installation stick", "fr": "une clé d'installation de Windows 11", "tr": "bir Windows 11 kurulum belleği"}),
        ],
    },
    {
        "name": "suivre",
        "aliases": ["follow"],
        "names": {"en": "follow", "fr": "suivre", "tr": "follow"},
        "syntax": {"en": "tamga follow add <source> [--package NAME] [--key FILE|URL] [--name NAME] [--code] [--yes] | list [--json] | check [--install] [--notify] | install <name> | system [<name>] | take-back <name> | remove <name>",
                   "fr": "tamga suivre ajouter <source> [--paquet NOM] [--cle FICHIER|ADRESSE] [--nom NOM] [--code] [--oui] | liste [--json] | verifier [--installer] [--notifier] | installer <nom> | systeme [<nom>] | reprendre <nom> | retirer <nom>",
                   "tr": "tamga follow add <kaynak> [--package AD] [--key DOSYA|ADRES] [--name AD] [--code] [--yes] | list [--json] | check [--install] [--notify] | install <ad> | system [<ad>] | take-back <ad> | remove <ad>"},
        "desc": {"en": "Follows software its publisher only releases for some distributions (the French words also work: \"tamga suivre ajouter\", \"--paquet\"…). The source can be an APT line (\"deb [signed-by=…] https://… stable main\"), a .repo file (content or address; its \"gpgkey=\" key is imported), a GitHub project, an Electron update file (latest-linux.yml) or a plain link. TAMGA imports the publisher's key and checks the signature of the repository (InRelease, repomd.xml.asc), then the checksum of every package; without a key it checks the published checksum, otherwise only HTTPS protects the download, and TAMGA says so. When the repository itself is not signed, an .rpm package signed by the publisher is checked with the key. The package is converted for this computer if needed, then installed. A background check (systemd user timer: 10 minutes after start-up, then every 12 hours) sends a desktop notification when a new version is out; with the \"install automatically\" setting it also starts the installation (administrator password requested). The software stays a normal package of the system. \"system <name>\" hands it over to the system's update manager (Software, Discover, Mint's Update Manager, apt, dnf, zypper, pacman): when the publisher's repository suits this system and their key was imported, TAMGA adds that repository to the system with the key; otherwise it keeps a local repository (/var/lib/tamga/depot) that an unprivileged system service (tamga-depot) fills with new versions, checked and converted. \"take-back <name>\" removes what TAMGA added; the software stays installed. On GitHub, TAMGA also checks the signature and checksum lists published next to the file (.asc, .sig, SHA256SUMS, .DIGEST…). A GitHub token in GITHUB_TOKEN (or GH_TOKEN) is used if present: more than 60 checks per hour.",
                 "fr": "Suit un logiciel que son éditeur ne publie que pour certaines distributions (les mots anglais marchent aussi : « tamga follow add », « --package »…). La source peut être une ligne d'APT (« deb [signed-by=…] https://… stable main »), un fichier .repo (contenu ou adresse ; sa clé « gpgkey= » est importée), un projet GitHub, le fichier de mises à jour d'un programme Electron (latest-linux.yml) ou un simple lien. TAMGA importe la clé de l'éditeur et vérifie la signature du dépôt (InRelease, repomd.xml.asc), puis l'empreinte de chaque paquet ; sans clé, il vérifie l'empreinte publiée, sinon seul le HTTPS protège le téléchargement, et TAMGA le dit. Quand le dépôt lui-même n'est pas signé, un paquet .rpm signé par l'éditeur est vérifié avec la clé. Le paquet est converti pour cet ordinateur s'il le faut, puis installé. Une vérification en arrière-plan (minuteur systemd de l'utilisateur : 10 minutes après le démarrage, puis toutes les 12 heures) envoie une notification quand une nouvelle version paraît ; avec le réglage « Installer automatiquement », elle lance aussi l'installation (mot de passe administrateur demandé). Le logiciel reste un paquet normal du système. « systeme <nom> » le confie au gestionnaire de mises à jour du système (Logithèque, Discover, gestionnaire de mises à jour de Mint, apt, dnf, zypper, pacman) : quand le dépôt de l'éditeur est fait pour ce système et que sa clé a été importée, TAMGA ajoute ce dépôt au système avec la clé ; sinon il tient un dépôt local (/var/lib/tamga/depot) qu'un service système sans droits (tamga-depot) remplit avec les nouvelles versions, vérifiées et converties. « reprendre <nom> » enlève ce que TAMGA a ajouté ; le logiciel reste installé. Sur GitHub, TAMGA vérifie aussi la signature et les listes d'empreintes publiées à côté du fichier (.asc, .sig, SHA256SUMS, .DIGEST…). Un jeton GitHub dans GITHUB_TOKEN (ou GH_TOKEN) est utilisé s'il est là : plus de 60 vérifications par heure.",
                 "tr": "Yayıncısının yalnızca bazı dağıtımlar için yayımladığı bir yazılımı izler (Fransızca sözcükler de çalışır: « tamga suivre ajouter », « --paquet »…). Kaynak bir APT satırı (« deb [signed-by=…] https://… stable main »), bir .repo dosyası (içeriği ya da adresi; « gpgkey= » anahtarı içe aktarılır), bir GitHub projesi, bir Electron programının güncelleme dosyası (latest-linux.yml) ya da basit bir bağlantı olabilir. TAMGA yayıncının anahtarını içe aktarır, deponun imzasını (InRelease, repomd.xml.asc), sonra her paketin özetini doğrular; anahtar yoksa yayımlanan özeti doğrular, o da yoksa indirmeyi yalnızca HTTPS korur ve TAMGA bunu söyler. Deponun kendisi imzalı değilse, yayıncının imzaladığı bir .rpm paketi anahtarla doğrulanır. Paket gerekirse bu bilgisayar için dönüştürülür, sonra kurulur. Arka planda bir denetim (kullanıcının systemd zamanlayıcısı: açılıştan 10 dakika sonra, sonra her 12 saatte bir) yeni bir sürüm çıkınca bildirim gönderir; « Otomatik kur » ayarıyla kurulumu da başlatır (yönetici parolası sorulur). Yazılım sistemin normal bir paketi olarak kalır. « system <ad> » onu sistemin güncelleme yöneticisine devreder (Yazılım, Discover, Mint'in Güncelleme Yöneticisi, apt, dnf, zypper, pacman): yayıncının deposu bu sisteme uygunsa ve anahtarı içe aktarıldıysa TAMGA bu depoyu anahtarıyla sisteme ekler; değilse yeni sürümleri doğrulanıp dönüştürülerek yetkisiz bir sistem hizmetinin (tamga-depot) doldurduğu yerel bir depo (/var/lib/tamga/depot) tutar. « take-back <ad> » TAMGA'nın eklediklerini kaldırır; yazılım kurulu kalır. GitHub'da TAMGA, dosyanın yanında yayımlanan imzayı ve özet listelerini de doğrular (.asc, .sig, SHA256SUMS, .DIGEST…). GITHUB_TOKEN (ya da GH_TOKEN) içinde bir GitHub belirteci varsa kullanılır: saatte 60'tan fazla denetim."},
        "options": [
            ({"en": "--package NAME", "fr": "--paquet NOM", "tr": "--package AD"}, {"en": "package to follow in an APT or RPM repository (without it: the one named in the source, or the only one)", "fr": "paquet à suivre dans un dépôt APT ou RPM (sans : celui nommé dans la source, ou le seul)", "tr": "bir APT ya da RPM deposunda izlenecek paket (verilmezse: kaynakta adı geçen ya da tek olan)"}),
            ({"en": "--key FILE|URL", "fr": "--cle FICHIER|ADRESSE", "tr": "--key DOSYA|ADRES"}, {"en": "publisher key (.asc, .gpg), file or https:// address (without it: TAMGA looks for the key that signed the repository — keyserver, repository website — and keeps it only if the signature verifies)", "fr": "clé de l'éditeur (.asc, .gpg), fichier ou adresse https:// (sans : TAMGA cherche la clé qui a signé le dépôt — serveur de clés, site du dépôt — et ne la garde que si la signature est vérifiée)", "tr": "yayıncı anahtarı (.asc, .gpg), dosya ya da https:// adresi (verilmezse: TAMGA depoyu imzalayan anahtarı arar — anahtar sunucusu, deponun sitesi — ve yalnızca imza doğrulanırsa saklar)"}),
            ({"en": "--name NAME", "fr": "--nom NOM", "tr": "--name AD"}, {"en": "short name of the followed software", "fr": "nom court du logiciel suivi", "tr": "izlenen yazılımın kısa adı"}),
            ({"en": "--code", "fr": "--code", "tr": "--code"}, {"en": "follow the project's source code (GitHub, GitLab, Codeberg): TAMGA builds and installs it at each new published version (one password)", "fr": "suivre le code source du projet (GitHub, GitLab, Codeberg) : TAMGA le fabrique et l'installe à chaque nouvelle version publiée (un seul mot de passe)", "tr": "projenin kaynak kodunu izle (GitHub, GitLab, Codeberg): TAMGA onu yayımlanan her yeni sürümde derler ve kurar (tek parola)"}),
            ({"en": "--yes", "fr": "--oui", "tr": "--yes"}, {"en": "install right away without asking", "fr": "installer tout de suite sans demander", "tr": "sormadan hemen kur"}),
            ({"en": "--install", "fr": "--installer", "tr": "--install"}, {"en": "with check: also install the new versions", "fr": "avec verifier : installer aussi les nouvelles versions", "tr": "check ile: yeni sürümleri de kur"}),
            ({"en": "--notify", "fr": "--notifier", "tr": "--notify"}, {"en": "with check: desktop notification (used by the background check)", "fr": "avec verifier : notification du bureau (utilisé par la vérification en arrière-plan)", "tr": "check ile: masaüstü bildirimi (arka plan denetiminin kullandığı)"}),
        ],
        "examples": [
            ({"en": "tamga follow add \"deb [arch=amd64] https://packages.microsoft.com/repos/code stable main\"", "fr": "tamga suivre ajouter \"deb [arch=amd64] https://packages.microsoft.com/repos/code stable main\""},
             {"en": "VS Code: TAMGA picks the code package and finds Microsoft's key by itself", "fr": "VS Code : TAMGA choisit le paquet code et trouve lui-même la clé de Microsoft", "tr": "VS Code: TAMGA code paketini seçer ve Microsoft'un anahtarını kendisi bulur"}),
            ({"en": "tamga follow add \"deb [arch=amd64] https://packages.microsoft.com/repos/code stable main\" --package code --key https://packages.microsoft.com/keys/microsoft.asc",
              "fr": "tamga suivre ajouter \"deb [arch=amd64] https://packages.microsoft.com/repos/code stable main\" --paquet code --cle https://packages.microsoft.com/keys/microsoft.asc"},
             {"en": "VS Code from Microsoft's signed APT repository, converted to .rpm on Fedora", "fr": "VS Code depuis le dépôt APT signé de Microsoft, converti en .rpm sur Fedora", "tr": "Microsoft'un imzalı APT deposundan VS Code, Fedora'da .rpm'e dönüştürülür"}),
            ({"en": "tamga follow add https://github.com/sharkdp/bat", "fr": "tamga suivre ajouter https://github.com/sharkdp/bat"}, {"en": "latest release of a GitHub project", "fr": "dernière version publiée d'un projet GitHub", "tr": "bir GitHub projesinin son sürümü"}),
            ({"en": "tamga follow add https://codeberg.org/nsxiv/nsxiv --code", "fr": "tamga suivre ajouter https://codeberg.org/nsxiv/nsxiv --code"}, {"en": "a project published only as source code: rebuilt at each new version", "fr": "un projet publié seulement en code source : refait à chaque nouvelle version", "tr": "yalnızca kaynak kod olarak yayımlanan bir proje: her yeni sürümde yeniden yapılır"}),
            ({"en": "tamga follow check", "fr": "tamga suivre verifier"}, {"en": "look for new versions now", "fr": "chercher les nouvelles versions maintenant", "tr": "yeni sürümleri şimdi ara"}),
            ({"en": "tamga follow system bat", "fr": "tamga suivre systeme bat"}, {"en": "its updates now come with the system's (dnf upgrade, Software…)", "fr": "ses mises à jour arrivent maintenant avec celles du système (dnf upgrade, Logithèque…)", "tr": "güncellemeleri artık sisteminkilerle gelir (dnf upgrade, Yazılım…)"}),
            ({"en": "tamga follow take-back bat", "fr": "tamga suivre reprendre bat"}, {"en": "TAMGA takes it back and removes what it added to the system", "fr": "TAMGA le reprend et enlève ce qu'il avait ajouté au système", "tr": "TAMGA onu geri alır ve sisteme eklediklerini kaldırır"}),
        ],
    },
    {
        "name": "installer",
        "syntax": {"en": "tamga installer <program.jar> [--for deb,rpm,rpm-suse,arch,sh,tar,win-setup,win-portable] [--with-java] [--arch A] [--out folder] [--title T] [--name N] [--version V] [--icon image.png] [--category C] [--license file] [--languages fr,en,tr] [--publisher P] [--summary S] [--url U]",
                   "fr": "tamga installer <programme.jar> [--for deb,rpm,rpm-suse,arch,sh,tar,win-setup,win-portable] [--with-java] [--arch A] [--out dossier] [--title T] [--name N] [--version V] [--icon image.png] [--category C] [--license fichier] [--languages fr,en,tr] [--publisher P] [--summary S] [--url U]",
                   "tr": "tamga installer <program.jar> [--for deb,rpm,rpm-suse,arch,sh,tar,win-setup,win-portable] [--with-java] [--arch A] [--out klasör] [--title T] [--name N] [--version V] [--icon resim.png] [--category C] [--license dosya] [--languages fr,en,tr] [--publisher P] [--summary S] [--url U]"},
        "desc": {"en": "Builds all the installers of a Java program at once: Linux packages, Windows setup.exe and portable version. With --with-java, Java is included; --arch chooses the machine for Linux (aarch64: Raspberry Pi 64-bit, with the ARM Java).",
                 "fr": "Crée d'un coup tous les installateurs d'un programme Java : paquets Linux, setup.exe et version portable pour Windows. Avec --with-java, Java est inclus ; --arch choisit la machine pour Linux (aarch64 : Raspberry Pi 64 bits, avec le Java ARM).",
                 "tr": "Bir Java programının tüm yükleyicilerini tek seferde yapar: Linux paketleri, Windows setup.exe'si ve taşınabilir sürüm. --with-java ile Java eklenir; --arch Linux için makineyi seçer (aarch64: ARM Java'sıyla 64 bit Raspberry Pi)."},
        "options": [],
        "examples": [
            ("tamga installer Jeu.jar --for deb,rpm,win-setup --with-java", {"en": "", "fr": "", "tr": ""}),
            ("tamga installer Jeu.jar --for deb --with-java --arch aarch64", {"en": "for a Raspberry Pi 4 or 5 in 64-bit mode", "fr": "pour un Raspberry Pi 4 ou 5 en 64 bits", "tr": "64 bit kipte bir Raspberry Pi 4 ya da 5 için"}),
        ],
    },
    {
        "name": "windows",
        "syntax": {"en": "tamga windows <program.exe|folder> [--exe main.exe] [--for win-setup,win-portable] [--out folder] [--title T] [--version V] [--publisher P] [--icon image.png] [--license file] [--languages fr,en]",
                   "fr": "tamga windows <programme.exe|dossier> [--exe principal.exe] [--for win-setup,win-portable] [--out dossier] [--title T] [--version V] [--publisher P] [--icon image.png] [--license fichier] [--languages fr,en]",
                   "tr": "tamga windows <program.exe|klasör> [--exe ana.exe] [--for win-setup,win-portable] [--out klasör] [--title T] [--version V] [--publisher P] [--icon resim.png] [--license dosya] [--languages fr,en]"},
        "desc": {"en": "Makes a Windows installer (setup.exe: 7 languages, license, shortcuts, uninstaller in Windows \"Apps\") and a portable version from a Windows program (.exe or its folder). Works from Linux and from Windows. For 64-bit Windows 10 and 11.",
                 "fr": "Fait un installateur Windows (setup.exe : 7 langues, licence, raccourcis, désinstallation dans « Applications ») et une version portable à partir d'un programme Windows (.exe ou son dossier). Marche depuis Linux et depuis Windows. Pour Windows 10 et 11 en 64 bits.",
                 "tr": "Bir Windows programından (.exe ya da klasörü) bir Windows yükleyicisi (setup.exe: 7 dil, lisans, kısayollar, « Uygulamalar »da kaldırıcı) ve taşınabilir bir sürüm yapar. Linux'tan da Windows'tan da çalışır. 64 bit Windows 10 ve 11 için."},
        "options": [],
        "examples": [("tamga windows \"C:\\Program Files\\7-Zip\" --for win-portable", {"en": "from the folder of an installed program (see `tamga installed` on Windows)", "fr": "à partir du dossier d'un programme installé (voir `tamga installed` sous Windows)", "tr": "kurulu bir programın klasöründen (Windows'ta `tamga installed`'a bakın)"})],
    },
    {
        "name": "jar",
        "syntax": {"en": "tamga jar <package|installer> [--out folder|file.jar] [--allow-installer]", "fr": "tamga jar <paquet|installateur> [--out dossier|fichier.jar] [--allow-installer]", "tr": "tamga jar <paket|yükleyici> [--out klasör|dosya.jar] [--allow-installer]"},
        "desc": {"en": "Extracts the Java program of a package or an installer as one runnable .jar (java -jar).", "fr": "Récupère le programme Java d'un paquet ou d'un installateur en un seul .jar qui se lance (java -jar).", "tr": "Bir paketin ya da yükleyicinin Java programını çalıştırılabilir tek bir .jar olarak çıkarır (java -jar)."},
        "options": [], "examples": [],
    },
    {
        "name": "system",
        "syntax": {"en": "tamga system", "fr": "tamga system", "tr": "tamga system"},
        "desc": {"en": "What TAMGA knows about this computer (distribution, family, processor, glibc, tools), in JSON.", "fr": "Ce que TAMGA sait de cet ordinateur (distribution, famille, processeur, glibc, outils), en JSON.", "tr": "TAMGA'nın bu bilgisayar hakkında bildikleri (dağıtım, aile, işlemci, glibc, araçlar), JSON olarak."},
        "options": [], "examples": [],
    },
    {
        "name": "update",
        "syntax": {"en": "tamga update [--check] [--yes] [--json]", "fr": "tamga update [--check] [--yes] [--json]", "tr": "tamga update [--check] [--yes] [--json]"},
        "desc": {"en": "Looks for a new version of TAMGA on GitHub (file checked with SHA-256) and installs it the same way TAMGA was installed.", "fr": "Cherche une nouvelle version de TAMGA sur GitHub (fichier vérifié par SHA-256) et l'installe de la même façon que TAMGA a été installé.", "tr": "GitHub'da TAMGA'nın yeni bir sürümünü arar (dosya SHA-256 ile doğrulanır) ve TAMGA nasıl kurulduysa öyle kurar."},
        "options": [("--check", {"en": "only look", "fr": "seulement chercher", "tr": "yalnızca bak"}), ("--yes, -y", {"en": "install without asking", "fr": "installer sans demander", "tr": "sormadan kur"})],
        "examples": [],
    },
]


def md(lang):
    out = [f"## {T['title'][lang]}", "", T["intro"][lang], ""]
    out += [f"### {T['commands'][lang]}", "", "| | |", "|---|---|"]
    for c in CMDS:
        out.append(f"| [`tamga {cname(c, lang)}`](#{c['name']}-{lang}) | {c['desc'][lang].split('. ')[0].rstrip('.')}. |")
    out.append("")
    for c in CMDS:
        out.append(f'<a id="{c["name"]}-{lang}"></a>')
        out.append(f"#### `tamga {cname(c, lang)}`")
        out.append("")
        out.append(c["desc"][lang])
        out.append("")
        out.append("```")
        out.append(c["syntax"][lang])
        out.append("```")
        if c["options"]:
            out.append("")
            out.append(f"| {T['options'][lang]} | |")
            out.append("|---|---|")
            for k, v in c["options"]:
                out.append(f"| `{cell(key(k, lang))}` | {cell(v[lang])} |")
        if c["examples"]:
            out.append("")
            out.append(colon(T['examples'][lang], lang))
            out.append("")
            out.append("```sh")
            for cmd, note in c["examples"]:
                out.append(ex(cmd, lang) + (f"    # {note[lang]}" if note[lang] else ""))
            out.append("```")
        out.append("")
    out += [f"### {T['global'][lang]}", "", "| | |", "|---|---|"]
    out += [f"| `{cell(key(k, lang))}` | {cell(v[lang])} |" for k, v in GLOBAL]
    out += ["", f"### {T['formats'][lang]}", "", T["formats_text"][lang], "", f"### {T['files'][lang]}", "", T["files_text"][lang], ""]
    return "\n".join(out)


def roff(s):
    s = s.replace("\\", "\\e").replace("`", "")
    return "\n".join(("\\&" + l if l.startswith((".", "'")) else l) for l in s.split("\n"))


def man(lang):
    names = {"en": "convert Linux packages, make installers", "fr": "convertir les paquets Linux, faire des installateurs", "tr": "Linux paketlerini dönüştürür, yükleyiciler yapar"}
    h = {"en": ("NAME", "SYNOPSIS", "DESCRIPTION", "COMMANDS", "OPTIONS", "FILES", "SEE ALSO"),
         "fr": ("NOM", "SYNOPSIS", "DESCRIPTION", "COMMANDES", "OPTIONS", "FICHIERS", "VOIR AUSSI"),
         "tr": ("AD", "KULLANIM", "AÇIKLAMA", "KOMUTLAR", "SEÇENEKLER", "DOSYALAR", "AYRICA BAKINIZ")}[lang]
    o = [f'.TH TAMGA 1 "2026-12-28" "TAMGA 0.1.49" "{T["title"][lang]}"', f".SH {h[0]}", f"tamga \\- {names[lang]}", f".SH {h[1]}",
         ".B tamga", "\\fIcommand\\fR [\\fIoptions\\fR]" if lang == "en" else ("\\fIcommande\\fR [\\fIoptions\\fR]" if lang == "fr" else "\\fIkomut\\fR [\\fIseçenekler\\fR]"),
         f".SH {h[2]}", roff(T["intro"][lang]), ".PP", roff(T["formats_text"][lang]), f".SH {h[3]}"]
    for c in CMDS:
        o += [f".SS {cname(c, lang)}", "\\fI" + roff(c["syntax"][lang]) + "\\fR", ".PP", roff(c["desc"][lang])]
        for k, v in c["options"]:
            o += [".TP", f".B {roff(key(k, lang))}", roff(v[lang])]
        if c["examples"]:
            o += [".PP", colon(T["examples"][lang], lang)]
            for cmd, note in c["examples"]:
                o += [".TP", f".B {roff(ex(cmd, lang))}", roff(note[lang]) if note[lang] else "\\&"]
    o += [f".SH {h[4]}"]
    for k, v in GLOBAL:
        o += [".TP", f".B {roff(key(k, lang))}", roff(v[lang])]
    o += [f".SH {h[5]}", roff(T["files_text"][lang]), f".SH {h[6]}", "https://github.com/davidharputoglu/tamga/blob/main/docs/CLI.md"]
    return "\n".join(l for l in o if l is not None) + "\n"


def wsyn(syntax, width=88):
    # Coupe la ligne d'utilisation entre les options, jamais au milieu d'un « [--exe programme] ».
    import re
    lines, cur = [], "  "
    for tok in re.findall(r'<[^>]*>|\[[^\]]*\]|"[^"]*"|\S+', syntax):
        if len(cur) + 1 + len(tok) > width and cur.strip():
            lines.append(cur)
            cur = "      " + tok
        else:
            cur = cur + ("" if cur.endswith("  ") and not cur.strip() else " ") + tok
    lines.append(cur)
    return "\n".join(lines) + "\n"


def rust():
    def q(s):
        return '"' + s.replace("\\", "\\\\").replace('"', '\\"') + '"'
    o = ["//! Aide de chaque commande (« tamga help <commande> »), dans la langue du système.",
         "//! Fichier créé par tools/cli_docs.py : modifiez ce script, pas ce fichier.", "",
         "/// Texte d'aide d'une commande, en anglais, français ou turc (selon LANG / LC_ALL).",
         "pub fn help(cmd: &str, lang: &str) -> Option<String> {",
         '    let l = if lang.starts_with("fr") { 1 } else if lang.starts_with("tr") { 2 } else { 0 };',
         "    let t: [&str; 3] = match cmd {"]
    for c in CMDS:
        texts = []
        for lang in LANGS:
            def w(text, indent):
                return textwrap.fill(text.replace("`", ""), width=88, initial_indent=indent, subsequent_indent=indent) + "\n"
            s = f"tamga {cname(c, lang)}\n\n" + w(c["desc"][lang], "")
            s += "\n" + colon(T["syntax"][lang], lang) + "\n" + wsyn(c["syntax"][lang])
            if c["options"]:
                s += "\n" + colon(T["options"][lang], lang) + "\n" + "".join(f"  {key(k, lang)}\n" + w(v[lang], "      ") for k, v in c["options"])
            if c["examples"]:
                s += "\n" + colon(T["examples"][lang], lang) + "\n" + "".join(f"  {ex(cmd, lang)}\n" + (w(n[lang], "      ") if n[lang] else "") for cmd, n in c["examples"])
            s += "\n" + {"en": "Full guide: man tamga", "fr": "Guide complet : man tamga", "tr": "Tam kılavuz: man tamga"}[lang] + "\n"
            texts.append(s)
        o.append(f"        {' | '.join(q(n) for n in [c['name']] + c.get('aliases', []))} => [{', '.join(q(x) for x in texts)}],")
    o += ["        _ => return None,", "    };", "    Some(t[l].to_string())", "}", "",
          "/// Commandes qui ont une aide.", "pub const COMMANDS: &[&str] = &[" + ", ".join(q(c["name"]) for c in CMDS) + "];", ""]
    return "\n".join(o)


if __name__ == "__main__":
    root = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
    os.makedirs(os.path.join(root, "docs", "man"), exist_ok=True)
    flags = {"en": "🇬🇧 English", "fr": "🇫🇷 Français", "tr": "🇹🇷 Türkçe"}
    head = "# TAMGA — CLI\n\n" + " · ".join(f"[{flags[l]}](#{T['title'][l].lower().replace(' ', '-')})" for l in LANGS) + "\n\n"
    with open(os.path.join(root, "docs", "CLI.md"), "w", encoding="utf-8") as f:
        f.write(head + "\n\n---\n\n".join(md(l) for l in LANGS))
    for l in LANGS:
        name = "tamga.1" if l == "en" else f"tamga.{l}.1"
        with open(os.path.join(root, "docs", "man", name), "w", encoding="utf-8") as f:
            f.write(man(l))
    with open(os.path.join(root, "core", "src", "clihelp.rs"), "w", encoding="utf-8") as f:
        f.write(rust())
    print("docs/CLI.md, docs/man/tamga{,.fr,.tr}.1, core/src/clihelp.rs")
