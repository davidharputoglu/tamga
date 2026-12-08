# Politique de confidentialité

- TAMGA ne collecte **aucune donnée personnelle**.
- Aucune télémétrie, aucun traceur, aucune publicité.
- Lors des recherches en ligne (option « Chercher en ligne », activable ou désactivable dans
  l'écran de conversion) :
  - seul le **nom du paquet** est envoyé au service public Repology (repology.org) ;
  - pour fournir une bibliothèque manquante, TAMGA télécharge en **HTTPS** les listes de paquets et
    les paquets nécessaires depuis les **serveurs officiels** des distributions (archive.ubuntu.com,
    ports.ubuntu.com, deb.debian.org, archive.debian.org, dl.fedoraproject.org,
    archives.fedoraproject.org, repo.almalinux.org, vault.almalinux.org, download.opensuse.org,
    geo.mirror.pkgbuild.com, mirrors.kernel.org). Comme pour tout téléchargement, ces serveurs voient
    votre adresse IP et le nom des fichiers demandés ; rien d'autre n'est envoyé.
- Option « Inclure Java » (programmes .jar, désactivable) : TAMGA demande à **api.adoptium.net** quelle
  est la dernière version d'Eclipse Temurin, puis la télécharge en **HTTPS** (fichiers hébergés sur
  **github.com**). Seuls la version de Java, le type de processeur et le système (linux ou windows) sont
  envoyés. Pour les installateurs Windows d'un programme Java, le Java pour Windows est téléchargé de la
  même façon (il est toujours inclus).
- Installateurs IzPack : s'il n'y a pas de Java sur l'ordinateur pour les lancer, TAMGA télécharge Eclipse
  Temurin de la même façon (api.adoptium.net, github.com).
- Installateurs install4j et IzPack : TAMGA ne les lance **qu'avec votre accord** (réglage dans « Paramètres »).
  Avec bubblewrap, l'installateur n'a accès ni à Internet ni à vos fichiers personnels ; sans bubblewrap,
  il est lancé dans des dossiers temporaires mais pourrait, comme tout programme, contacter Internet.
- Les vérifications sur votre machine (paquet installé ? disponible dans les dépôts ?)
  utilisent les outils de votre distribution (dpkg, apt, rpm, dnf, zypper, pacman) ;
  ces outils peuvent eux-mêmes contacter les dépôts configurés sur votre système.
- Un cache local est stocké sur votre machine pour accélérer les recherches
  suivantes (`~/.cache/tamga/` : résultats, listes de paquets, paquets et bibliothèques
  téléchargés). Vous pouvez le supprimer à tout moment depuis la fenêtre « À propos ».
- Le mode verbeux (fenêtre « Paramètres », désactivé par défaut) écrit un journal de ce que fait
  TAMGA dans `~/.cache/tamga/journal.log`, sur votre machine uniquement.
- Sous Windows, le cache et le journal sont dans `%LOCALAPPDATA%\tamga\`.
- Installateurs Windows fabriqués par TAMGA (setup.exe, versions portables) : ils ne contactent **jamais**
  Internet et ne collectent rien. L'installation écrit seulement ce qu'il faut à Windows : les fichiers
  du programme, ses raccourcis, son entrée dans « Applications » et, si vous les cochez, ses types de
  fichiers ; le désinstallateur retire tout cela. Une version portable s'extrait une seule fois dans
  `%LOCALAPPDATA%\TAMGA\portable\` (dossier que vous pouvez supprimer à tout moment).
- Mises à jour de TAMGA (fenêtre « Paramètres » → « Mises à jour », activées par défaut, désactivables) :
  au démarrage puis toutes les 12 heures, TAMGA lit en **HTTPS** le fichier `latest.json` de sa page
  Releases sur **github.com** (fichiers servis par objects.githubusercontent.com). S'il y a une nouvelle
  version, il télécharge de la même façon le fichier d'installation qui lui correspond et vérifie son
  empreinte SHA-256. Rien n'est envoyé : GitHub voit seulement, comme pour tout téléchargement, votre
  adresse IP et le nom des fichiers demandés. Le fichier téléchargé est gardé dans `~/.cache/tamga/update/`
  (Windows : `%LOCALAPPDATA%\tamga\update\`) le temps de l'installation.
- Paramètres de TAMGA : gardés sur votre ordinateur, dans `~/.config/tamga/settings.json` (Windows :
  `%APPDATA%\tamga\settings.json`). Rien n'est envoyé. Paramètres → Avancé → « Réinitialiser » les efface.
- Bouton « Reprendre mes mots du jeu Akbuzat » : TAMGA lit seulement, sur votre ordinateur, le fichier des
  réglages du jeu (`~/.local/share/Akbuzat/settings.cfg`, Windows : `%APPDATA%\Akbuzat\settings.cfg`)
  pour y trouver vos mots en runes. Rien n'est modifié ni envoyé.
- TAMGA fonctionne entièrement hors-ligne pour les conversions simples et pour les installateurs Windows
  des programmes Windows.
