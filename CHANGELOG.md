# Changelog

Toutes les modifications notables de TAMGA sont documentées dans ce fichier.
Format basé sur [Keep a Changelog](https://keepachangelog.com/).

## [0.1.49] - 2026-12-28 — Langues et sous-titres du DVD

### Ajouté
- **Plusieurs langues** sur le DVD vidéo (Linux) : toutes les pistes de son des vidéos sont gardées (8 au plus) et
  **rangées par langue** : une piste « Français », une piste « Anglais »… (une vidéo qui n'a pas une langue garde sa
  propre piste à cette place). Chaque piste porte sa langue, que les lecteurs montrent.
- **Sous-titres** : ceux qui sont dans la vidéo (texte : SRT, ASS, MOV, WebVTT) et les fichiers posés à côté avec le
  même nom (« film.srt », « film.fr.srt », « film.English.srt »…) sont pris tout seuls ; « + Sous-titres » dans la
  ligne d'une vidéo en ajoute d'autres (.srt, .ass, .ssa, .vtt). Ils sont dessinés sur le DVD (texte avec un contour
  noir, accents compris ; les vieux fichiers en Windows-1252 sont lus correctement ; les marques de style sont
  enlevées), rangés par langue comme le son.
- Partie **« Langues et sous-titres »** de l'écran : la langue de chaque piste (corrigeable), retirer une piste de
  sous-titres, « Sous-titres affichés dès le début », taille (petite, moyenne, grande) et couleur (blanc ou jaune).
- **Page « Langues » dans le menu** (case cochée d'office, quand il y a de quoi choisir) : deux colonnes « Son » et
  « Sous-titres » (avec « Sans sous-titres ») ; le choix fait à la télécommande est gardé pour le film.
- La qualité choisie compte la place des pistes en plus (un DVD lit 9,8 Mbit/s au plus en tout).
- Ligne de commande : `tamga disque dvd-video` garde toutes les langues et prend les sous-titres tout seul ;
  `--liste` montre les langues de chaque vidéo ; `--sous-titres-affiches`.

### Tests
- Unitaires : codes de langue (fre → fr, English → en…), fichiers de sous-titres à côté d'une vidéo, nettoyage des
  sous-titres (Windows-1252, marques de style), pistes lues dans une vidéo (son, sous-titres texte, images de
  sous-titres ignorées), rangement par langue, boutons du menu des langues, fichier de dvdauthor (langues,
  sous-titres, choix du menu mis au début du film) ; un vrai DVD avec deux langues et deux pistes de sous-titres.
- Test du graveur (Linux) : DVD fait en ligne de commande avec deux langues et des sous-titres (dans la vidéo et en
  .srt à côté) : deux pistes AC-3 et deux pistes de sous-titres dans la vidéo du DVD, et le texte bien dessiné.

## [0.1.48] - 2026-12-28 — Disques de fichiers vidéo (DivX, MKV, MP4)

### Ajouté
- **Fichiers vidéo sur un disque** (Linux et Windows), dans « Faire un disque vidéo (DVD, VCD, DivX, MKV, MP4…) » :
  la « Sorte de disque » a un second groupe, « Fichiers vidéo sur un disque (lecteur DivX, télé, console,
  ordinateur) » :
  - **DivX (AVI)** pour les lecteurs de DVD « DivX » : vidéo Xvid marquée DX50, son MP3, image jusqu'à 720 × 576
    (720 × 480 à 30 images/s), 30 images/s au plus (une vidéo à 50 ou 60 images/s passe à 25 ou 30), débit du
    profil « Home Theater » des lecteurs ;
  - **MKV (H.264)** et **MP4 (H.264)** : jusqu'à 1920 × 1080, son AAC ; **MKV (HEVC / H.265)** : plus petit pour la
    même qualité, pour les appareils récents ;
  - TAMGA choisit tout seul la taille de l'image de chaque vidéo (jamais agrandie, proportions gardées, téléphone
    tenu debout compris) et sa qualité (une vidéo en 1080p reçoit plus qu'une vieille vidéo en 480p) ;
  - **« Remplir tout le disque »** : la qualité qui prend toute la place du disque mis (CD, DVD ou Blu-ray ; un DVD
    de 4,7 Go si aucun n'est mis), jusqu'à la qualité la plus haute du format ;
  - les fichiers ont des noms simples que tous les lecteurs lisent (« 01 Vacances a Metz.avi ») et sont gravés sur
    un disque de données clôturé (vitesse, essai, vérification, plusieurs copies) ;
  - **« Enregistrer les vidéos dans un dossier… »** : seulement les fichiers convertis, pour une clé USB ou une télé.
- **Encodeurs installés tout seuls** : ffmpeg s'il manque (Linux : gestionnaire de paquets ; Windows : winget) ;
  Fedora et openSUSE livrent un ffmpeg sans H.264 ni HEVC : TAMGA demande **une seule fois** (bouton « Installer »)
  avant d'ajouter **RPM Fusion** (Fedora, RHEL et dérivées) ou **Packman** (openSUSE) et de mettre le ffmpeg
  complet ; ensuite il le fait sans redemander. Si vous refusez, ou si le dépôt ne peut pas servir ce jour-là
  (paquets pas encore à jour), le H.264 se fait quand même avec OpenH264, livré par Fedora et openSUSE (image un
  peu moins belle pour la même place).
- Ajouter des vidéos sans ffmpeg : TAMGA l'installe d'abord, puis lit les vidéos (avant, elles étaient refusées).
- Ligne de commande : `tamga disque divx | mkv | hevc | mp4 <vidéos ou dossiers…>` avec `--qualite-normale`,
  `--titre`, `--dossier DOSSIER`, `--liste` (taille et qualité de chaque vidéo), `--graveur`, `--vitesse`,
  `--essai`, `--verifier`, `--copies`, `--oui` (ajoute aussi RPM Fusion ou Packman s'il le faut).

### Non fait
- **Blu-ray et AVCHD** (prévus ici) : le seul outil libre qui les fabrique est tsMuxeR ; son essai a été arrêté
  par une vérification de sécurité automatique. Ils viendront plus tard si c'est redemandé.

### Tests
- Unitaires : taille d'image (DivX 720 × 400 pour du 16:9, 640 × 480 pour du 4:3, DVD 16:9 anamorphique, téléphone
  debout, 4K → 1080p, 120 → 60 images/s, petite vidéo jamais agrandie) ; qualité (film de 90 min en DivX sur un CD,
  plafond sur un DVD, qualité normale, deux vidéos de tailles différentes, trop long refusé) ; noms de fichiers ;
  arguments de ffmpeg ; scripts RPM Fusion et Packman ; vraies conversions DivX, MKV, HEVC et MP4 (vidéo sans son
  comprise).
- Test du graveur : Linux (tailles choisies, fichiers lus par ffprobe, DivX gravé sur un disque d'essai présenté
  comme un CD-R puis relu) ; **Fedora et openSUSE** (ffmpeg de la distribution sans H.264, TAMGA ajoute RPM Fusion
  ou Packman avec --oui, puis fait un MKV H.264 — avec OpenH264 si le dépôt ne sert pas — et un MKV HEVC) ; Windows
  (MP4 et DivX enregistrés dans un dossier).

## [0.1.47] - 2026-12-28 — VCD, SVCD et CVD (vidéos sur un CD)

### Ajouté
- **« Faire un disque vidéo (DVD, VCD, SVCD, CVD) »** (Linux) : l'écran du DVD vidéo a une case « Sorte de disque » :
  - **VCD** : sur un CD, environ 80 minutes, qualité d'une cassette vidéo (352 × 288, ou 352 × 240 en NTSC) ;
  - **SVCD** : sur un CD, image plus belle (480 × 576, ou 480 × 480 en NTSC), environ 35 à 60 minutes ;
  - **CVD** : sur un CD, entre les deux (352 × 576, ou 352 × 480 en NTSC) ;
  - les lecteurs de DVD de salon les lisent aussi ; son MPEG audio 224 kbit/s, image 4:3 avec bandes noires s'il le
    faut (jamais d'image coupée ni déformée), une vidéo sans son reçoit un silence, une piste par vidéo.
- **« Remplir tout le disque »** marche aussi pour le SVCD et le CVD : TAMGA calcule la qualité pour prendre toute
  la place du CD mis (ou d'un CD de 80 minutes), jusqu'à la qualité la plus haute de ce disque. Pour le VCD, la case
  est grisée et l'écran dit pourquoi : sa norme impose une qualité fixe, que les lecteurs attendent.
- La barre de place compte sur le CD mis ; « Ces vidéos sont trop longues pour ce CD » si elles ne tiennent pas ; un
  DVD mis dans le graveur est refusé (il faut un CD-R ou CD-RW).
- Gravure d'un coup avec cdrdao (vitesse, essai, plusieurs copies comme pour les autres disques), ou **« Enregistrer
  l'image (CUE/BIN)… »** pour la graver plus tard (« Graver une image de disque », ou un autre programme).
- ffmpeg, vcdimager et cdrdao sont installés par TAMGA s'ils manquent (un mot de passe). Sous Windows, l'écran dit
  que c'est pour l'instant sous Linux seulement.
- Ligne de commande : `tamga disque vcd | svcd | cvd <vidéos ou dossiers…>` avec `--ntsc`, `--qualite-normale`,
  `--titre`, `--image FICHIER.cue`, `--liste`, `--graveur`, `--vitesse`, `--essai`, `--copies`, `--oui`.

### Modifié
- L'écran « Faire un DVD vidéo » devient « Faire un disque vidéo (DVD, VCD, SVCD, CVD) » ; chapitres et menu restent
  pour le DVD (un CD vidéo n'en a pas ici).

### Tests
- Unitaires : qualité choisie pour chaque sorte de CD (fixe pour le VCD, remplir pour le SVCD et le CVD, trop long
  refusé) ; une vraie image de VCD, SVCD et CVD faite par vcdimager (pistes, nom du .bin dans le .cue).
- Test du graveur (Linux) : vcdimager installé par TAMGA (--oui), image VCD NTSC lue par vcd-info (« VCD 2.0 »), image
  SVCD (« SVCD »), CVD gravé sur un disque d'essai présenté comme un CD-R (faux cdrdao : vitesse, 3 pistes
  MODE2), DVD refusé. Windows : le VCD dit « seulement sous Linux ».

## [0.1.46] - 2026-12-28 — Menu du DVD vidéo (comme les DVD du commerce)

### Ajouté
- **Menu du DVD** (« Faire un DVD vidéo », Linux), case « Mettre un menu » cochée d'office :
  - page d'accueil : titre du DVD, « Lire tout » (« Lire » pour une seule vidéo), « Vidéos » (s'il y en a
    plusieurs), « Chapitres » ;
  - pages « Vidéos » et « Chapitres » : l'image de chaque vidéo et de chaque chapitre (prise dans la vidéo), son
    nom et son moment, 6 par page, avec « Précédent », « Suivant » et « Menu » ; case « Page des chapitres, avec
    leur image » ;
  - on choisit avec les flèches de la télécommande ; le bouton choisi s'allume (couleur au choix) ;
  - couleurs toutes prêtes (les thèmes des pochettes), fond uni, dégradé ou image à vous, police, couleur du texte ;
  - **musique de fond** (tout format de musique) qui tourne en boucle (10 s à 2 min) ;
  - aperçu de chaque page, avec le bouton choisi au départ ; marges gardées pour les télés qui coupent les bords ;
  - à la fin du film, le DVD revient au menu.
- Fabriqué par TAMGA avec ffmpeg (chaque page en vidéo de menu), spumux (les boutons) et dvdauthor ; étape
  « Fabrication du menu » pendant la gravure. En ligne de commande, le DVD commence tout de suite (le menu se
  dessine dans l'écran de TAMGA).

### Corrigé
- Windows, clé USB écrite telle quelle : une écriture ou une lecture refusée un court moment par Windows est
  réessayée jusqu'à 5 fois, de plus en plus espacées (comme Rufus) ; l'erreur dit où elle s'est produite.

### Tests
- Unitaires : liste des chapitres, commandes des boutons, fichier des boutons pour spumux (coordonnées paires,
  flèches), fichier de dvdauthor avec menus ; un vrai DVD avec menu (page avec deux boutons, musique) : VIDEO_TS.VOB
  présent ; petite image d'une vidéo.

## [0.1.45] - 2026-12-28 — Importer une pochette et la refaire à la bonne taille

### Ajouté
- **« Importer une pochette… »** dans « Faire une pochette » :
  - lit les images JPG, PNG, WebP, BMP, GIF, TIFF, ICO, et la première page d'un **PDF** (Linux : l'outil qui lit
    les PDF, poppler-utils, est installé s'il manque ; Windows : TAMGA dit d'exporter la page en image) ;
  - **reconnaît ce que c'est à sa forme** (largeur ÷ hauteur, avec une marge pour les scans) : devant de CD (carré),
    étiquette ronde (carré aux coins vides autour d'un rond), livret de CD ouvert (2 pages), arrière de CD avec
    les tranches, jaquette de DVD entière, devant de DVD seul, jaquette de Blu-ray entière, devant de Blu-ray seul,
    ou simple image ; un menu **« C'est… »** corrige si besoin ;
  - **refait chaque partie panneau par panneau** : le devant de la source va sur le devant, la tranche sur les
    tranches (retournée pour la tranche gauche d'un CD), le dos sur le dos ; une jaquette de DVD devient ainsi une
    jaquette de Blu-ray, un devant de CD, une étiquette ronde ;
  - **façon de l'adapter** : automatique (panneau par panneau, conseillé), remplir (coupe ce qui dépasse), tout
    montrer (avec des bandes), étirer ;
  - **« Écrire aussi les textes de TAMGA par-dessus »** (décochée d'office) ; décochée, TAMGA écrit ses textes
    seulement là où la pochette importée ne va pas (par exemple le dos d'une jaquette faite d'un simple devant).
- **« Cette partie en image ou PDF… »** (remplace « Étiquette en image ») : la partie montrée s'enregistre en PNG,
  JPG, WebP, BMP, TIFF (transparence gardée en PNG, WebP et TIFF ; fond blanc en JPG et BMP) ou en PDF à la vraie
  taille avec ses traits de coupe ; l'étiquette ronde à 600 points par pouce.

### Tests
- Unitaires : une partie enregistrée dans les six formats (taille, transparence), format inconnu refusé, image
  TIFF importée, page d'un PDF importée (pdftoppm).

## [0.1.44] - 2026-12-28 — DVD vidéo pour lecteur de salon (Linux), « Remplir tout le disque »

### Ajouté
- **« Faire un DVD vidéo (lecteur de salon) »** (accueil, « Graver et copier ») :
  - vidéos de toutes sortes (MP4, M4V, MKV, WebM, AVI, MOV, WMV, FLV, MPEG, VOB, TS/M2TS, 3GP, OGV, DivX, MXF,
    DV…) ; un dossier donne ses vidéos dans l'ordre des noms ; vidéos glissées sur l'écran ; ↑ ↓ pour ranger ;
  - **PAL** (France, Europe, Afrique, Asie, Océanie) ou **NTSC** (Amérique du Nord, Japon, Corée) ;
  - un titre qui enchaîne toutes les vidéos ; **chapitres** au début de chaque vidéo et toutes les 5 minutes
    (ou 10, 15, 30, ou un par vidéo seulement) ;
  - **TAMGA choisit tout seul** la taille de l'image (720 × 576/480, ou 352 de large pour les vidéos très
    longues) et le format (16:9 si la plupart des vidéos sont larges, sinon 4:3) ; bandes noires s'il le faut,
    jamais d'image coupée ni déformée (vidéos de téléphone debout comprises) ; une vidéo sans son reçoit un
    silence ; son AC-3 stéréo ;
  - **« Remplir tout le disque »** (cochée d'office, comme DeVeDe) : la qualité est calculée pour prendre toute
    la place du DVD (4,7 Go, ou la place du disque mis : DVD double couche compris), jusqu'à la qualité la plus
    haute qu'un DVD permet (une vidéo courte ne remplit donc pas tout le disque : TAMGA le dit) ; décochée :
    qualité normale ; trop long même à la qualité la plus basse : dit clairement, avec quoi faire ;
  - la qualité prévue s'affiche (« excellente — image 720 × 576, 16:9 ») et la barre de remplissage montre la place ;
  - **graver** le DVD (options de la 0.1.41 : vitesse, essai, vérification, plusieurs disques ; l'image est gardée
    pendant l'essai et les copies) ou **enregistrer l'image ISO** (UDF, ce que lisent les lecteurs de salon) ;
  - ffmpeg, dvdauthor et genisoimage installés s'ils manquent (un mot de passe) ; place libre vérifiée avant de
    commencer.
- Sous Windows : le bouton est là, et l'écran dit clairement que le DVD vidéo se fait pour l'instant sous Linux
  seulement (dvdauthor n'existe pas en version à jour pour Windows).
- Ligne de commande : `tamga disque dvd-video <vidéos ou dossiers…>` avec `--ntsc`, `--qualite-normale`,
  `--chapitres N`, `--titre`, `--iso FICHIER.iso`, `--liste`, et les options de gravure.
- Guide : « Faire un DVD vidéo » (Linux).

### Tests
- Unitaires : choix de la qualité et de la taille d'image (remplir ou non, très long, trop long), filtres
  d'image (bandes noires, téléphone debout, PAL/NTSC, 16:9/4:3), chapitres, fichier de dvdauthor, nom du disque,
  lecture de ce que dit ffprobe ; un vrai DVD vidéo fait avec ffmpeg, dvdauthor et genisoimage : VIDEO_TS, UDF,
  MPEG-2 720 × 576 16:9, son AC-3, les deux vidéos bout à bout.
- Test du graveur, Linux : outils installés par TAMGA (`--oui`), `--liste`, image ISO NTSC (UDF, nom du disque),
  DVD gravé et vérifié sur un disque d'essai, CD refusé. Windows : « seulement sous Linux » dit clairement.

## [0.1.43] - 2026-12-28 — Pochettes en couleurs (CD, DVD, Blu-ray)

### Ajouté
- **« Faire une pochette (CD, DVD, Blu-ray) »** (accueil, « Graver et copier »), comme Nero CoverDesigner :
  - parties : **devant du CD** (livret, 120 × 120 mm), **arrière du CD** avec ses deux tranches (150 × 118 mm,
    tranches de 6,5 mm), **étiquette ronde** du disque (117 mm, trou de 41 mm), **boîtier DVD**
    (273 × 183 mm : dos 129,5, tranche 14, devant 129,5) et **boîtier Blu-ray** (269 × 148 mm : dos 128,5,
    tranche 12, devant 128,5) ;
  - **couleurs** : dix thèmes tout prêts (Nuit, Turquoise, Coucher de soleil, Forêt, Océan, Papier ancien, Rock,
    Pastel, Noir et or, Blanc), fond uni, dégradé de deux couleurs (de haut en bas, de gauche à droite, deux
    diagonales, en rond) ou **image de fond** (assombrie un peu d'office pour lire le texte), couleur du texte et
    du 2e texte, cinq polices (moderne, classique, machine à écrire, écrite à la main, affiche) ;
  - **titre, artiste, photo, petit texte au dos** : déplacés en les faisant glisser sur l'aperçu, tailles
    réglables, « Remettre à leur place » ;
  - **liste des morceaux** remplie toute seule depuis le CD audio (titre, artiste, durée) ou les fichiers à
    graver, modifiable ; une ou deux colonnes selon la longueur ; tranches écrites « Titre — Artiste » ;
  - **PDF à la vraie taille** sur des feuilles A4 (les petites parties ensemble, les jaquettes en largeur), avec
    les traits de coupe et de pliage et les cercles de l'étiquette ; bouton « Ouvrir le PDF pour l'imprimer » ;
  - **étiquette en image PNG** (600 points par pouce, trou et bord transparents) pour les imprimantes qui
    impriment sur les disques, avec leur propre logiciel. (LightScribe et LabelFlash ne sont pas pris en charge.)
- Guide : « Faire une pochette ».

### Tests
- Unitaires : tailles des parties, mise en pages A4, PDF (pages, tailles en points, table des positions, lu par
  pdfinfo), images lues pour l'écran (PNG avec transparence, JPEG) et enregistrées, image illisible refusée.

## [0.1.42] - 2026-12-28 — CD audio (musique de tous les formats, son des vidéos, pause, CD-TEXT)

### Ajouté
- **« Faire un CD audio (musique) »** (accueil, « Graver et copier ») :
  - morceaux de toutes sortes : MP3, FLAC, WAV, OGG, Opus, AAC/M4A, ALAC, WMA, AIFF, APE, WavPack, MPC… et le
    **son des vidéos** (MP4, MKV, AVI, WebM…) ; un dossier donne ses morceaux dans l'ordre des noms ; les morceaux
    se glissent aussi sur TAMGA (accueil ou écran du CD audio) ;
  - tout est converti en musique de CD (44,1 kHz, 16 bits, stéréo) par ffmpeg ; un morceau dure au moins
    4 secondes (norme du CD) ;
  - liste avec titre et artiste de chaque morceau (pris dans le fichier, modifiables), durée, ↑ ↓ pour ranger,
    × pour retirer ; 99 morceaux au plus ;
  - **pause entre les morceaux** : de 0 (morceaux enchaînés) à 10 secondes, 2 d'office (comme les CD du commerce) ;
  - **CD-TEXT** (Linux) : titre et artiste du CD et de chaque morceau, lus par les lecteurs de voiture et les
    chaînes hi-fi qui le savent (lettres sans accent du latin-1 changées : ş → s) ; Windows ne sait pas l'écrire :
    TAMGA le dit ;
  - **barre de remplissage en minutes** (« 47 min 05 s sur 79 min 57 s — il reste… ») ; trop long : dit
    clairement, avec quoi faire ;
  - morceaux **protégés contre la copie (DRM)**, fichiers sans son ou illisibles : refusés clairement, un par un ;
  - options de gravure de la 0.1.41 : vitesse, essai d'abord (Linux), plusieurs disques ; la musique convertie
    est gardée pendant l'essai et les copies (pas reconvertie).
- Gravure d'un seul coup : Linux avec cdrdao (installé avec ffmpeg s'ils manquent, un mot de passe), Windows avec
  IMAPI2 (ffmpeg installé avec winget, sans droits d'administrateur). Windows : les pistes sont gravées sans trou
  de 2 secondes ajouté (les pauses voulues sont dans la musique).
- Ligne de commande : `tamga disque cd-audio <morceaux ou dossiers…>` avec `--pause N`, `--titre`, `--artiste`,
  `--sans-titres`, `--liste` (montrer seulement les morceaux et la durée), et les options de gravure.
- Guide : « Faire un CD audio ». Glisser de la musique sur l'accueil ouvre le CD audio ; glisser une image de
  disque sur l'accueil l'ouvre aussi sous Windows (avant, l'assistant des programmes Windows s'ouvrait).

### Tests
- Unitaires : durées et place (4 s au moins, 2 s au début, pauses), lecture de ce que dit ffprobe (étiquettes,
  pochette qui n'est pas une vidéo, DRM, sans son), CD-TEXT (latin-1, lettres turques, guillemets), .toc relu par
  cdrdao ; conversions FLAC, OGG, WAV 24 bits, AAC et son d'une vidéo ; un CD audio gravé jusqu'à un faux cdrdao
  (vitesse, essai, CD-TEXT, pauses).
- Test du graveur, Linux : sans ffmpeg, TAMGA l'installe (`--oui`) ; morceaux de toutes sortes lus, protégé
  refusé ; refus sur un disque qui n'est pas un CD ; CD audio avec essai puis gravure jusqu'à un faux cdrdao
  (vitesse, CD-TEXT, pause de 3 s, 6 pistes). Windows : ffmpeg installé par TAMGA (winget), morceaux lus ; deux
  pistes de 5 s et une de 10 s donnent la même image IMAPI2 (pas de trou ajouté).

## [0.1.41] - 2026-12-28 — Options de gravure comme dans Nero (vitesse, essai, tampons, vérification, plusieurs disques)

### Ajouté
- **« Options de gravure »** dans « Graver des fichiers » et « Graver une image de disque » :
  - **Vitesse** : toutes celles que le graveur accepte avec le disque mis (Linux : xorriso -list_speeds ;
    Windows : IMAPI2), ou « La plus rapide (conseillé) ». Linux : `speed=` / `-speed` de xorriso, `--speed` de
    cdrdao ; Windows : SetWriteSpeed.
  - **Faire d'abord un essai (le laser reste éteint)** : toute la gravure est faite sans rien écrire, puis la
    vraie gravure suit si l'essai réussit. Linux seulement (Windows ne sait pas le faire), et seulement avec les
    CD-R, CD-RW, DVD-R et DVD-RW (les DVD+R, DVD+RW et Blu-ray ne le permettent pas : TAMGA le dit). Un essai
    n'efface rien : sur un disque à effacer, il est refusé clairement. cdrtools n'a pas de version officielle
    pour Windows : l'essai n'y est donc pas ajouté.
  - **Vérifier le disque après la gravure** (cochée d'office) : disque de fichiers relu et chaque fichier
    comparé à sa somme MD5 notée en gravant (Linux) ; image relue par morceaux et comparée octet pour octet
    (Linux) ; sous Windows, les fichiers du disque comparés à ceux de l'ordinateur (une image .iso est montée
    pour la comparaison ; si Windows ne voit pas encore le disque gravé, il est éjecté et rentré). Un disque
    abîmé est repéré.
  - **Nombre de disques à graver** : après chaque disque, TAMGA attend tout seul le disque vierge suivant
    (« Arrêter » pour finir plus tôt).
  - Protection contre les coupures d'écriture (Burn-Proof et autres) : mise d'office quand le graveur la connaît.
- Pendant la gravure : **tampon de TAMGA** et **tampon du graveur** (Windows : tampon de Windows), **vitesse
  réelle** (« 16x ») et **temps restant** ; étapes « Essai » et « Vérification du disque ».
- Ligne de commande : `--vitesse 16x` (ou 16, 4234k, max), `--essai`, `--essai-seul`, `--verifier`,
  `--copies N`, et `tamga disque vitesses`.

### Tests
- Unitaires : vitesses de xorriso, lignes de tampon (xorriso, cdrdao), essai possible selon le disque,
  arguments de xorriso ; sur un disque d'essai (fichier) : l'essai n'écrit rien, gravure vérifiée (fichiers et
  image), disque abîmé repéré, essai refusé sur un disque à effacer ; comparaison de fichiers (Windows).
- Test du graveur, Linux : `vitesses`, `--essai-seul` (disque resté vide), `--essai --verifier --vitesse 8x`,
  image vérifiée, refus. Windows : programme de gravure avec vitesse et disque gardé, vitesses d'un graveur
  absent, essai refusé clairement.

## [0.1.40] - 2026-12-28 — Clé USB d'installation de Windows (et autres .iso qui démarrent en UEFI)

### Ajouté
- « Mettre une image sur une clé USB » accepte maintenant les **.iso d'installation de Windows** (10, 11), et
  les autres .iso qui démarrent un ordinateur UEFI sans être la copie d'un disque (\EFI\BOOT\BOOT….EFI
  dedans) :
  - la clé est **formatée en FAT32** (une partition démarrable ; 32 Go au plus sous Windows) et les fichiers de
    l'image y sont **copiés** ;
  - **install.wim**, trop gros pour FAT32 (4 Go au plus par fichier), est **découpé** en install.swm,
    install2.swm… : l'installation de Windows les lit telle quelle ;
  - puis tout est relu : mêmes fichiers, mêmes tailles ; ceux qui démarrent l'ordinateur (efi, boot), octet
    pour octet.
- La clé démarre les ordinateurs **UEFI** (presque tous ceux d'après 2012) : TAMGA le dit avant d'écrire.
- Linux : formatage (sfdisk, mkfs.vfat), image montée, fichiers copiés, découpe avec wimlib ; s'il manque
  dosfstools, fdisk ou wimlib, TAMGA les installe (étape « Installation des outils pour la clé », un mot de
  passe ; `--oui` en ligne de commande). Windows : Initialize-Disk, New-Partition, Format-Volume, image
  montée, robocopy, découpe avec dism (tout est déjà dans Windows).
- Un fichier de 4 Go ou plus, autre que install.wim : expliqué clairement (il ne tient pas sur une clé FAT32).

### Tests
- Unitaires : ISO qui démarre en UEFI sans être hybride (dossiers EFI\BOOT lus dans l'ISO), place nécessaire,
  nom du volume.
- Test du graveur, Linux : une fausse ISO de Windows avec un vrai install.wim, écrite sur un disque d'essai
  (loop) avec une découpe à 2 Mo ; sans dosfstools, TAMGA refuse sans `--oui` puis l'installe avec ; partition
  FAT32 démarrable, bootx64.efi et bootmgr identiques, install.wim découpé et relu par wimlib (données
  identiques). Windows : la même chose sur un disque virtuel (VHD), install.wim fait par dism, install.swm relu
  par dism.

## [0.1.39] - 2026-12-28 — Mettre une image sur une clé USB (pour démarrer un PC)

### Ajouté
- **« Mettre une image sur une clé USB (pour démarrer un PC) »** (Linux et Windows) : une .iso de Linux
  (Ubuntu, Fedora, Mint, Debian… : les images « hybrides ») ou une image de disque .img (Raspberry Pi…) est
  copiée telle quelle sur la clé, puis **relue et comparée** à l'image. Barre de remplissage de la clé.
- **Sécurité** :
  - seules les clés et disques USB sont proposés, jamais le disque du système ;
  - un disque de plus de 256 Go est signalé (« vérifie que ce n'est pas un disque de sauvegarde ») ;
  - rien n'est écrit sans « J'accepte que tout ce qu'il y a sur cette clé soit effacé » (`--effacer` en
    ligne de commande) ;
  - juste avant d'écrire, l'étape administrateur vérifie que c'est toujours la même clé (taille, numéro de
    série, USB) : sinon rien n'est écrit.
- Linux : la clé est démontée, ses anciennes signatures effacées (wipefs), l'image écrite par morceaux de
  32 Mo (chacun vérifié sur la clé avant le suivant), puis relue sans passer par le cache. Un seul mot de passe
  (pkexec ; sudo en ligne de commande), et le script n'est écrit dans aucun fichier.
- Windows : la fenêtre « Voulez-vous autoriser… » ; la clé est vidée, l'image écrite (le début de la clé en
  dernier, pour que Windows ne s'en mêle pas pendant l'écriture), puis relue. TAMGA prévient : si Windows
  propose de « formater » la clé, répondre Annuler.
- Expliqué clairement : une image d'installation de Windows (elle ne démarre pas si on la copie telle quelle),
  une image de données sans table de partitions, une clé trop petite, une clé occupée par un programme.
- Ligne de commande : `tamga cle liste`, `tamga cle image <image>`, `tamga cle ecrire <image> --effacer`
  (`tamga usb list | image | write … --erase`).

### Tests
- Unitaires : liste des clés (seulement USB, jamais un disque monté en « / »), genre d'image (hybride,
  Windows par son nom ou par sa racine, données, .img GPT), lignes d'avancement, écriture et relecture d'une
  clé d'essai avec le vrai script.
- Test du graveur, Linux : une ISO hybride écrite sur un disque d'essai (loop) qui contient un système de
  fichiers monté : démonté, écrit, relu, identique ; refus sans `--effacer`, d'une image qui ne démarre pas,
  d'une clé trop petite. Windows : écrite en administrateur sur un vrai disque virtuel (VHD), relue, identique.
- Essayé aussi à la main : clé qui a changé (taille, numéro de série, pas USB) et clé occupée : refusées,
  rien n'est écrit.

## [0.1.38] - 2026-12-28 — Images DAEMON Tools / Alcohol 2.0 (.mdx, .mds version 2)

### Ajouté
- « Graver une image de disque » et « Convertir une image de disque » lisent les images **.mdx** de DAEMON Tools
  et les **.mds de version 2** (DAEMON Tools, Alcohol 2.0, avec leur .mdf) :
  - description du disque chiffrée (AES-256) et compressée : TAMGA la déchiffre lui-même ;
  - données compressées par groupes de secteurs ;
  - données **chiffrées** : sans mot de passe choisi (TAMGA les ouvre directement) ou **avec un mot de passe**
    (le champ « Mot de passe de l'image » apparaît ; en ligne de commande `--mot-de-passe` / `--password`) ;
  - CD de données, CD mixtes (prégap gardé dans l'image ou non), DVD.
- Le nom « Image DAEMON Tools » s'affiche, à l'écran et en ligne de commande.

### Tests
- Images MDX et MDS 2 faites par le test (simples, compressées, chiffrées sans et avec mot de passe, mixtes) :
  relues aussi par CDEmu (libMirage), qui trouve exactement les mêmes données que TAMGA.
- Test du graveur (Linux et Windows) : ces images décrites, converties (le même .iso compressé ou non, chiffré
  ou non), mot de passe absent puis bon.

## [0.1.37] - 2026-12-28 — Images PowerISO, gBurner, MagicISO, Roxio, Easy CD Creator, BlindWrite, CSO, .gz/.xz

### Ajouté
- « Graver une image de disque » et « Convertir une image de disque » lisent aussi :
  - **.daa** (PowerISO, formats 1 et 2 : zlib, LZMA avec ou sans filtre x86 ; découpée en .part01.daa,
    .part001.daa ou .d00… ; **protégée par un mot de passe** : TAMGA le demande) ;
  - **.gbi** (gBurner, même format que PowerISO, table brouillée autrement) ;
  - **.uif** (MagicISO : blocs zlib ; **protégée par un mot de passe** (DES) ; disques mixtes, qui contiennent
    une image Nero ou la liste des pistes) ;
  - **.c2d** (Roxio / WinOnCD : pistes, index, prégap) ;
  - **.cif** (Easy CD Creator : données mode 1 et mode 2, musique) ;
  - **.b5t / .b6t** (BlindWrite 5 et 6, données dans .b00, .b01… ; même si les fichiers ont été renommés) ;
  - **.cso** (images PSP compressées) ;
  - les images **compressées en .gz ou .xz** : « jeu.iso.gz », « jeu.iso.xz », « jeu.nrg.gz », et un
    « jeu.bin.gz » nommé par son .cue.
- Le nom du programme d'origine s'affiche (« Image PowerISO », « Image MagicISO »…), à l'écran et en ligne
  de commande. Le mot de passe (`--mot-de-passe` / `--password`) marche aussi pour .daa, .gbi et .uif.

### Corrigé
- Image Nero dont la dernière piste « finit » après les données (erreur des images faites par MagicISO) : la
  piste s'arrête où commencent les informations de fin.

### Tests
- Chaque format a son essai (fichiers faits par TAMGA, avec et sans mot de passe, disques de fichiers et
  disques mixtes). Les mêmes fichiers d'essai ont été relus par deux autres programmes libres, CDEmu
  (libMirage) et uif2iso : ils trouvent exactement les mêmes données que TAMGA.
- Test du graveur (Linux et Windows) : description, conversion octet pour octet, mot de passe (absent, faux,
  bon), disques mixtes (piste de données et musique intactes), gravure d'un .daa sur le disque d'essai.

## [0.1.36] - 2026-12-28 — Barre de remplissage du disque

### Ajouté
- **Barre de remplissage** sous le graveur, dans « Graver des fichiers » et « Graver une image de disque » : elle
  montre ce qui sera gravé sur la place du disque mis dans le graveur (« 2,25 Go sur 4,7 Go (DVD+R) — il reste
  2,45 Go »), place libre comprise pour un disque resté ouvert.
  - **Vert** : ça tient ; **orange** : plus de 90 % ; **rouge** : trop plein, avec ce qu'il y a de trop
    (« 503,7 Mo de trop : enlevez des fichiers ou mettez un disque plus grand »), et « Graver » reste désactivé.
  - Sans disque dans le graveur : la barre compte le plus petit disque qui suffit (« Sans disque : 2,25 Go sur un
    DVD de 4,7 Go »). Une image avec de la musique se compte sur un CD.
  - Les tailles sont écrites comme sur les boîtes des disques : un DVD fait 4,7 Go, un CD 700 Mo.
- En ligne de commande, `tamga disque graver` écrit aussi la place prise : « Place : 2,2 Go sur 4,7 Go (47 %) ».

### Modifié
- La ligne du total ne répète plus « Tient sur un DVD » (la barre le montre) ; quand le disque est trop plein, la
  barre rouge remplace le message en dessous.

### Tests
- Place prise et place du disque (disque vierge, resté ouvert, réinscriptible, clôturé, absent).

## [0.1.35] - 2026-12-28 — Images Alcohol (.mds/.mdf), DiscJuggler (.cdi), UltraISO (.isz), ECM et CHD

### Ajouté
- « Graver une image de disque » et « Convertir une image de disque » lisent aussi :
  - **.mds/.mdf** (Alcohol 120 %, DAEMON Tools ; aussi un .mdf seul, et les DVD découpés en .md0, .md1…) ;
  - **.cdi** (DiscJuggler, versions 2, 3 et 3.5 ; souvent des jeux Dreamcast) ;
  - **.isz** (UltraISO : image compressée en zlib ou bzip2, découpée en .i01, .i02… ou .part01.isz ;
    **protégée par un mot de passe** : un champ « Mot de passe de l'image » apparaît, en ligne de commande
    `--mot-de-passe` / `--password`) ;
  - **.ecm** (codes de correction enlevés, recalculés à la lecture selon la norme ECMA-130 : « jeu.bin.ecm »
    avec son .cue, ou un .ecm seul) ;
  - **.chd** (MAME et émulateurs : CD compressés en LZMA, zlib, FLAC ou Zstandard, avec la bibliothèque libre
    chd-rs).
- Ces images sont lues **sans être copiées** : seuls les morceaux nécessaires sont décodés, au moment où on
  les lit.
- Phrases claires : image protégée (le mot de passe est demandé), mauvais mot de passe, image Alcohol 2.0
  chiffrée (prévue avec la 0.1.37), CHD qui dépend d'un autre fichier.

### Tests
- Lecture des cinq formats et conversion octet pour octet ; codes EDC/ECC refaits à l'identique (tables
  comparées à celles de CDEmu) ; image ISZ chiffrée par `openssl` (indépendant de TAMGA) ouverte avec le bon mot
  de passe, refusée avec un mauvais ; CHD écrit par chd-rs puis relu, musique remise à l'endroit.
- Linux et Windows : images faites en Python (`tools/disc_test_images.py`) converties, identiques au .iso de
  départ ; image .isz gravée sur le disque d'essai (Linux).

## [0.1.34] - 2026-12-28 — Graver et convertir les images des autres programmes (.cue/.bin, .nrg, .ccd, .toc)

### Ajouté
- **« Graver une image de disque (ISO, BIN/CUE, NRG…) »** (ancien « Graver une image ISO ») grave aussi les
  images des autres programmes : **.cue/.bin** (CDRWIN, ImgBurn, Alcohol…), **.nrg** (Nero, ancien et nouveau
  format), **.ccd/.img/.sub** (CloneCD), **.toc** (cdrdao, K3b, Brasero). Il suffit de glisser l'image sur TAMGA
  (ou son .bin / .img : TAMGA trouve le .cue ou le .ccd à côté).
  - L'écran dit ce que contient l'image : « Image Nero — 1 piste de données — 650 Mo — tient sur un CD »,
    « 12 pistes de musique (47 min 12 s) — se grave sur un CD ».
  - Disque de fichiers : préparé en .iso dans le cache, puis gravé comme une image ISO (CD, DVD ou Blu-ray).
  - CD de musique, CD mixte (données + musique), Vidéo CD, disque de jeu : gravé sur un CD d'un seul coup,
    secteur par secteur, prégaps, index, codes ISRC et numéro de catalogue compris. Linux : cdrdao (installé par
    TAMGA, un mot de passe) ; Windows : CD de musique avec IMAPI2 (Windows ne sait pas graver ainsi les pistes de
    données : TAMGA le dit en une phrase).
- **« Convertir une image de disque (NRG, BIN/CUE… en ISO) »** : l'image devient un **.iso** (disque de
  fichiers), que Windows et Linux ouvrent d'un double-clic ; s'il y a de la musique, elle devient **.bin + .cue**
  (un .bin par piste, comme Redump), lisible par presque tous les programmes. L'image d'origine ne change pas, le
  résultat va à côté d'elle (« Changer… » pour le mettre ailleurs).
- Musique des .cue en .wav (PCM, qualité CD) et en MOTOROLA (octet fort d'abord) ; musique brute des .toc ; images
  dont le .bin a été renommé (un seul fichier : celui qui porte le nom du .cue).
- Phrases claires : fichier de l'image manquant, image incomplète (téléchargement interrompu), image abîmée,
  musique en MP3/FLAC (prévu avec les CD audio), disque gravé en plusieurs fois (pas encore pris en charge), image
  qui demande un CD, image déjà au format .bin/.cue ou .iso (rien à convertir).
- En ligne de commande : `tamga disque image <image>` (ce qu'elle contient), `tamga disque convertir <image>
  [--out FICHIER]`, `tamga disque graver-image <image>` (`graver-iso` marche toujours) ; en anglais `disc image`,
  `disc convert`, `disc burn-image`.

### Modifié
- Les lignes de suivi des programmes de gravure sont lues aussi quand elles se réécrivent sur place (cdrdao).
- « Pour graver une image, il faut un disque vierge » (le mot ISO est enlevé : toutes les images sont concernées).

### Tests
- Lecture des quatre formats (positions des pistes, prégaps, index, ISRC, drapeaux), conversion octet pour octet
  en .iso et en .bin + .cue, relecture du .cue produit, .wav, MOTOROLA, anciennes et nouvelles images Nero,
  CloneCD avec musique, .toc avec CD-TEXT et silences ; .toc préparé pour la gravure relu par cdrdao lui-même
  (`cdrdao show-toc`, `cdrdao read-test`).
- Linux : images Nero et CloneCD gravées sur le disque d'essai (identiques au .iso), cdrdao installé par TAMGA,
  CD mixte refusé sur un disque qui n'est pas un CD. Windows : conversions identiques, image de CD audio faite
  par IMAPI2 (MsftRawCDImageCreator) sans graveur, CD mixte refusé clairement.

## [0.1.33] - 2026-12-28 — Copier un disque dans une image ISO

### Ajouté
- **« Copier un disque dans une image ISO »** (famille « Graver et copier », Linux et Windows) : le contenu
  d'un CD, DVD ou Blu-ray de données est copié dans un seul fichier .iso, au nom du disque, dans
  Téléchargements (« Changer… » pour le mettre ailleurs). L'écran montre le lecteur, le nom du disque et sa
  taille ; avec plusieurs lecteurs, une liste, celui qui contient un disque étant choisi d'avance.
  - Disque gravé d'un coup : copie exacte, secteur par secteur (un disque qui démarre un ordinateur reste
    démarrable). Chaque morceau illisible est relu trois fois avant d'abandonner.
  - Disque gravé en plusieurs fois (Linux) : image refaite par xorriso avec tout ce que montre le disque.
  - Phrases claires : pas de disque, disque vide, CD audio ou disque illisible, disque rayé, disque du
    commerce protégé contre la copie (TAMGA ne les copie pas), image impossible à écrire.
- En ligne de commande : `tamga disque copier [--lecteur <lecteur>] [--out <image.iso>]`
  (`tamga disc copy --drive … --out …`).

### Tests
- Copie du disque d'essai : nom et taille lus sur le disque, copie identique octet pour octet, disque gravé en
  deux fois (les deux envois de fichiers sont dans la copie), disque vide et lecteur absent refusés avec une
  phrase claire ; Windows : copie sans lecteur refusée.

## [0.1.32] - 2026-12-27 — Clôturer le disque, ou le laisser ouvert pour y ajouter des fichiers

### Ajouté
- **Case « Clôturer le disque »** (cochée de base) sur « Graver des fichiers » et « Graver une image ISO »,
  Linux et Windows :
  - cochée : plus rien ne pourra être ajouté, et le disque se lit partout (lecteurs de salon, vieux
    ordinateurs) ;
  - décochée : le disque reste ouvert, pour y ajouter des fichiers plus tard.
- **Ajouter des fichiers à un disque resté ouvert** : TAMGA le reconnaît (« DVD-R resté ouvert (on peut y
  ajouter des fichiers) — 3,9 Go libres ») et dit que les fichiers y seront ajoutés, ceux déjà gravés restant.
  Pour un disque réinscriptible resté ouvert, deux choix : **« Ajouter les fichiers à ce disque »** (proposé
  d'avance) ou **« Effacer le disque, puis graver »**. Linux : xorriso relit le disque et y ajoute une
  session ; Windows : IMAPI2 reprend ce qu'il contient (ImportFileSystem) et y ajoute les fichiers.
- Phrases claires : disque déjà gravé et clôturé, image ISO qui demande un disque vierge.
- En ligne de commande : `--ne-pas-cloturer` (`--no-close`) et `--ajouter` (`--add`) pour
  `tamga disque graver`, `--ne-pas-cloturer` pour `graver-iso` ; `tamga disque lecteurs` montre les disques
  restés ouverts.

### Corrigé
- Linux : les disques gravés par TAMGA restaient ouverts sans que ce soit dit (Windows, lui, les clôturait) :
  maintenant ils sont clôturés, sauf si l'on décoche la case.

### Tests
- Lecture des disques ouverts ou clôturés (udev, xorriso, IMAPI2), façon de graver (vierge, ajout,
  effacement), commande de gravure (« -dev » pour ajouter, « -close on/off »).
- Linux (GitHub et sur Ubuntu) : disque d'essai laissé ouvert, gravure suivante refusée sans `--ajouter`,
  fichier ajouté, disque monté : anciens et nouveaux fichiers présents. Dans la fenêtre : case décochée,
  gravure, puis choix « Ajouter… » proposé d'avance et fichier ajouté.

## [0.1.31] - 2026-12-27 — Effacer un disque réinscriptible

### Ajouté
- **« Effacer un disque réinscriptible (RW) »** (famille « Graver et copier », Linux et Windows) : un CD-RW,
  DVD±RW, BD-RE ou DVD-RAM est vidé pour être gravé à nouveau, puis éjecté. Le graveur qui contient un disque
  réinscriptible non vide est proposé d'avance ; une phrase prévient (« Tout ce qu'il y a sur ce disque sera
  effacé ») et « Effacer le disque » n'est possible qu'après « J'accepte d'effacer… ». Case « Effacement
  complet » : chaque partie du disque est réécrite (plus long, pour un disque qui pose problème).
- Phrases claires : disque non réinscriptible (« pas RW »), disque déjà vide, pas de disque.
- En ligne de commande : `tamga disque effacer [--graveur ID] [--complet] [--oui]` (en anglais
  `tamga disc erase --drive --full --yes`) ; sans `--oui`, TAMGA demande avant d'effacer.
- Guide : « Effacer un disque réinscriptible (RW) ».

### Modifié
- Windows : un DVD+RW, BD-RE ou DVD-RAM que Windows ne sait pas « effacer » est réécrit sur place quand on
  accepte de remplacer son contenu (gravure de fichiers ou d'une image) ; l'effacement montre son avancement.

### Corrigé
- Windows : un disque « protégé en écriture » était pris pour un disque clôturé (mauvais indicateur d'IMAPI2).

### Tests
- Linux (GitHub) : disque d'essai effacé (redevient vierge), refus quand il est déjà vide, effacement complet.
- Windows (GitHub) : programme d'effacement lancé jusqu'au graveur absent.
- Sur Ubuntu, dans la fenêtre : accord demandé, disque d'essai effacé, puis « Ce disque est déjà vide. ».

## [0.1.30] - 2026-12-27 — Graver une image ISO sur un disque

### Ajouté
- **« Graver une image ISO sur un disque »** (famille « Graver et copier », Linux et Windows) : une image ISO
  (distribution Linux téléchargée, sauvegarde…) est gravée telle quelle, pour installer ou démarrer un système
  depuis le disque. « Choisir une image ISO… » — ou **glisser le fichier .iso sur TAMGA**, qui ouvre directement
  cet écran — puis le même choix du graveur que pour les fichiers (proposé d'avance, liste si plusieurs, disque
  lu, accord pour effacer un disque réinscriptible), et « Graver ». Disque éjecté à la fin.
- Un fichier qui n'est pas une image de disque (ISO 9660 ou UDF) est refusé en une phrase.
- Linux : xorriso (mode cdrecord), avancement en pourcentage. Windows : IMAPI2, l'image lue directement dans
  le fichier.
- En ligne de commande : `tamga disque graver-iso <image.iso> [--graveur ID] [--effacer] [--oui]` (en anglais
  `tamga disc burn-iso`), aide en 3 langues.
- Guide : « Graver une image ISO sur un disque ».

### Modifié
- Écrans de gravure : la partie « graveur » (choix, disque, effacement, raison qui empêche de graver) est la
  même pour tous.

### Tests
- Linux (GitHub) : image faite par TAMGA puis gravée sur le disque d'essai, comparée octet par octet ; disque
  non vide refusé sans `--effacer` ; fichier texte refusé.
- Windows (GitHub) : programme de gravure lancé avec une image ISO jusqu'au graveur absent ; fichier texte
  refusé.
- Sur Ubuntu, dans la fenêtre : .iso glissé sur TAMGA → écran de gravure, accord d'effacement, image gravée
  sur le disque d'essai et identique.

## [0.1.29] - 2026-12-27 — Graver des fichiers et des dossiers sur un CD, DVD ou Blu-ray

### Ajouté
- **« Graver des fichiers sur un CD, DVD ou Blu-ray »** (famille « Graver et copier », Linux et Windows) :
  « Ajouter des fichiers… », « Ajouter un dossier… » (chaque élément avec sa taille, × pour l'enlever), le
  total et le disque où tout tient, le nom du disque proposé, puis **« Graver »**. Disque de données lisible
  par tous les ordinateurs (ISO 9660, Rock Ridge et Joliet sous Linux ; ISO 9660, Joliet et UDF choisis par
  Windows), noms longs et fichiers de plus de 4 Go compris. Le disque est éjecté à la fin : « ✓ Gravé. Le disque
  est éjecté : vous pouvez le prendre. »
- **Choix du graveur** :
  - un seul graveur : pris tout seul, une ligne dit son nom et ce qu'il contient ;
  - plusieurs : une liste « Graveur », chacun avec son nom, son emplacement et son disque (« DVD+R vierge —
    4,4 Go libres », « CD-RW avec des fichiers », « pas de disque dedans », « lecteur seulement ») ;
  - proposé d'avance : celui qui a un disque vierge où tout tient, sinon un disque réinscriptible, sinon celui
    utilisé la dernière fois (gardé en mémoire) ;
  - la liste se met à jour toute seule (disque mis ou retiré), et « Actualiser ».
- **Disque lu avant de graver**, avec une phrase claire quand ce n'est pas possible : pas de disque, disque du
  commerce, disque déjà gravé et fermé, tout ne tient pas. Un **disque réinscriptible** (CD-RW, DVD±RW, BD-RE)
  qui contient déjà des fichiers n'est effacé que si l'on coche « J'accepte d'effacer ce qu'il y a sur ce
  disque ».
- Étapes en mots simples : installation de xorriso si besoin (Linux), effacement du disque, gravure avec le
  pourcentage, fermeture du disque ; lignes de xorriso ou d'IMAPI2 dans « Détails ».
- Linux : gravure par xorriso (installé par TAMGA s'il manque) ; liste des graveurs par udev, sans faire
  tourner les disques ; place libre exacte lue par xorriso. Windows : IMAPI2, qui fait partie de Windows
  (gravure, avancement, effacement, éjection).
- En ligne de commande : `tamga disque lecteurs` et `tamga disque graver <fichiers ou dossiers…>
  [--graveur ID] [--nom NOM] [--effacer] [--oui]` (en anglais `tamga disc drives`, `burn … --drive --name
  --erase --yes`), aide en 3 langues.
- Guide : « Graver des fichiers sur un CD, DVD ou Blu-ray ».

### Tests
- Linux (GitHub) : gravure par la ligne de commande sur un « disque » fichier (lecteur d'essai de xorriso :
  même chemin que sur un vrai graveur), disque monté et comparé aux fichiers, nom du disque vérifié ; disque non
  vide refusé sans `--effacer`, puis effacé et regravé ; liste des graveurs (aucun, puis celui d'essai).
- Windows (GitHub) : liste des graveurs (aucun sur GitHub), programme de gravure (C#, IMAPI2) compilé par
  Windows PowerShell et lancé jusqu'au graveur absent.
- Lecture des propriétés des graveurs (udev, xorriso, IMAPI2), choix du graveur, noms en double sur le disque.
- Sur Ubuntu, dans la fenêtre : dossier et fichier ajoutés, gravés sur le disque d'essai, disque relu ;
  ensuite « Graver » attend l'accord d'effacement.
- Pas de vrai graveur sur les machines de test : la gravure sur un vrai disque reste à essayer chez soi.

## [0.1.28] - 2026-12-27 — Graver et copier : faire une image ISO d'un dossier

### Ajouté
- **Nouvelle famille « Graver et copier »** sur l'accueil (Linux et Windows). Première fonction :
  **« Faire une image ISO d'un dossier »** — un seul fichier .iso qui contient tout le dossier, à graver plus
  tard, à mettre sur une clé USB ou à ouvrir dans une machine virtuelle. Le dossier n'est pas modifié.
  - Un bouton « Choisir un dossier… », puis TAMGA dit le nombre de fichiers, la taille et **sur quel disque
    l'image tiendra** (CD 700 Mo, DVD 4,7 Go, DVD double couche, Blu-ray 25, 50 ou 100 Go) ;
  - le **nom du disque** est proposé d'après le nom du dossier (« Mes vacances à Metz » → MES_VACANCES_A_METZ :
    lettres sans accents, chiffres et « _ », ce que tous les ordinateurs savent lire) ;
  - l'image est rangée à côté du dossier, sans jamais écraser un fichier (« nom (2).iso »), ou ailleurs avec
    « Changer… » ; elle ne peut pas être rangée dans le dossier qu'elle copie ;
  - **Linux** : image faite par **xorriso** (ISO 9660 niveau 3 pour les fichiers de plus de 4 Go, Rock Ridge
    pour les noms, droits et liens de Linux, Joliet pour les noms longs sous Windows). S'il manque, TAMGA
    l'installe d'abord (une étape de plus, un mot de passe) ;
  - **Windows** : image faite par **IMAPI2**, qui fait partie de Windows (ISO 9660 et UDF), rien à installer ;
  - avancement en pourcentage, puis « ✓ Image ISO créée » et « Ouvrir le dossier ».
- En ligne de commande : `tamga disque iso <dossier> [--nom NOM] [--out FICHIER.iso] [--oui]` (en anglais
  `tamga disc iso … --name … --yes`), aide en 3 langues (`tamga help disque`, `man tamga`, docs/CLI.md).
- Guide : « Faire une image ISO d'un dossier ».

### Modifié
- `tamga --help` cite aussi `appimages` et `disque`.

### Retiré
- La rubrique « Prévu pour plus tard » du CHANGELOG, périmée : le « PortableApps personnel » qu'elle
  annonçait existe depuis la 0.1.10 (TamgaPort).

### Tests
- Linux (GitHub) : xorriso retiré, TAMGA l'installe tout seul (`--oui`), fait l'image d'un dossier avec
  accents, noms longs, sous-dossiers, gros fichier et lien ; image montée et comparée au dossier, nom du disque
  vérifié ; nom et emplacement choisis ; refus d'une image rangée dans le dossier copié et d'un dossier vide.
- Windows (GitHub) : image faite avec IMAPI2, montée (`Mount-DiskImage`), contenu, tailles, empreinte du gros
  fichier et nom du disque comparés.
- Sur Ubuntu, dans la fenêtre : choix du dossier, image faite, nom suivant proposé (« Mes photos (2).iso »).

## [0.1.27] - 2026-12-27 — « Le lancer » juste après l'installation

### Ajouté
- **Bouton « Le lancer »** après une installation en un clic réussie — paquet ouvert (« L'installer sur cet
  ordinateur »), dossier d'un programme, programme Java : le programme s'ouvre depuis son entrée du menu,
  détaché de TAMGA (il reste ouvert si TAMGA se ferme), sans avoir à le chercher dans le menu.
- Lecture correcte de la ligne « Exec= » des entrées du menu (guillemets, échappements, codes %f/%u… retirés).
- Un programme sans entrée dans le menu, ou fait pour le terminal, le dit en une phrase.

### Corrigé
- « Installer plusieurs paquets d'un coup » : une fois les paquets installés, le bouton « Tout installer » est
  grisé (plus de deuxième installation des mêmes paquets par erreur) jusqu'au choix d'autres paquets.

### Tests
- Lecture de lignes « Exec= » variées ; une entrée du menu lance bien son programme ; « Terminal=true » et
  entrée sans « Exec » refusés avec leur phrase.
- Sur Ubuntu : le dossier d'un jeu installé en un clic, puis « Le lancer » → le programme a démarré.

## [0.1.26] - 2026-12-27 — Logiciel installé : « Faire son fichier d'installation » en un clic

### Modifié
- **« Refaire le fichier d'un logiciel installé » en version simple** : après le choix du logiciel, une seule
  question, « Que voulez-vous faire avec ce logiciel installé ? », son nom, sa version, une phrase (« TAMGA
  refait son fichier d'installation (.deb) à partir de ses fichiers sur le disque, réglages compris : pour le
  garder de côté, ou l'installer sur un autre ordinateur. Rien n'est modifié ici. »), et deux boutons :
  - **« Faire son fichier d'installation (.deb) »** : au format de cet ordinateur, rangé dans le dossier
    proposé (Téléchargements, ou celui choisi dans les Paramètres) sans autre question, puis l'écran du
    résultat (ouvrir le dossier, installer, vérifier) ;
  - **« En faire un paquet pour un autre système… »** : l'écran complet d'avant.
- Guide : « Refaire le fichier d'un logiciel installé » suit ce nouvel écran.

### Tests
- Sur Ubuntu : python3.11 choisi dans la liste → « Faire son fichier d'installation (.deb) » → fichier créé et
  vérifié.

## [0.1.25] - 2026-12-27 — Accueil : les outils rangés en deux familles

### Modifié
- **Accueil plus clair** : sous la zone où l'on glisse un fichier, les boutons sont rangés en deux familles,
  chacune avec son titre :
  - **« Installer et garder à jour »** (Linux) : suivre un logiciel, mettre à jour mes AppImage, installer
    plusieurs paquets d'un coup, installer un programme depuis son code source ;
  - **« Créer des paquets et des installateurs »** : refaire le fichier d'un logiciel installé, paquet du
    dossier d'un programme, installateurs Java et Windows, dossier de construction (et, sous Windows,
    programme portable et conversion d'un paquet Linux).
- Titres dans les 7 langues.

### Corrigé
- « Faire un paquet du dossier d'un programme » : la phrase de la version simple suit maintenant un changement
  de langue fait pendant que l'écran est ouvert.

## [0.1.24] - 2026-12-27 — Plusieurs fichiers glissés d'un coup : « Les installer sur cet ordinateur »

### Modifié
- **Plusieurs paquets glissés sur TAMGA (ou choisis d'un coup), sous Linux** : d'abord une seule question,
  « Que voulez-vous faire avec ces 2 fichiers ? », la liste des fichiers, une phrase (« TAMGA les prépare pour
  votre système (.deb) si besoin, puis les installe tous ensemble — un seul mot de passe »), et deux boutons :
  - **« Les installer sur cet ordinateur »** : tous installés ensemble, en un clic (ceux qui ne sont pas au
    format du système sont d'abord convertis) ; le résultat s'affiche avec la liste et le journal ;
  - **« Les convertir pour un autre système… »** : l'écran de conversion par lot d'avant (format, dossier,
    options).
- Guide : « Installer plusieurs paquets d'un coup » le dit aussi.

### Tests
- Sur Ubuntu : un .rpm et un .deb glissés ensemble → « Les installer sur cet ordinateur » → le .rpm converti
  en .deb, les deux installés en une fois.

## [0.1.23] - 2026-12-27 — « Faire un paquet du dossier d'un programme » simplifié

### Modifié
- **Dossier d'un programme (jeu, logiciel décompressé) en version simple** : après le choix du dossier, une
  seule question, « Que voulez-vous faire avec ce programme ? », son nom, le dossier (nombre de fichiers,
  taille), et une phrase qui dit ce qui va se passer (« le programme sera rangé dans /opt/super-fusee, avec son
  entrée dans le menu et la commande super-fusee »). Le choix du programme à lancer n'apparaît que s'il y en a
  plusieurs. Puis :
  - **« L'installer sur cet ordinateur »** : paquet fait depuis le dossier, préparé pour le système et
    installé — un seul mot de passe ;
  - **« En faire un paquet pour un autre système… »** : l'écran complet du paquet (formats, options) ;
  - **« Modifier les informations… »** : le formulaire d'avant (nom, version, programme à lancer,
    emplacement, entrée du menu).
- Écran du paquet, pour un paquet fait depuis un dossier : « Paquet fait à partir du dossier du programme :
  TAMGA le prépare pour votre système (.deb), puis l'installe » au lieu de « Ce paquet est au format .tar ».
- Guide : « Faire un paquet du dossier d'un programme » suit ce nouvel écran.

### Tests
- Sur Ubuntu : le dossier d'un jeu (programme, icône, données) installé en un clic : rangé dans /opt, entrée
  du menu, commande.

## [0.1.22] - 2026-12-27 — Assistant « Créer un installateur » simplifié (Java et Windows)

### Modifié
- **Assistant pour un programme Java (.jar) ou Windows (.exe) simplifié** : une seule question, « Que
  voulez-vous faire avec ce programme ? », son nom et ce que TAMGA a compris (programme à fenêtres, Java
  nécessaire, version), la liste de ce qui sera créé en mots simples (« .deb — Debian, Ubuntu, Linux Mint »),
  si Java est inclus, et où les fichiers seront rangés. Puis :
  - **« L'installer sur cet ordinateur »** (programme Java, sous Linux) : TAMGA en fait le paquet de cet
    ordinateur et l'installe — un seul mot de passe ; le paquet est gardé ;
  - **« Créer l'installateur »** : fabrique les fichiers ; le résultat s'affiche dans la même carte, avec
    « Ouvrir le dossier » ;
  - **« Choisir les détails… »** : l'assistant complet d'avant (nom, éditeur, icône, Java, fichiers à créer,
    langues de Windows, dossier).
- Java ne peut pas être téléchargé (pas d'internet…) : le bouton « Utiliser le Java de l'ordinateur »
  réessaie en un clic.
- Guide : « Créer un installateur pour un programme Java (.jar) » et « … Windows (.exe) » suivent ce nouvel
  écran.

### Tests
- Sur Ubuntu : un .jar installé en un clic (paquet .deb fabriqué puis installé par apt) ; Java impossible à
  télécharger → « Utiliser le Java de l'ordinateur » → installé ; « Créer l'installateur » → « ✓ Créé ».

## [0.1.21] - 2026-12-27 — Signatures : celles publiées sur GitHub et celles des AppImage

### Ajouté
- **Signature des AppImage** : une AppImage signée par son éditeur (appimagetool `--sign`) affiche
  « ✓ Signée par l'éditeur : nom (empreinte de la clé). La signature correspond au fichier. » sur l'écran du
  paquet, et l'étiquette « Signée » dans « Mes AppImage ». Une AppImage modifiée après sa signature affiche un
  avertissement en rouge. `tamga analyze` le dit aussi.
- **Mise à jour des AppImage signées** : la nouvelle version doit être signée par la même clé que l'ancienne ;
  sinon rien n'est remplacé et TAMGA dit pourquoi en une phrase.
- **Logiciels suivis sur GitHub** : TAMGA lit aussi les fichiers publiés à côté du programme — sa signature
  (`.asc`, `.sig`, `.gpg`), la liste d'empreintes (`SHA256SUMS`, `checksums.txt`, `.sha256`, `.DIGEST`…) et la
  signature de cette liste. La clé de l'éditeur est trouvée toute seule (dans la liste signée, sinon sur le
  serveur de clés), puis tout est vérifié : « Garantie : signé par l'éditeur ». Un fichier qui ne correspond
  pas est mis de côté, rien n'est installé.
- GitHub limite les questions à 60 par heure et par ordinateur : quand c'est atteint, TAMGA le dit en une
  phrase (« réessayez dans une heure »). Un jeton GitHub dans `GITHUB_TOKEN` (ou `GH_TOKEN`) est utilisé s'il
  est là, seulement avec GitHub.

### Corrigé
- Un logiciel suivi qui ne publie qu'une AppImage (KeePassXC…) n'était pas installé (« Aucun paquet trouvé
  ici ») : l'AppImage est maintenant convertie au format du système puis installée. Même chose avec
  `tamga install fichier.AppImage`.
- Paquet fait depuis une AppImage sur Ubuntu : un fichier du système « détourné » (libfreetype…) ajoutait une
  dépendance invalide (« local diversion from ») et apt refusait le paquet.
- Signature texte (« -----BEGIN PGP SIGNATURE----- ») d'un gros fichier : refusée à tort, maintenant lue.

### Tests
- AppImage signée avec appimagetool : signature lue et vérifiée ; un octet ajouté → avertissement.
- KeePassXC suivi depuis GitHub sur Ubuntu : clé trouvée, signature `.sig` et empreinte `.DIGEST` vérifiées,
  AppImage installée.

## [0.1.20] - 2026-12-27 — Écran du paquet : « L'installer sur cet ordinateur » en un clic

### Modifié
- **Écran du paquet simplifié** (après avoir glissé un fichier sur TAMGA, sous Linux) : une seule question,
  « Que voulez-vous faire avec ce paquet ? », le nom, la version et une phrase qui dit ce qui va se passer
  (« Ce paquet est au format .rpm. Votre système utilise des paquets .deb : TAMGA le prépare pour lui, puis
  l'installe »), et deux boutons :
  - **« L'installer sur cet ordinateur »** : en un clic. Déjà au format du système, le fichier est installé
    tel quel ; sinon TAMGA en fait d'abord un paquet pour cet ordinateur (réglages par défaut, gardé dans
    Téléchargements). Étapes en mots simples, lignes des commandes dans « Détails » ;
  - **« En faire un paquet pour un autre système… »** : l'écran complet d'avant (formats, détails du paquet,
    options, dépendances).
- Guide : « Installer un programme téléchargé » et « Changer le format d'un paquet » suivent ce nouvel écran.

### Tests
- Un .rpm ouvert sur Ubuntu : « L'installer sur cet ordinateur » en fait un .deb et l'installe avec apt.

## [0.1.19] - 2026-12-27 — Suivre un code source : refait à chaque nouvelle version

### Ajouté
- **Suivre le code source d'un projet** (GitHub, GitLab, Codeberg et autres Forgejo/Gitea) : TAMGA regarde
  sa dernière version publiée (sinon son tag le plus récent) ; à chaque nouvelle version, il la télécharge,
  installe ce qui manque, la fabrique, en fait un paquet et l'installe — **un seul mot de passe**. La
  vérification en arrière-plan prévient des nouvelles versions (et les installe si « Installer
  automatiquement » est choisi).
  - Écran « Installer un programme depuis son code source » : pour un lien GitHub, GitLab ou Codeberg, la
    case « Le refaire à chaque nouvelle version » (cochée) fait suivre le projet après l'installation.
  - Écran « Logiciels suivis » : pour un projet qui ne publie pas de programme tout prêt pour Linux (ou la
    page d'un projet GitLab ou Codeberg), TAMGA propose « Le fabriquer depuis son code source ».
  - `tamga suivre ajouter <lien> --code`.

### Corrigé
- **Installation capturée d'une nouvelle version** : les fichiers du paquet de même nom déjà installé (la
  version précédente) sont repris ; avant, ils étaient laissés de côté comme « déjà présents », et la mise à
  jour ne trouvait aucun fichier nouveau.

### Tests
- Sur GitHub, dans des machines virtuelles Fedora, openSUSE, Arch et Debian 13 : `tamga suivre ajouter
  https://codeberg.org/nsxiv/nsxiv --code` — dernière version publiée fabriquée et installée en une seule
  session administrateur (par-dessus une version déjà installée), puis dite à jour.

## [0.1.18] - 2026-12-27 — Le Guide : toutes les fonctions, expliquées simplement

### Ajouté
- **Guide de TAMGA** (bouton « Guide » en haut, et lien « Nouveau ? Le guide explique chaque fonction » sous
  la zone de dépôt) : chaque fonction de TAMGA en trois lignes — ce que c'est, à quoi ça sert, comment
  faire — et un bouton « Ouvrir » qui mène à la bonne page. Les fonctions sont rangées par niveau :
  🟢 **Facile** (installer un programme téléchargé, changer le format d'un paquet, suivre un logiciel,
  mettre à jour ses AppImage, plusieurs paquets d'un coup, réglages), 🟠 **Un peu technique** (code source,
  logiciel installé, dossier d'un programme, Java, mises à jour par le système, journal), 🔴 **Pour
  connaisseurs** (installateur Windows, dossier de construction, options de conversion, mode texte). Sous
  Windows, le guide montre les fonctions de Windows (clé USB portable, installateurs…). En 7 langues.

## [0.1.17] - 2026-12-27 — Mettre à jour ses AppImage

### Ajouté
- **« Mettre à jour mes AppImage »** (accueil, et `tamga appimages`) : TAMGA trouve les AppImage de cet
  ordinateur — dossier d'AppImageLauncher et ses « dossiers à surveiller » (lus dans
  `~/.config/appimagelauncher.cfg`), `~/Applications`, `~/AppImages`, Téléchargements, Bureau, `~/.local/bin`,
  `~/bin`, `/opt`, et les dossiers ajoutés (« Ajouter un dossier… ») — avec leur nom et leur version (lus
  dans l'AppImage, sans la lancer).
- **Où paraissent leurs nouvelles versions** : lu dans l'AppImage elle-même (section « .upd_info » :
  `zsync|…` ou `gh-releases-zsync|…`) ; pour une AppImage qui ne le dit pas, « Où trouver ses mises à jour ? »
  permet de donner la page GitHub du programme (`tamga appimages source`).
- **Mise à jour vérifiée** : TAMGA compare l'empreinte du fichier avec celle de la dernière version (SHA-1 du
  fichier .zsync, ou SHA-256 publiée par GitHub), télécharge la nouvelle, la vérifie, et la met **à la même
  place et sous le même nom** : les raccourcis du menu (AppImageLauncher) marchent toujours. Un bouton par
  AppImage, et « Tout mettre à jour ».
- **L'ancienne version est gardée de côté** (hors des dossiers surveillés) : « Lancer pour essayer »,
  « Supprimer l'ancienne version » (elle part à la **Corbeille**, d'où on peut la reprendre), « Revenir à
  l'ancienne ». Réglage : « Mettre l'ancienne version à la Corbeille toute seule quand la nouvelle a
  démarré ».
- **Vérification en arrière-plan** : toutes les 12 heures, une notification dit quelles AppImage ont une
  nouvelle version.

### Tests
- Sur GitHub, avec une vraie AppImage (linuxdeploy) : trouvée dans `~/Applications`, nouvelle version vue
  (empreinte différente), mise à jour vérifiée à la même place, ancienne version remise, puis mise à la
  Corbeille ; la nouvelle version démarre.

## [0.1.16] - 2026-12-27 — Installer un programme depuis son code source : un lien, un bouton, un mot de passe

### Modifié
- **Écran « Installer un programme depuis son code source »** (avant : « Faire un paquet d'un code source ou
  d'un .sh ») simplifié et expliqué : à quoi ça sert, comment faire en trois étapes, des exemples ; **une
  case** (lien ou dossier) avec « Lire », puis **un bouton « Installer »**. TAMGA dit en mots simples ce
  qu'il a reconnu (nom, version, sorte de projet) et ce qu'il va faire. Les commandes devinées, le nom, la
  version et la documentation du projet sont rangés dans « Options avancées ». « Faire seulement le paquet »
  garde l'ancien chemin (écran du paquet).
- **Pendant un travail**, les étapes s'affichent en mots simples (✓ fait, ◉ en cours) et les lignes des
  commandes sont rangées dans « Détails » (fermé).

### Ajouté
- **Code source depuis un lien** (`source_open`, et `tamga capture <lien>`) : projet GitHub (sa dernière
  version publiée, sinon la branche principale ; « …/releases/tag/… » et « …/tree/… » aussi), GitLab,
  Codeberg et autres Forgejo/Gitea, archive (.tar.gz, .tar.xz, .tar.bz2, .tar.zst, .tgz, .zip) ou dépôt git
  (« … .git »). Le code est dépaquetté dans `~/.cache/tamga/sources` ; les chemins qui sortiraient du
  dossier sont refusés. La version publiée (tag) devient celle du paquet.
- **« Installer » en une fois** (`source_install`, et `tamga capture <lien|dossier> --install`) : outils et
  bibliothèques qui manquent, fabrication, installation capturée, paquet pour cet ordinateur (gardé dans
  Téléchargements), installation par le gestionnaire du système.
- **Session administrateur : un seul mot de passe** pour toutes les étapes. pkexec (ou sudo) lance une seule
  fois un petit script qui exécute ensuite les commandes d'administrateur que TAMGA lui envoie par son entrée
  standard (rien n'est écrit dans un fichier que quelqu'un d'autre pourrait changer) ; la session se ferme à
  la fin du travail.

### Tests
- Sur GitHub, dans des machines virtuelles Fedora, openSUSE, Arch et Debian 13 : `tamga capture
  https://github.com/junegunn/fzf --install` part d'un système sans Go ; TAMGA télécharge la dernière version
  publiée, installe Go, fabrique fzf, en fait un paquet et l'installe — **une seule session administrateur**
  pour les trois commandes d'administrateur. Tests de la session (protocole, sorties, codes de retour) et
  du dépaquetage (tar, zip).

## [0.1.15] - 2026-12-27 — Suivre un logiciel : une adresse, un bouton

### Modifié
- **Écran « Logiciels suivis » simplifié et expliqué** : à quoi ça sert, comment faire en trois étapes, des
  exemples ; **une seule case** (l'adresse du logiciel) et **un seul bouton** (« Suivre »). La case
  « L'installer tout de suite » (cochée) installe le logiciel dans la foulée. Le nom du paquet, le nom affiché
  et la clé de l'éditeur sont rangés dans « Options avancées (facultatif) ».

### Ajouté
- **TAMGA regarde l'adresse avant de suivre** (`follow_probe`, et `tamga suivre ajouter` sans `--paquet` ni
  `--cle`) :
  - **le paquet** : pour un dépôt APT ou RPM, TAMGA lit la liste de ses paquets et propose celui dont le nom
    est dans ce que vous avez collé (« …/repos/code » ou « [code] name=VS Code » → code). S'il y en a
    plusieurs, une liste s'affiche avec le paquet proposé déjà choisi ;
  - **la clé de l'éditeur** : celle indiquée par la source (`gpgkey=`, `signed-by=` déjà sur l'ordinateur),
    sinon celle qui a signé le dépôt, cherchée sur un serveur de clés (keyserver.ubuntu.com,
    keys.openpgp.org) grâce à l'empreinte de la signature, sinon sur le site du dépôt (`gpg`, `key.asc`,
    `repodata/repomd.xml.key`, page `/keys/`…). **Une clé n'est gardée que si elle vérifie la signature du
    dépôt** ; son empreinte est affichée pour la comparer avec celle du site de l'éditeur ;
  - si la clé reste introuvable, une phrase dit où la chercher et ouvre les options avancées.

### Tests
- Sur GitHub : le dépôt APT et le dépôt RPM de VS Code, donnés par leur seule adresse : « code » est proposé,
  la clé de Microsoft est trouvée et vérifiée ; une mauvaise clé donnée à la main est toujours refusée.

## [0.1.14] - 2026-12-27 — Système en entier, journal dans TAMGA, terminaux en AppImage

### Ajouté
- **Journal du mode verbeux affiché dans TAMGA** : un panneau en bas de la fenêtre suit le journal en direct
  (Copier, Agrandir/Réduire, Fermer), sans terminal. C'est le nouveau choix par défaut (« Dans TAMGA (sans
  terminal) ») ; il sert aussi quand « Automatique » ne trouve aucun terminal. Le bouton des Paramètres
  devient « Afficher le journal ».
- **Terminaux en AppImage** : Hyper, WezTerm, Ghostty, kitty et Alacritty sont aussi trouvés quand ce sont des
  AppImage rangées dans les dossiers habituels : le dossier d'AppImageLauncher (et ses « dossiers à
  surveiller », lus dans `~/.config/appimagelauncher.cfg`), `~/Applications`, `~/AppImages`, Téléchargements,
  Bureau, `~/.local/bin`, `~/bin`, `/opt`. Dans la liste : « Hyper (AppImage) ». Une AppImage non
  exécutable est rendue exécutable avant d'être lancée.
- Module `appimages` : dossiers où l'on range des AppImage et AppImage qui s'y trouvent (servira à leur mise à
  jour).

### Modifié
- **Texte du système en entier** en haut de la fenêtre, avec le format des paquets (« famille Fedora —
  paquets .rpm ») ; sur deux lignes si la place manque, au lieu d'être coupé par « … ».
- **Hyper** : la commande à coller contient le chemin complet du journal (elle marche quel que soit le
  dossier où Hyper s'ouvre) ; le message dit de la coller avec Ctrl+Maj+V. « Automatique » ne choisit plus
  Hyper, qui ne sait pas lancer une commande tout seul. Une commande personnalisée « hyper … » est remplacée
  par Hyper quand il est trouvé.

## [0.1.13] - 2026-12-27 — Codes sources : outils et bibliothèques manquants installés

### Ajouté
- **Ce qui manque pour fabriquer est trouvé et installé** (« Faire un paquet d'un code source ou d'un .sh »,
  ou `tamga capture --yes`) :
  - avant de commencer, TAMGA lit ce que le projet demande : `debian/control` (apt), le fichier `.spec`
    (dnf, zypper), `PKGBUILD` (pacman), `find_package()` et `pkg_check_modules()` de CMake, `dependency()`
    de Meson, `PKG_CHECK_MODULES` de `configure.ac`, et les lignes d'installation de la documentation ;
  - pendant la fabrication, il lit les erreurs (« No package 'gtk+-3.0' found », « fatal error: SDL.h »,
    « cannot find -lImlib2 », « cmake: command not found », module Meson ou CMake introuvable, bibliothèque
    système d'une crate Rust…), installe ce qui manque et recommence (trois fois au plus) ;
  - chaque besoin est traduit en paquet du système : capacités `pkgconfig()` et `cmake()` (dnf, zypper),
    recherche du fichier dans les paquets (`apt-file`, `dnf repoquery`, `zypper search`, `pacman -F`) ;
    sur openSUSE, dont les dépôts n'ont pas toujours la liste complète des fichiers, le nom est deviné
    (« ncurses.h » → `pkgconfig(ncurses)`, `ncurses-devel`…) ;
  - tout s'installe en une fois, avec **un seul mot de passe administrateur** ; dans la fenêtre : la case
    « Installer d'abord ce qui manque », avec la liste de ce qui manque ;
  - les modules Python demandés (`requirements.txt`, `pyproject.toml`) deviennent des dépendances du paquet
    (`python3dist()`, `python3-x`, `python-x`).
- **c99 et c89** (Makefile « .POSIX: ») : sur les systèmes qui n'ont pas ces commandes (openSUSE), le
  compilateur C du système les remplace le temps de la fabrication.

### Tests
- Sur GitHub, dans des machines virtuelles Fedora, openSUSE, Arch et Debian 13 : des projets d'essai (CMake +
  zlib, Meson + glib, Makefile qui demande ncurses sans le dire) et un vrai projet, **nsxiv** (Imlib2, X11,
  Xft, libexif), partent d'un système sans outils ni bibliothèques ; TAMGA installe ce qui manque, fabrique,
  fait le paquet, qui est installé par le gestionnaire du système puis lancé.

## [0.1.12] - 2026-12-26 — Codes sources : plus de projets reconnus

### Ajouté
- **Codes sources : TAMGA lit le projet** (« Faire un paquet d'un code source ou d'un .sh », ou
  `tamga capture`) pour savoir comment le fabriquer et l'installer, son nom et sa version :
  - en plus d'autotools (aussi `configure.ac` et `autogen.sh` sans `configure`), CMake, Meson, Makefile
    (s'il a une cible `install`) et Python (`pyproject.toml`, `setup.py`, `requirements.txt`) :
  - **npm** (`package.json` avec `bin`) : fabriqué puis installé dans `/usr/lib/node_modules`, ses commandes
    dans `/usr/bin`, avec ses dépendances de production ;
  - **Electron** (electron-builder) : programme dans `/opt`, commande, entrée du menu et icône ;
  - **Cargo** (Rust) : `cargo build --release`, chaque programme (`[[bin]]`, `src/main.rs`, `src/bin/`)
    dans `/usr/bin` ;
  - **Go** : `go build` (programme à la racine ou dans `cmd/`) ;
  - **qmake** (Qt 6 ou 5), **SCons** ;
  - **Gradle** et **Maven** (Java) : TAMGA fabrique le .jar, puis l'empaquette comme tout programme Java ;
  - le nom et la version viennent du projet (`project()` de CMake et de Meson, `AC_INIT`, `Cargo.toml`,
    `package.json`, `go.mod`, `pom.xml`…), sinon du dernier tag git, sinon du nom du dossier.
- **Documentation du projet** : TAMGA lit INSTALL, README, BUILDING… et y repère les commandes (blocs de
  code, lignes « $ … »). Pour un projet qu'il ne reconnaît pas, il fabrique et installe avec ces commandes
  en suivant les « cd » (« mkdir build && cd build && cmake .. && make », puis « cd build && make install »).
  Les lignes qui installent des paquets du système (apt, dnf, pacman…) sont relevées à part. Dans la
  fenêtre : « Ce que dit la documentation du projet ».
- **Outils manquants** : TAMGA dit quels outils de fabrication manquent (cmake, cargo, go, npm, qmake…)
  avant de commencer.
- `tamga capture <dossier> --json` : ce que TAMGA a compris du projet, sans rien lancer.
- Tests : recettes de chaque sorte de projet ; sur GitHub, des projets d'essai Rust, Go, npm, CMake, Maven
  et un projet décrit seulement dans son README, puis de vrais projets (hexyl en Rust, fzf en Go, cowsay
  en npm), fabriqués, empaquetés en .deb, installés et lancés.

### Modifié
- Python : `pip` est appelé avec `PIP_BREAK_SYSTEM_PACKAGES` (les anciennes versions de pip ne
  connaissaient pas l'option `--break-system-packages`).

## [0.1.11] - 2026-12-26 — Mises à jour par le système

### Ajouté
- **Mises à jour par le système** : un logiciel suivi peut être confié au gestionnaire de mises à jour du
  système (Logiciels suivis → « Mises à jour par le système » ; en ligne de commande,
  `tamga suivre systeme <nom>`, et `tamga suivre systeme` pour voir ce qui lui est confié). Ses mises à jour
  arrivent alors avec celles du système (Logithèque, Discover, gestionnaire de mises à jour de Mint, apt,
  dnf, zypper, pacman), sans passer par TAMGA.
  - **Dépôt de l'éditeur** : quand il est fait pour ce système (dépôt APT sur Debian, Ubuntu, Mint… ; dépôt
    RPM sur Fedora, openSUSE…) et que la clé de l'éditeur a été importée, TAMGA le déclare au système avec
    cette clé (`/etc/apt/sources.list.d/tamga-<nom>.sources` et `/etc/apt/keyrings/tamga-<nom>.gpg` ;
    `/etc/yum.repos.d/` ou `/etc/zypp/repos.d/tamga-<nom>.repo`, clés importées dans rpm), puis vérifie que
    le gestionnaire de paquets l'accepte ; sinon, rien n'est changé. Un dépôt déjà déclaré (à la main, ou
    par le paquet lui-même comme ceux de Chrome et de VS Code) n'est pas déclaré une seconde fois.
  - **Dépôt local de TAMGA** dans tous les autres cas (logiciel publié seulement en .deb sur Fedora, projet
    GitHub, fichier de mises à jour d'Electron, simple lien…) : `/var/lib/tamga/depot`, déclaré à apt, dnf,
    zypper ou pacman. Le service système `tamga-depot` (minuteur : 15 minutes après le démarrage, puis
    toutes les 6 heures), qui tourne sous un utilisateur sans droits et dans un bac à sable systemd, vérifie
    les nouvelles versions, les télécharge, les contrôle (signature, empreinte), les convertit pour ce
    système, les range dans le dépôt et refait la liste des paquets (Packages et Release pour apt ;
    repodata — primary, filelists, other — pour dnf et zypper ; tamga.db pour pacman). Un TAMGA lancé
    depuis le dossier personnel (AppImage…) est copié dans `/usr/local/lib/tamga` : le service ne lance
    jamais un programme que l'utilisateur peut modifier.
  - **Annuler** (`tamga suivre reprendre <nom>`) enlève ce que TAMGA a ajouté pour ce logiciel (dépôt, clé,
    clés importées dans rpm) ; quand plus rien n'est dans le dépôt local, le dépôt, le service, son
    utilisateur et la copie de TAMGA disparaissent aussi. Le logiciel reste installé. « Ne plus suivre » un
    logiciel confié au système fait de même.
  - Le mot de passe administrateur est demandé une fois, pour un seul script qui fait tout et défait tout
    en cas d'échec. La vérification en arrière-plan de l'utilisateur laisse ces logiciels au système.
- Tests : listes des trois sortes de dépôts relues par TAMGA et essayées avec les vrais apt, dnf, zypper
  et pacman ; scripts vérifiés (`sh -n`) ; sur de vraies machines Fedora, openSUSE, Arch et Debian, un
  logiciel d'essai (paquet .deb servi en HTTPS) installé par TAMGA en 1.0, confié au système, puis mis à jour
  en 2.0 par dnf, zypper, pacman et apt depuis le dépôt local ; dépôts de Google Chrome (Fedora, openSUSE)
  et de VS Code (Debian) ajoutés avec leur clé, acceptés, puis retirés.

### Corrigé
- Projet GitHub suivi : quand l'API de GitHub ne répond pas (connexion refusée, limite atteinte), TAMGA
  lit les pages du site à la place.
- Installateurs Windows fabriqués sous Linux : avec Rust 1.101 (décembre 2026), le lanceur compilé pour
  Windows (cible x86_64-pc-windows-gnu) plantait au démarrage (0xC0000005). Il est compilé avec Rust 1.100.1
  (`winstub/rust-toolchain.toml`), et le test sous Windows le vérifie.

## [0.1.10] - 2026-12-16 — TamgaPort : programmes Windows portables

### Ajouté
- **TamgaPort** (nom provisoire, défini à un seul endroit : `sfx/src/port.rs`) : rendre portable n'importe
  quel programme Windows, sur une clé USB. Dans TAMGA pour Windows, « Rendre un programme portable » en
  trois étapes ; en ligne de commande, `tamga port start`, installation du programme, puis
  `tamga port finish --out E:\` (et `tamga port list E:\`).
  - **Capture** : TAMGA note les dossiers du premier niveau de Program Files, AppData, ProgramData et
    `%LOCALAPPDATA%\Programs`, les clés du registre de chaque éditeur (HKCU et HKLM), les programmes
    installés et les raccourcis ; après l'installation, ce qui est apparu est le programme (dossier,
    programme principal d'après son raccourci, réglages, clés). Ce qui appartient à Windows est ignoré.
  - **Sur la clé** : `TamgaPort\<programme>\` (App, Data, `tamgaport.json`), le registre en fichiers .reg
    (le dossier d'installation y est remplacé par une marque), et le menu **TamgaPort.exe**.
  - **Lancement** (menu, ou `TamgaPort.exe "<programme>"`) : ce que le PC a déjà sous les mêmes noms est mis
    de côté, les réglages de la clé sont posés, le programme tourne (TamgaPort attend aussi les programmes
    qu'il lance), puis ses réglages — y compris ceux qu'il a créés en tournant, reconnus à leur nom —
    retournent sur la clé et le PC retrouve son état d'avant. Un lancement interrompu (clé retirée,
    coupure) est terminé au suivant. Les clés de l'ordinateur (HKLM) ne sont posées qu'en administrateur.
  - Tests : logique de capture et de lancement (Linux) ; sous Windows, sur GitHub, un programme qui compte
    ses lancements (registre et AppData) installé, capturé, désinstallé puis lancé deux fois depuis la clé
    (compte gardé sur la clé, PC propre, réglage du PC rendu), et Notepad++ capturé.
- Les programmes qui ont besoin d'un pilote, d'un service Windows ou d'une activation liée au PC ne peuvent
  pas devenir portables (dit dans l'écran de TamgaPort).

## [0.1.9] - 2026-12-16 — Réparer un paquet

### Ajouté
- **Réparer un paquet** : dans la fenêtre, un .deb, un .rpm ou un paquet d'Arch peut être « converti »
  vers son propre format (« Réparer : ajoute les dépendances oubliées ») ; en ligne de commande,
  `tamga repair <paquet>` (ou `reparer`). TAMGA lit les bibliothèques réellement utilisées par les
  programmes du paquet, garde ses dépendances et n'ajoute que celles qui manquent. Le paquet garde son
  format, ses fichiers et ses scripts ; sa révision augmente de un (`0.0.211` → `0.0.211-1`) pour qu'il
  remplace celui, abîmé, qui est installé. Le résultat dit quelles dépendances ont été ajoutées ; s'il n'en
  manque aucune, rien n'est fabriqué (« Rien à réparer »).
- Sur Debian, Ubuntu, Kali… apt dit ce qu'apportent déjà les dépendances déclarées (paquets virtuels
  compris, comme `libgtk-3-0` fourni par `libgtk-3-0t64`) : une bibliothèque qui vient avec GTK n'est pas
  ajoutée une seconde fois. Exemple : le .deb de Freebuff reçoit `libasound2t64, libcurl4t64, libgbm1,
  libc6 (>= 2.34)`, et rien d'autre.
- Même format pour un logiciel installé refait : les bibliothèques déjà couvertes par ses dépendances
  déclarées ne sont plus ajoutées.

### Corrigé
- Debian, Ubuntu : un nom « virtuel » fourni par plusieurs paquets est traduit par le bon. Sur Ubuntu
  24.04, `libasound2` devenait `liboss4-salsa-asound2` au lieu de `libasound2t64` (conversion vers .deb
  et réparation) : TAMGA préfère maintenant le paquet de la transition t64, puis un nom qui commence par
  le nom demandé.

## [0.1.8] - 2026-12-15 — Electron en Snap et en Flatpak

### Ajouté
- Snap fermé d'un programme Electron ou Chromium (`chrome-sandbox` à côté de lui) : accès
  `browser-support` (mémoire partagée de Chromium), comme les Snaps Electron de snapcraft.
- Essais réels de programmes Electron : le test « Test d'un logiciel » sait maintenant fabriquer un Snap
  classique, un Snap fermé ou un Flatpak (choix `format`), et tourner aussi dans une machine Ubuntu 24.04 ;
  il installe le Snap ou le Flatpak et lance le programme depuis son entrée de menu. VS Code et Freebuff :
  Flatpak, Snap fermé et Snap classique, sur Ubuntu 24.04 et Fedora — fenêtre ouverte partout.

### Corrigé
- AppImage et Snap classique d'un programme qui utilise NSS (programmes Electron, navigateurs) : les
  modules que NSS charge lui-même (`libsoftokn3.so`, `libfreeblpriv3.so`…) sont ajoutés avec
  `libnss3.so`. Sans eux, VS Code en Snap classique s'arrêtait sur Fedora (« Error initializing NSS »).

### Modifié
- Tests : les machines virtuelles peuvent recevoir les bibliothèques qu'a tout bureau (GTK 3, son,
  OpenGL), dont un Snap classique ou une AppImage a besoin sur le système, comme sur un vrai bureau.

## [0.1.7] - 2026-12-15 — Signature des paquets .rpm

### Ajouté
- **Signature des paquets .rpm** : avec la clé de l'éditeur, « Suivre un logiciel » vérifie la signature
  OpenPGP écrite dans un paquet .rpm, comme dnf avec `gpgcheck=1`, quand rien d'autre ne le signe — dépôt
  RPM sans `repomd.xml.asc`, simple lien, projet GitHub. Dès la recherche des versions, TAMGA ne lit que
  l'en-tête du paquet (sa signature couvre l'empreinte du contenu) ; au téléchargement, le paquet entier est
  revérifié. Sont lues les signatures de l'en-tête (RSA, DSA, EdDSA, et la liste de rpm 6) et celles de
  l'en-tête et du contenu ensemble des anciens rpm.
- Refusés : un paquet signé avec une autre clé, modifié après sa signature, ou non signé alors qu'une clé a
  été importée et que le dépôt n'est pas signé (nouveau message, en 7 langues).
- Sur openSUSE, zypper ne revérifie pas un paquet que TAMGA a déjà vérifié avec la clé de l'éditeur
  (`--no-gpg-checks` pour ce fichier seulement) : il refusait le .rpm de Google Chrome, signé par une clé
  absente du trousseau de rpm. La clé n'est pas ajoutée à ce trousseau (ce serait faire confiance à
  l'éditeur pour tout le système).
- Tests : petits paquets .rpm signés par rpmsign (EdDSA avec sous-clé, RSA, ancienne signature de
  l'ensemble), puis modifiés ; sur GitHub, le .rpm de Google Chrome par lien direct (clé de Google, puis une
  mauvaise clé) et son dépôt RPM ; dans les machines Fedora et openSUSE, Google Chrome suivi et installé.

## [0.1.6] - 2026-12-15 — Clés des éditeurs : trousseaux de GnuPG, nom de l'éditeur

### Corrigé
- Le nom de l'éditeur manquait à côté de l'empreinte de sa clé quand la clé venait d'un ancien trousseau de
  GnuPG (comme ceux de `/usr/share/keyrings`) : les paquets « trust » que GnuPG glisse entre les parties de
  la clé faisaient perdre le nom, et aussi les sous-clés — une signature faite avec une sous-clé aurait
  alors été refusée.
- Les fichiers « keybox » de GnuPG (`pubring.kbx`, ou un `.gpg` créé par `gpg --keyring fichier --import`)
  étaient refusés comme « clé invalide ».

### Ajouté
- « Signé par l'éditeur » dit quelle clé a signé : son nom et son empreinte dans la bulle d'aide de
  l'étiquette, dans `tamga suivre ajouter` et dans `tamga suivre liste --json` (champ `signer`).
- Une ligne d'APT avec `signed-by=/chemin/cle.gpg` (ou `Signed-By:` au format deb822) reprend cette clé si
  elle est déjà sur l'ordinateur : `--cle` n'est plus nécessaire.
- Tests : clé de test avec sous-clé de signature, en texte, en binaire, en keybox et en ancien trousseau ;
  sur GitHub, la clé de Microsoft importée dans un keybox de GnuPG puis reprise par `signed-by=`.
- `tools/bump_version.py` change le numéro de version dans tous les fichiers.

## [0.1.5] - 2026-12-15 — Aide de « tamga follow »

### Corrigé
- `tamga follow --help` et `tamga help follow` affichaient l'aide générale (ou « commande inconnue ») au lieu
  de l'aide du suivi ; `tamga suivre ajouter … --paquet X --help` s'arrêtait sur « option inconnue ».
- `tamga --help` ne citait pas la commande `suivre`.

### Modifié
- L'aide, le guide [docs/CLI.md](docs/CLI.md) et les pages man de la commande de suivi montrent les mots
  anglais (`follow add`, `--package`, `--key`…) en anglais et en turc, et les mots français (`suivre ajouter`,
  `--paquet`, `--cle`…) en français. Les deux marchent toujours.

## [0.1.4] - 2026-12-15 — Suivre un logiciel, Snap fermé, sons

### Ajouté
- **Suivre un logiciel** (accueil → « Suivre un logiciel », ou `tamga suivre`) : pour un logiciel que son
  éditeur ne publie que pour certaines distributions (par exemple seulement en .deb), TAMGA suit sa source —
  dépôt APT ou RPM signé, projet GitHub, fichier de mises à jour d'un programme Electron, ou simple lien —,
  importe la clé de l'éditeur, vérifie la signature du dépôt puis l'empreinte de chaque paquet (sans clé :
  l'empreinte publiée ; sinon HTTPS seulement, et TAMGA le dit), convertit le logiciel pour cet ordinateur et
  l'installe. Une vérification en arrière-plan (10 minutes après le démarrage, puis toutes les 12 heures)
  prévient par une notification quand une nouvelle version paraît ; Paramètres → Logiciels suivis : « Me
  prévenir » (par défaut) ou « Installer automatiquement » (le mot de passe administrateur est demandé).
  Après la conversion d'un programme Electron qui indique où paraissent ses mises à jour, TAMGA propose de
  le suivre. Testé avec VS Code (dépôts APT et RPM signés de Microsoft), un projet GitHub et Freebuff.
- **Snap « fermé »** (option `--snap-strict`, ou « Type de Snap » dans la fenêtre) : le programme tourne dans
  le bac à sable de Snap, sur la base core24 (Ubuntu 24.04), pareil sur toutes les distributions. Ses
  bibliothèques sont celles d'Ubuntu 24.04 (prises sur l'ordinateur si c'est un Ubuntu 24.04, sinon dans ses
  dépôts, empreintes vérifiées) ; un programme GTK utilise la plateforme GNOME de Snap (gnome-46-2404) et sa plateforme graphique
  (mesa-2404, qui fournit aussi les bibliothèques X11). Le Snap
  « classique » reste le choix par défaut.
- **Flatpak : la base suit le programme** : GNOME 50 pour un programme GTK, KDE 6.10 pour Qt 6, KDE 5.15 pour
  Qt 5, Freedesktop 25.08 sinon. Les bibliothèques déjà dans la base ne sont plus ajoutées.
- **Programmes Electron** (VS Code, Discord, Freebuff…) : le « bac à sable » de Chromium (`chrome-sandbox`)
  reçoit ses droits (root, 4755) et la commande `/usr/bin/<nom>` est créée, même sans les scripts d'origine ;
  dans une AppImage, un Snap ou un Flatpak, le programme est lancé avec `--no-sandbox` (son paquet l'isole
  déjà). Sa mise à jour intégrée, prévue pour un autre type de paquet (un .deb sur Fedora par exemple), est
  coupée au lieu de demander le mot de passe pour rien.
- **Sons** : chaque action a un petit son doux, à sa mesure (un clic à peine audible pour les gestes
  ordinaires, l'ouverture et la fermeture des fenêtres, un « pop » pour un fichier déposé, un carillon calme
  quand une conversion ou une installation est terminée, une note neutre pour un avertissement, deux notes
  qui descendent pour une erreur). Ils sont fabriqués par TAMGA lui-même, sans fichier audio. Paramètres →
  Sons : activés ou non, volume, et un bouton pour les écouter tous.
- **Flatpak** : les chemins écrits en dur dans les programmes (`/usr/share/<programme>/…`) sont réécrits vers
  `/app`, là où sont leurs fichiers dans un Flatpak (galculator, par exemple, ne trouvait pas son interface).
- Tests sur de vraies machines virtuelles (Fedora, Debian 12 et 13, Arch, openSUSE Tumbleweed) : Snaps
  classiques et fermés, Flatpaks, et essai d'un vrai logiciel converti (fenêtre ouverte, capture d'écran).

### Corrigé
- **Arch, conversion pour cet ordinateur** : une bibliothèque absente de l'ordinateur pouvait être traduite
  par le mauvais paquet (« gtk3 » devenait « adwaita-icon-theme-legacy », une de ses dépendances), et le
  programme converti ne démarrait pas. TAMGA demande maintenant à pacman le paquet lui-même.
- Installer plusieurs paquets d'un coup : les bibliothèques pas encore installées sont aussi cherchées dans
  les dépôts de la distribution.

### Modifié
- Snap : chaque programme du paquet (usr/bin, usr/games…) devient une commande du Snap (`nom.programme`).
- Flatpak : `flatpak run --command=…` trouve aussi les bibliothèques ajoutées (fichier `/app/etc/ld.so.conf`).
- **Paramètres → Runes** : les textes ne parlent plus du jeu, et le bouton qui reprenait les mots du jeu est
  retiré (TAMGA ne lit plus son fichier de réglages). L'écriture des runes et les mots par défaut ne changent pas.

## [0.1.3] - 2026-12-13 — Snap et Flatpak, conversions sous Windows

### Ajouté
- **Snap et Flatpak, dans les deux sens.** Tout paquet que TAMGA lit peut devenir un **Snap** (`.snap`,
  mode « classique » : le programme voit tout le système, comme une AppImage ; installé avec
  `sudo snap install --dangerous --classic`) ou un **Flatpak** (`.flatpak`, sur la base
  org.freedesktop.Platform 25.08 prise sur Flathub ; accès aux fenêtres, au son, au réseau et au dossier
  personnel ; installé avec `flatpak install --user`). Les bibliothèques qui manqueraient ailleurs sont
  ajoutées, comme pour une AppImage. TAMGA relit aussi les Snaps (même ceux du Snap Store) et les Flatpaks
  pour en refaire un .deb, un .rpm… Le Snap est écrit par TAMGA lui-même (aussi sous Windows) ; le Flatpak
  demande le programme `flatpak` sur l'ordinateur (Linux seulement), qui le « scelle ».
- **TAMGA pour Windows convertit aussi les paquets Linux** (.deb, .rpm, Arch, .sh, AppImage, Slackware, tar…),
  depuis la nouvelle tuile « Convertir un paquet Linux » ou en déposant les paquets, un ou plusieurs à la fois.
  Un **avertissement** explique ce qui ne peut se faire que sur l'ordinateur Linux : installer le paquet,
  savoir si une dépendance y est déjà installée, la vérification par lintian, rpmlint ou namcap, le dossier
  de construction (Windows perdrait les droits et les liens des fichiers) et les bibliothèques d'une AppImage.
  Le résultat donne la commande à taper « sur l'ordinateur Linux ». En ligne de commande, `tamga convert`
  affiche la même explication sous Windows.
- Testé sous Windows dans GitHub : des paquets d'Ubuntu convertis sous Windows s'installent et marchent sur
  Ubuntu, Fedora, openSUSE et Arch.

### Modifié
- En ligne de commande, les avertissements et les erreurs s'affichent en texte clair dans la langue du terminal
  (7 langues) au lieu de leur nom technique (`warn.…`).

### Corrigé
- `tamga analyze … | head` (ou toute commande dont la sortie est coupée) ne s'arrête plus sur une erreur
  « Broken pipe ».

## [0.1.2] - 2026-12-12 — Galerie des machines, logiciels installés, plusieurs paquets, installation capturée, AppImage

### Corrigé
- **Nom du fichier créé quand on change l'architecture** : en choisissant par exemple
  « aarch64 / arm64 » (Raspberry Pi 3, 4 et 5 en 64 bits) pour un paquet x86_64, la fenêtre
  d'enregistrement proposait encore un nom en `_amd64.deb`. Le nom suit maintenant l'architecture
  choisie, avec le mot de chaque format : `_arm64.deb`, `.aarch64.rpm`, `-aarch64.pkg.tar.zst` ;
  `_armhf.deb`, `.armv7hl.rpm`, `-armv7h.pkg.tar.zst` ; `_i386.deb`, `.i686.rpm` ; `_all.deb`,
  `.noarch.rpm`, `-any.pkg.tar.zst`. Même chose quand Java est inclus dans un paquet « toutes architectures ».

### Ajouté
- Le nom du fichier qui sera créé est affiché sur l'écran des dépendances, avant l'enregistrement.
- Avertissement immédiat quand l'architecture choisie ne correspond pas aux programmes du paquet :
  changer l'architecture change le nom et l'étiquette du paquet, pas les programmes.
- Les architectures sont présentées avec leurs deux noms (x86_64 / amd64, aarch64 / arm64,
  armv7 / armhf, i686 / i386…).
- « Convertir et installer » n'est plus proposé quand l'architecture choisie n'est pas celle de l'ordinateur.
- **Galerie des machines** (comme Raspberry Pi Imager ou la page de téléchargement de DietPi) : au lieu de
  choisir « aarch64 » ou « armhf » dans une liste, on choisit la machine sur son dessin (PC, portables,
  mini-PC, consoles portables, anciens PC, Raspberry Pi 2 à 5, Zero 2 W, 400 et 500, Compute Modules,
  Orange Pi, Radxa ROCK, ODROID, Pine64, Jetson, PinePhone, cartes RISC-V, serveurs ARM, POWER et IBM Z…),
  en 64 ou 32 bits. TAMGA indique les machines
  qui conviennent aux programmes du paquet. Aussi pour Java inclus dans le constructeur d'installateurs.
- **Refaire le fichier d'installation d'un logiciel installé** (comme Linux Mint) : la liste des logiciels
  installés (dpkg, rpm, pacman, et ceux installés par un .sh de TAMGA), puis le paquet refait à partir des
  fichiers du disque, réglages modifiés compris, dans son format ou un autre. Sous Windows : la liste
  « Applications », pour en refaire un setup.exe ou une version portable. En ligne de commande :
  `tamga installed`, `tamga repack`.
- **Installer plusieurs paquets d'un coup** (comme les .deb de LibreOffice) : un dossier, des fichiers ou
  directement l'archive .tar.gz / .zip, installés par une seule commande d'apt, dnf, zypper ou pacman ;
  les paquets d'un autre format sont d'abord convertis. En ligne de commande : `tamga install`.
- **Paquet à partir du dossier d'un programme** (un jeu ou un logiciel décompressé) : remis dans /opt,
  avec une commande pour le lancer et son entrée dans le menu avec son icône. `tamga folder`.
- **Installation capturée**, comme checkinstall : pour un programme en code source (configure, CMake, Meson,
  Makefile, Python) ou un script d'installation .sh. L'installation se fait dans une copie du système mise
  à l'écart : rien n'est installé pour de vrai, et TAMGA fait un vrai paquet des fichiers nouveaux.
  `tamga capture`.
- **AppImage** : lecture sans les lancer (→ .deb, .rpm, Arch…) et création (bibliothèques incluses,
  runtime officiel d'AppImage), dans la fenêtre et en ligne de commande (`--to appimage`).
- **Guide de la ligne de commande** en anglais, français et turc : [docs/CLI.md](docs/CLI.md), la page de
  manuel `man tamga`, et `tamga help <commande>` (ou `tamga <commande> --help`) dans la langue du terminal.
- `tamga installer … --arch aarch64` : la machine visée quand Java est inclus.

### Modifié
- Écran d'accueil : les outils sont présentés en tuiles.
- Runes turciques : la liste des mots proposés en bas a été retirée ; le style reste celui d'Akbuzat.
- `tamga --help` est plus court : la liste des commandes, puis `tamga help <commande>` pour le détail.

## [0.1.1] - 2026-12-08 — Vrais paramètres, runes d'Akbuzat

### Ajouté
- **Vrais paramètres** : une page entière, avec ses rubriques (Général, Apparence, Runes, Conversion,
  Mises à jour, Avancé), ouverte par le bouton **⚙ Paramètres** de l'en-tête ou **Ctrl+,**.
- Réglages enregistrés dans un **vrai fichier** (`~/.config/tamga/settings.json`,
  `%APPDATA%\tamga\settings.json` sous Windows), gardé après une mise à jour ou une réinstallation ;
  les anciens réglages sont repris automatiquement. Bouton « Afficher le dossier » et
  « Réinitialiser les paramètres ».
- **Thème clair** (ou comme le système) et **taille de l'interface** (80 à 150 %).
- **Dossier d'enregistrement** : à côté du fichier d'origine, ou toujours le même dossier.
- **Vos mots en runes** directement dans les Paramètres (rubrique Runes), enregistrés aussitôt,
  **sans plafond** : autant de mots et de runes que l'on veut (l'anneau fait défiler les mots quand ils
  sont trop nombreux pour tenir autour du sceau ; la pluie de runes les montre tous).
- Mode verbeux : **liste complète des terminaux** connus ; ceux qui ne sont pas installés sont grisés.
  **Hyper** ajouté (il s'ouvre dans le dossier du journal et la commande à coller est copiée, car Hyper ne
  sait pas lancer une commande envoyée par un autre programme). Sous Windows : PowerShell, Windows Terminal ou Hyper.
- Pour chaque mot en runes : **Anneau**, **Pluie** ou les deux. Bouton « Reprendre mes mots du jeu Akbuzat »
  (lit le fichier de réglages du jeu sur l'ordinateur).
- Explication du bouton « Créer un installateur pour un programme Windows (.exe) » (infobulle, titre
  de la fenêtre de choix, première ligne de l'assistant).

### Modifié
- Les runes s'écrivent **comme dans le jeu Akbuzat** (même règles que `rune_script.gd`) : chaque voyelle
  est écrite, la forme des consonnes suit la voyelle la plus proche, K à cinq formes, h → k, v/f → b,
  c/j → ç ; les mots par défaut sont exactement ceux d'Akbuzat (TÜRK, ALLAH, TÜRKİYE, MOHAMED S.A.V., İSLAM).
- Les installateurs de programmes Java faits par d'autres éditeurs sont appelés ainsi partout,
  sans nom de marque.
- Le bouton des runes de l'en-tête est retiré (tout est dans les Paramètres).

### Corrigé
- Les mots en runes choisis semblaient perdus au redémarrage : la fenêtre s'ouvrait sans relire
  les mots enregistrés (et un nouvel enregistrement les remplaçait).
- Le bouton des Paramètres ressemblait à un soleil : c'est maintenant une roue dentée avec son nom.

## [0.1] - Le moteur de conversion

### Ajouté
- Moteur de conversion en Rust pur (`core/`, crate `tamga-core`) : aucun outil externe nécessaire.
- Lecture et écriture des paquets **.deb**, **.rpm** (format v4, empreintes SHA-256),
  **Arch** (.pkg.tar.zst avec .PKGINFO et .MTREE) et des installateurs **.sh** de TAMGA.
- Analyse des programmes (ELF) : bibliothèques utilisées, glibc minimale.
- Traduction des dépendances par distribution : système local, tables de correspondance,
  règles de nommage Debian, recherche en ligne Repology (avec cache local).
- Installateur .sh autonome en 7 langues : vérification de l'architecture, de la glibc et des
  bibliothèques, sauvegarde des fichiers remplacés, désinstallateur.
- Adaptation optionnelle des scripts d'installation d'un format à l'autre.
- Fusion /usr automatique et fichier ld.so.conf.d quand les bibliothèques sont dans un
  dossier inhabituel pour la distribution cible.
- Interface complète : avertissement au premier lancement, analyse du paquet, choix du format
  et de la distribution cible, tableau des dépendances, résultat avec la commande d'installation,
  fenêtre « À propos ».
- Mode texte : `tamga analyze|deps|convert|system`.
- Nouveau logo (sceau turquoise) comme icône de l'application et favicon.
- Installateurs de TAMGA : .deb, .rpm, AppImage, .sh et archive du code source.
- Construction automatique des installateurs par GitHub Actions, publiés sur la page Releases.
- Installateurs pour les processeurs ARM : aarch64/arm64 (64 bits) et armhf (32 bits, sans AppImage).
- Nouveaux formats, comme Alien : paquets **Slackware** (.txz, .tgz, .tbz, .tlz), **archives tar**
  (.tar, .tar.gz, .tar.xz, .tar.bz2, .tar.zst, .tar.lz, .tar.lzma, .tar.Z, .tar.lz4) et **Stampede** (.slp),
  en lecture et en écriture ; paquets **Solaris** (.pkg, .pkg.gz) en lecture.
- Slackware : slack-desc, doinst.sh, liens symboliques et fichiers de configuration « .new » gérés comme makepkg.
- Archives tar sans structure de paquet : rangées dans /opt/<nom> avec des raccourcis dans /usr/bin.
- Bouton **Installer** et **Convertir et installer** (comme AlienGUI) : installation avec apt, dnf, zypper,
  pacman ou upgradepkg, mot de passe demandé par pkexec. En mode texte : `--install`.
- Choix de la compression des archives tar et Slackware (`--compress` en mode texte).
- Dépendances des scripts : l'interpréteur indiqué par « #! » (Python, Perl, Ruby, Node, PHP, Lua,
  Tcl…) est ajouté aux dépendances avec le bon nom de paquet pour la distribution cible.
- Runes turciques animées pendant le travail : *tamga* et *türük* en alphabet de l'Orkhon,
  police Noto Sans Old Turkic (SIL Open Font License 1.1).
- Fenêtre « Vos mots en runes » (comme dans le jeu Akbuzat) : liste des mots avec suppression, ajout avec
  transcription en direct (formes dures et douces des consonnes, ligatures ng, nç, nt), 16 mots du vieux turc
  proposés avec leur sens (tengri, ötüken, bengü, kağan, Umay…), mots par défaut (tamga, Türk, Allah, Türkiye,
  Mohamed S.A.V., İslam) et aperçu.
- Installation en une ligne pour Linux : `curl -fsSL https://raw.githubusercontent.com/davidharputoglu/tamga/main/install.sh | bash`
  (bon fichier pour la distribution et le processeur, empreinte SHA-256 vérifiée, apt/dnf/zypper/pacman ;
  `--appimage` sans droits administrateur, `--uninstall`) ; testée sur Ubuntu, Debian, Mint, Fedora, Arch, ARM.
- Page GitHub : captures d'écran, installation en une ligne, aide en cas de problème, résumé du mode texte.
- Voyage en runes pendant le travail : saut dans l'hyperespace au départ (les runes jaillissent du sceau à la
  vitesse de la lumière), puis pluie de runes turciques sur deux plans de profondeur, où passent vos mots en
  or, dans le sens de lecture ; réglage pour le désactiver, arrêté si le système demande moins d'animations.
- Bibliothèques manquantes fournies avec le paquet : recherche dans les dépôts officiels de la distribution
  d'origine (Debian, Ubuntu, Fedora, AlmaLinux/EPEL, openSUSE, Arch), téléchargement HTTPS vérifié par
  SHA-256, dossier privé /usr/lib/tamga/<paquet> et programmes lancés avec ce dossier ; ce dont ces
  bibliothèques ont besoin est vérifié à son tour. Pour une cible distante (Fedora, openSUSE, Debian/Ubuntu),
  la présence des bibliothèques est vérifiée dans ses propres dépôts. Tests réels automatiques (GitHub Actions).
- Mode verbeux : journal détaillé affiché en direct dans un terminal (automatique ou choisi, ou commande
  personnalisée) et enregistré dans ~/.cache/tamga/journal.log ; `--verbose` en mode texte. Fenêtre « Paramètres ».
- Plusieurs paquets d'un coup (interface et mode texte).
- Vérification du paquet créé : relecture par TAMGA, dpkg-deb / rpm -K, puis lintian, rpmlint ou namcap ;
  résultat expliqué en clair (`--test` en mode texte).
- Dossier de construction modifiable (package.info + files/ + scripts/), rouvrable dans TAMGA (`--folder`).
- Corriger les droits des fichiers (`--fixperms`), choisir l'architecture (`--arch`), révision + 1 (`--bump`).
- Programmes Java (.jar) : paquet complet (commande, menu, icônes), Java en dépendance selon la distribution
  (default-jre, java, java-runtime…), option « Inclure Java » (Eclipse Temurin depuis adoptium.net, vérifié
  par SHA-256, version LTS suffisante choisie automatiquement) ; `--with-java` en mode texte.
- Assistant « Créer un installateur » pour les .jar : informations pré-remplies, icône trouvée, choisie ou
  créée (initiales, police Noto Sans Bold), tous les formats d'un coup (.deb, .rpm, .rpm openSUSE, Arch, .sh) ;
  `tamga installer` en mode texte.
- Installateurs install4j : lancés en mode silencieux avec l'accord de l'utilisateur (réglage « Me demander
  à chaque fois » / « Toujours autoriser » / « Ne jamais lancer »), enfermés avec bubblewrap s'il est
  installé ; désinstallateur retiré, commandes dans /usr/bin, entrées de menu reprises (`--allow-installer`).
- Icônes : toutes les tailles Linux (16 à 512) et fichier .ico Windows fabriqués depuis n'importe quelle image.
- Tests réels automatiques des .jar, d'install4j et d'IzPack (`.github/workflows/test-java.yml`).
- Récupérer le programme Java d'un paquet ou d'un installateur en un seul .jar (bouton sur l'écran du paquet,
  `tamga jar` en mode texte) : lanceurs (scripts, Gradle, install4j), configuration jpackage ou manifeste ;
  .jar réunis, fichiers « services » fusionnés, signatures devenues invalides retirées.
- Installateurs IzPack (.jar) : lancés sans fenêtre (`-options-system`) avec l'accord de l'utilisateur, même
  réglage et même isolation qu'install4j ; Java téléchargé pour les lancer s'il manque.
- Programmes installés par install4j ou IzPack : Java ajouté en dépendance s'ils n'ont pas le leur, ou inclus
  dans le paquet (« Inclure Java ») avec des commandes qui le désignent.
- **Installateurs Windows** (`setup.exe`) et **versions portables** (un seul .exe, sans installation) :
  - pour un programme Java (Java pour Windows inclus, javaw.exe pour les programmes à fenêtres) ou un
    programme Windows (un .exe ou tout son dossier ; nom, version, éditeur et icône lus dans le .exe) ;
  - assistant d'installation Windows natif en 7 langues (arabe de droite à gauche), page de licence,
    installation standard ou personnalisée (dossier, pour moi ou pour tous, composants, raccourcis Bureau
    et menu Démarrer, types de fichiers), entrée dans « Applications », désinstallateur ;
  - droits d'administrateur demandés seulement pour une installation pour tous les utilisateurs ;
  - installation sans fenêtre : `/S`, `/D=`, `/LANG=`, `/ALLUSERS`, `/NODESKTOP`, `/NOSTARTMENU`,
    `/COMPONENTS=`, `/NOASSOC` ;
  - version portable : extraite une seule fois, lancements suivants immédiats, programmes en ligne de
    commande dans la console d'origine ;
  - en mode texte : `tamga windows programme.exe|dossier` et `tamga installer programme.jar --for win-setup,win-portable`.
- **TAMGA pour Windows** (Windows 10 et 11, 64 bits) : accueil consacré aux installateurs Windows (.exe,
  .jar, dossier), livré en `setup.exe` et en version portable fabriqués par TAMGA lui-même
  (`tools/build-windows.ps1`) ; mode verbeux affiché dans PowerShell.
- Tests réels sur Windows (`.github/workflows/test-windows.yml`) : installation pour l'utilisateur et pour
  tous, raccourcis, lancement, désinstallation, versions portables, captures de l'assistant, et TAMGA
  lui-même construit, installé, lancé et désinstallé.
- Choix de la langue de l'application dans la fenêtre **Paramètres** (drapeaux et noms des langues),
  au lieu de la barre en bas de l'écran d'accueil.
- Raccourci **Ctrl+,** (⌘+, sur Mac) pour ouvrir les Paramètres.
- **Mise à jour automatique** : TAMGA lit `latest.json` sur sa page Releases (au démarrage puis toutes les
  12 heures), reconnaît sa façon d'être installé (.deb, .rpm, .sh, AppImage, setup.exe, version portable),
  télécharge le bon fichier, vérifie son empreinte SHA-256 et l'installe : sans fenêtre pour l'AppImage et
  sous Windows, avec un bouton « Installer la mise à jour » quand il faut les droits d'administrateur.
  Bandeau « Redémarrer maintenant », réglages dans Paramètres → Mises à jour, `tamga update` en mode texte.
  Le numéro de construction (GitHub Actions) est gravé dans TAMGA et affiché dans les Paramètres.
- Tests réels de la mise à jour : Ubuntu, Debian, Fedora, openSUSE, Arch, AppImage, ARM
  (`.github/workflows/test-update.yml`) et Windows (installation ouverte pendant la mise à jour, version portable).

### Corrigé
- `tamga --help`, `tamga -h` et `tamga help` affichent l'aide du mode texte (au lieu d'ouvrir la fenêtre).
- Fenêtre vide sur certains ordinateurs Linux (carte NVIDIA, Wayland, machine virtuelle) :
  TAMGA désactive le rendu « DMA-BUF » de WebKitGTK, et l'affichage composé dans une machine
  virtuelle. Une variable `WEBKIT_DISABLE_…` donnée par la personne est gardée.
- Texte invisible sur les systèmes sans polices (openSUSE minimal…) et drapeaux des langues en carrés
  sous Windows : TAMGA embarque ses polices (Noto Sans, Noto Sans Arabic, drapeaux Noto Color Emoji,
  flèches et signes DejaVu Sans). Les boutons « ✕ » de la fenêtre des runes s'affichent partout.
- Arabe : les textes des fenêtres (Paramètres, avertissement, résultats…) sont alignés à droite.
- Icônes de l'application (Linux, Windows, macOS) refaites toutes à partir de l'image d'origine
  `assets/logo-tamga.png`, sans retouche.
- Version de Java minimale : les classes réservées aux Java récents (jar multi-version, module-info) ne
  comptent plus.
- Champs des formulaires alignés et contenus dans leur carte (y compris en arabe).
- Le clic sur la zone de dépôt ouvre la vraie fenêtre de choix de fichier (module dialog).
- Le nom du fichier s'affiche correctement quel que soit le séparateur de chemin.
- Identifiant de l'application : `io.github.davidharputoglu.tamga` (au lieu de `com.tauri.dev`).
- CHANGELOG remis en ordre, drapeaux du README réparés.

## [0.1.2] - Les langues

### Ajouté
- Moteur de traduction `src/i18n.js` avec chargement dynamique des langues.
- Sélecteur de langue visuel avec 7 drapeaux.
- Détection automatique de la langue du système au premier lancement.
- Bascule RTL (droite à gauche) automatique pour l'arabe.
- Mémorisation de la langue choisie dans le localStorage.
- Traduction du mot "version" dans les 7 langues.

## [0.1.1] - Première fenêtre vivante

### Ajouté
- Initialisation du projet Tauri (backend Rust + WebView native).
- Première fenêtre TAMGA : thème turquoise / anthracite.
- Création de `src/index.html` et `src/style.css`.
- Synchronisation de la version 0.1.1 dans package.json, tauri.conf.json et Cargo.toml.

## [0.1.0] - Naissance du projet

### Ajouté
- 🏵️ Choix du nom : **TAMGA** (le sceau turcique).
- 🎨 Identité visuelle : logo turquoise sur fond anthracite.
- 🌍 Support multilingue : TR, FR, EN, AR (RTL), IT, PT, ES.
- ⚖️ Documents légaux : LICENSE (MIT), DISCLAIMER.md, PRIVACY.md.
- 🛠️ Choix technologique : Rust + Tauri.
