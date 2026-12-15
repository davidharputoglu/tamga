#!/bin/sh
# TAMGA — installation en une ligne / one-line installation / tek satırda kurulum
#
#   curl -fsSL https://raw.githubusercontent.com/davidharputoglu/tamga/main/install.sh | bash
#
# Le script choisit sur la page Releases de GitHub le bon fichier pour votre distribution et
# votre processeur (.deb, .rpm ou .sh), vérifie son empreinte SHA-256, puis l'installe avec le
# gestionnaire de paquets du système (apt, dnf, zypper, pacman…).
# The script picks the right file for your distribution and processor, checks its SHA-256
# checksum and installs it with the system's package manager.
#
# Options (curl … | bash -s -- <options>) :
#   --yes        sans question / no questions
#   --appimage   AppImage dans ~/.local, sans droits administrateur / no root needed
#   --uninstall  désinstaller TAMGA / uninstall TAMGA
#   --help
# TAMGA_VERSION=0.1.10 : une version précise au lieu de la dernière / a given version.

# Tout est dans des fonctions, lancées à la dernière ligne : un téléchargement interrompu
# n'exécute rien. / Everything runs from the last line: a cut download runs nothing.

REPO="davidharputoglu/tamga"
GLIBC_MIN="2.35"

set_language() {
  tl="${LC_ALL:-${LC_MESSAGES:-${LANG:-en}}}"
  case "$tl" in fr*) TL=fr ;; tr*) TL="tr" ;; es*) TL=es ;; it*) TL=it ;; pt*) TL=pt ;; ar*) TL="ar" ;; *) TL=en ;; esac
  case "$TL" in
  fr)
    M_TITLE="TAMGA — installation"
    M_SYSTEM="Système : %s · processeur %s"
    M_ARCH="Ce processeur (%s) n'est pas pris en charge. TAMGA existe pour x86_64, aarch64 (arm64) et armhf (ARMv7)."
    M_GLIBC="Système trop ancien : glibc %s, TAMGA demande la version %s ou plus récente."
    M_MUSL="Ce système n'utilise pas la glibc (Alpine ?) : TAMGA ne peut pas y fonctionner."
    M_NOFETCH="curl ou wget est nécessaire."
    M_NOSUM="sha256sum (ou shasum) est nécessaire pour vérifier le téléchargement."
    M_LATEST="Recherche de la dernière version…"
    M_NORELEASE="Impossible de lire la page Releases (%s). Vérifiez la connexion Internet."
    M_NOTFOUND="Aucun fichier pour ce système dans cette version de TAMGA."
    M_PLAN="TAMGA %s va être installé avec %s (fichier %s)."
    M_ASK="Continuer ? [O/n] "
    M_ABORT="Annulé."
    M_DOWNLOAD="Téléchargement de %s…"
    M_SUMOK="Empreinte SHA-256 vérifiée."
    M_SUMBAD="Empreinte SHA-256 incorrecte : le fichier est abîmé ou a été modifié. Rien n'a été installé."
    M_SUDO="Les droits administrateur sont nécessaires : votre mot de passe peut être demandé."
    M_NOROOT="Impossible d'obtenir les droits administrateur : installez sudo, lancez cette commande en root, ou utilisez --appimage (sans droits administrateur)."
    M_DEPS="Installation des bibliothèques nécessaires (%s)…"
    M_DONE="TAMGA %s est installé. Ouvrez-le depuis le menu des applications, ou tapez : tamga"
    M_DONE_AI="TAMGA %s est installé dans %s. Ouvrez-le depuis le menu des applications, ou tapez : tamga"
    M_PATH="Ajoutez %s à votre PATH pour taper « tamga » dans un terminal."
    M_FAIL="L'installation a échoué."
    M_UNINST="Désinstallation de TAMGA (%s)…"
    M_UNDONE="TAMGA est désinstallé."
    M_NOTINST="TAMGA n'est pas installé."
    M_NOAI="Pas d'AppImage pour ce processeur (%s) : utilisez l'installation normale."
    M_HELP="Utilisation : curl -fsSL https://raw.githubusercontent.com/$REPO/main/install.sh | bash -s -- [options]
  --yes        sans question
  --appimage   AppImage dans ~/.local, sans droits administrateur
  --uninstall  désinstaller TAMGA
Variable TAMGA_VERSION=0.1.10 : une version précise au lieu de la dernière."
    ;;
  tr)
    M_TITLE="TAMGA — kurulum"
    M_SYSTEM="Sistem: %s · işlemci %s"
    M_ARCH="Bu işlemci (%s) desteklenmiyor. TAMGA x86_64, aarch64 (arm64) ve armhf (ARMv7) için var."
    M_GLIBC="Sistem çok eski: glibc %s, TAMGA %s veya daha yeni bir sürüm ister."
    M_MUSL="Bu sistem glibc kullanmıyor (Alpine?): TAMGA burada çalışamaz."
    M_NOFETCH="curl ya da wget gerekli."
    M_NOSUM="İndirilen dosyayı doğrulamak için sha256sum (ya da shasum) gerekli."
    M_LATEST="En son sürüm aranıyor…"
    M_NORELEASE="Releases sayfası okunamadı (%s). İnternet bağlantısını denetleyin."
    M_NOTFOUND="TAMGA'nın bu sürümünde bu sistem için dosya yok."
    M_PLAN="TAMGA %s, %s ile kurulacak (dosya %s)."
    M_ASK="Devam edilsin mi? [E/h] "
    M_ABORT="İptal edildi."
    M_DOWNLOAD="%s indiriliyor…"
    M_SUMOK="SHA-256 özeti doğrulandı."
    M_SUMBAD="SHA-256 özeti yanlış: dosya bozuk ya da değiştirilmiş. Hiçbir şey kurulmadı."
    M_SUDO="Yönetici yetkisi gerekli: parolanız sorulabilir."
    M_NOROOT="Yönetici yetkisi alınamadı: sudo kurun, bu komutu root olarak çalıştırın ya da --appimage kullanın (yönetici yetkisi gerekmez)."
    M_DEPS="Gerekli kütüphaneler kuruluyor (%s)…"
    M_DONE="TAMGA %s kuruldu. Uygulamalar menüsünden açın ya da şunu yazın: tamga"
    M_DONE_AI="TAMGA %s, %s içine kuruldu. Uygulamalar menüsünden açın ya da şunu yazın: tamga"
    M_PATH="Terminalde « tamga » yazabilmek için %s klasörünü PATH'e ekleyin."
    M_FAIL="Kurulum başarısız oldu."
    M_UNINST="TAMGA kaldırılıyor (%s)…"
    M_UNDONE="TAMGA kaldırıldı."
    M_NOTINST="TAMGA kurulu değil."
    M_NOAI="Bu işlemci (%s) için AppImage yok: normal kurulumu kullanın."
    M_HELP="Kullanım: curl -fsSL https://raw.githubusercontent.com/$REPO/main/install.sh | bash -s -- [seçenekler]
  --yes        soru sormadan
  --appimage   ~/.local içine AppImage, yönetici yetkisi gerekmez
  --uninstall  TAMGA'yı kaldır
TAMGA_VERSION=0.1.10 değişkeni: en sonuncusu yerine belirli bir sürüm."
    ;;
  es)
    M_TITLE="TAMGA — instalación"
    M_SYSTEM="Sistema: %s · procesador %s"
    M_ARCH="Este procesador (%s) no es compatible. TAMGA existe para x86_64, aarch64 (arm64) y armhf (ARMv7)."
    M_GLIBC="Sistema demasiado antiguo: glibc %s, TAMGA necesita la versión %s o más reciente."
    M_MUSL="Este sistema no usa glibc (¿Alpine?): TAMGA no puede funcionar en él."
    M_NOFETCH="Se necesita curl o wget."
    M_NOSUM="Se necesita sha256sum (o shasum) para comprobar la descarga."
    M_LATEST="Buscando la última versión…"
    M_NORELEASE="No se pudo leer la página Releases (%s). Compruebe la conexión a Internet."
    M_NOTFOUND="No hay ningún archivo para este sistema en esta versión de TAMGA."
    M_PLAN="TAMGA %s se instalará con %s (archivo %s)."
    M_ASK="¿Continuar? [S/n] "
    M_ABORT="Cancelado."
    M_DOWNLOAD="Descargando %s…"
    M_SUMOK="Suma SHA-256 comprobada."
    M_SUMBAD="Suma SHA-256 incorrecta: el archivo está dañado o ha sido modificado. No se ha instalado nada."
    M_SUDO="Se necesitan permisos de administrador: puede que se le pida la contraseña."
    M_NOROOT="No se pudieron obtener permisos de administrador: instale sudo, ejecute esta orden como root o use --appimage (sin permisos de administrador)."
    M_DEPS="Instalando las bibliotecas necesarias (%s)…"
    M_DONE="TAMGA %s está instalado. Ábralo desde el menú de aplicaciones o escriba: tamga"
    M_DONE_AI="TAMGA %s está instalado en %s. Ábralo desde el menú de aplicaciones o escriba: tamga"
    M_PATH="Añada %s a su PATH para escribir « tamga » en un terminal."
    M_FAIL="La instalación ha fallado."
    M_UNINST="Desinstalando TAMGA (%s)…"
    M_UNDONE="TAMGA está desinstalado."
    M_NOTINST="TAMGA no está instalado."
    M_NOAI="No hay AppImage para este procesador (%s): use la instalación normal."
    M_HELP="Uso: curl -fsSL https://raw.githubusercontent.com/$REPO/main/install.sh | bash -s -- [opciones]
  --yes        sin preguntas
  --appimage   AppImage en ~/.local, sin permisos de administrador
  --uninstall  desinstalar TAMGA
Variable TAMGA_VERSION=0.1.10: una versión concreta en lugar de la última."
    ;;
  it)
    M_TITLE="TAMGA — installazione"
    M_SYSTEM="Sistema: %s · processore %s"
    M_ARCH="Questo processore (%s) non è supportato. TAMGA esiste per x86_64, aarch64 (arm64) e armhf (ARMv7)."
    M_GLIBC="Sistema troppo vecchio: glibc %s, TAMGA richiede la versione %s o più recente."
    M_MUSL="Questo sistema non usa glibc (Alpine?): TAMGA non può funzionarci."
    M_NOFETCH="Serve curl o wget."
    M_NOSUM="Serve sha256sum (o shasum) per verificare il download."
    M_LATEST="Ricerca dell'ultima versione…"
    M_NORELEASE="Impossibile leggere la pagina Releases (%s). Controlla la connessione a Internet."
    M_NOTFOUND="Nessun file per questo sistema in questa versione di TAMGA."
    M_PLAN="TAMGA %s verrà installato con %s (file %s)."
    M_ASK="Continuare? [S/n] "
    M_ABORT="Annullato."
    M_DOWNLOAD="Download di %s…"
    M_SUMOK="Impronta SHA-256 verificata."
    M_SUMBAD="Impronta SHA-256 errata: il file è danneggiato o è stato modificato. Non è stato installato nulla."
    M_SUDO="Servono i diritti di amministratore: potrebbe esserti chiesta la password."
    M_NOROOT="Impossibile ottenere i diritti di amministratore: installa sudo, esegui questo comando come root o usa --appimage (senza diritti di amministratore)."
    M_DEPS="Installazione delle librerie necessarie (%s)…"
    M_DONE="TAMGA %s è installato. Aprilo dal menu delle applicazioni o digita: tamga"
    M_DONE_AI="TAMGA %s è installato in %s. Aprilo dal menu delle applicazioni o digita: tamga"
    M_PATH="Aggiungi %s al PATH per digitare « tamga » in un terminale."
    M_FAIL="L'installazione non è riuscita."
    M_UNINST="Disinstallazione di TAMGA (%s)…"
    M_UNDONE="TAMGA è disinstallato."
    M_NOTINST="TAMGA non è installato."
    M_NOAI="Nessuna AppImage per questo processore (%s): usa l'installazione normale."
    M_HELP="Uso: curl -fsSL https://raw.githubusercontent.com/$REPO/main/install.sh | bash -s -- [opzioni]
  --yes        senza domande
  --appimage   AppImage in ~/.local, senza diritti di amministratore
  --uninstall  disinstalla TAMGA
Variabile TAMGA_VERSION=0.1.10: una versione precisa invece dell'ultima."
    ;;
  pt)
    M_TITLE="TAMGA — instalação"
    M_SYSTEM="Sistema: %s · processador %s"
    M_ARCH="Este processador (%s) não é suportado. O TAMGA existe para x86_64, aarch64 (arm64) e armhf (ARMv7)."
    M_GLIBC="Sistema antigo demais: glibc %s, o TAMGA precisa da versão %s ou mais recente."
    M_MUSL="Este sistema não usa glibc (Alpine?): o TAMGA não pode funcionar nele."
    M_NOFETCH="É preciso curl ou wget."
    M_NOSUM="É preciso sha256sum (ou shasum) para verificar o download."
    M_LATEST="Procurando a versão mais recente…"
    M_NORELEASE="Não foi possível ler a página Releases (%s). Verifique a conexão com a Internet."
    M_NOTFOUND="Nenhum arquivo para este sistema nesta versão do TAMGA."
    M_PLAN="O TAMGA %s será instalado com %s (arquivo %s)."
    M_ASK="Continuar? [S/n] "
    M_ABORT="Cancelado."
    M_DOWNLOAD="Baixando %s…"
    M_SUMOK="Soma SHA-256 verificada."
    M_SUMBAD="Soma SHA-256 incorreta: o arquivo está danificado ou foi modificado. Nada foi instalado."
    M_SUDO="São necessários direitos de administrador: sua senha pode ser pedida."
    M_NOROOT="Não foi possível obter direitos de administrador: instale o sudo, execute este comando como root ou use --appimage (sem direitos de administrador)."
    M_DEPS="Instalando as bibliotecas necessárias (%s)…"
    M_DONE="O TAMGA %s está instalado. Abra-o pelo menu de aplicativos ou digite: tamga"
    M_DONE_AI="O TAMGA %s está instalado em %s. Abra-o pelo menu de aplicativos ou digite: tamga"
    M_PATH="Adicione %s ao seu PATH para digitar « tamga » num terminal."
    M_FAIL="A instalação falhou."
    M_UNINST="Desinstalando o TAMGA (%s)…"
    M_UNDONE="O TAMGA foi desinstalado."
    M_NOTINST="O TAMGA não está instalado."
    M_NOAI="Não há AppImage para este processador (%s): use a instalação normal."
    M_HELP="Uso: curl -fsSL https://raw.githubusercontent.com/$REPO/main/install.sh | bash -s -- [opções]
  --yes        sem perguntas
  --appimage   AppImage em ~/.local, sem direitos de administrador
  --uninstall  desinstalar o TAMGA
Variável TAMGA_VERSION=0.1.10: uma versão específica em vez da mais recente."
    ;;
  ar)
    M_TITLE="TAMGA — التثبيت"
    M_SYSTEM="النظام: %s · المعالج %s"
    M_ARCH="هذا المعالج (%s) غير مدعوم. يتوفر TAMGA لمعالجات x86_64 وaarch64 (arm64) وarmhf (ARMv7)."
    M_GLIBC="النظام قديم جداً: glibc %s، ويحتاج TAMGA إلى الإصدار %s أو أحدث."
    M_MUSL="هذا النظام لا يستخدم glibc (Alpine؟): لا يمكن تشغيل TAMGA عليه."
    M_NOFETCH="يلزم وجود curl أو wget."
    M_NOSUM="يلزم وجود sha256sum (أو shasum) للتحقق من التنزيل."
    M_LATEST="جارٍ البحث عن أحدث إصدار…"
    M_NORELEASE="تعذّرت قراءة صفحة Releases (%s). تحقّق من الاتصال بالإنترنت."
    M_NOTFOUND="لا يوجد ملف لهذا النظام في هذا الإصدار من TAMGA."
    M_PLAN="سيُثبَّت TAMGA %s باستخدام %s (الملف %s)."
    M_ASK="متابعة؟ [Y/n] "
    M_ABORT="أُلغي."
    M_DOWNLOAD="جارٍ تنزيل %s…"
    M_SUMOK="تم التحقق من بصمة SHA-256."
    M_SUMBAD="بصمة SHA-256 غير صحيحة: الملف تالف أو معدَّل. لم يُثبَّت شيء."
    M_SUDO="تلزم صلاحيات المدير: قد تُطلب كلمة المرور."
    M_NOROOT="تعذّر الحصول على صلاحيات المدير: ثبّت sudo، أو شغّل هذا الأمر بصفة root، أو استخدم --appimage (دون صلاحيات المدير)."
    M_DEPS="جارٍ تثبيت المكتبات اللازمة (%s)…"
    M_DONE="تم تثبيت TAMGA %s. افتحه من قائمة التطبيقات أو اكتب: tamga"
    M_DONE_AI="تم تثبيت TAMGA %s في %s. افتحه من قائمة التطبيقات أو اكتب: tamga"
    M_PATH="أضف %s إلى PATH لكتابة « tamga » في الطرفية."
    M_FAIL="فشل التثبيت."
    M_UNINST="جارٍ إلغاء تثبيت TAMGA (%s)…"
    M_UNDONE="أُلغي تثبيت TAMGA."
    M_NOTINST="TAMGA غير مثبَّت."
    M_NOAI="لا يوجد AppImage لهذا المعالج (%s): استخدم التثبيت العادي."
    M_HELP="الاستخدام: curl -fsSL https://raw.githubusercontent.com/$REPO/main/install.sh | bash -s -- [خيارات]
  --yes        دون أسئلة
  --appimage   ملف AppImage في ‎~/.local دون صلاحيات المدير
  --uninstall  إلغاء تثبيت TAMGA
المتغير TAMGA_VERSION=0.1.10: إصدار محدد بدلاً من الأحدث."
    ;;
  *)
    M_TITLE="TAMGA — installation"
    M_SYSTEM="System: %s · processor %s"
    M_ARCH="This processor (%s) is not supported. TAMGA exists for x86_64, aarch64 (arm64) and armhf (ARMv7)."
    M_GLIBC="This system is too old: glibc %s, TAMGA needs version %s or newer."
    M_MUSL="This system does not use glibc (Alpine?): TAMGA cannot run on it."
    M_NOFETCH="curl or wget is needed."
    M_NOSUM="sha256sum (or shasum) is needed to check the download."
    M_LATEST="Looking for the latest version…"
    M_NORELEASE="Cannot read the Releases page (%s). Check the Internet connection."
    M_NOTFOUND="No file for this system in this version of TAMGA."
    M_PLAN="TAMGA %s will be installed with %s (file %s)."
    M_ASK="Continue? [Y/n] "
    M_ABORT="Cancelled."
    M_DOWNLOAD="Downloading %s…"
    M_SUMOK="SHA-256 checksum verified."
    M_SUMBAD="Wrong SHA-256 checksum: the file is damaged or has been modified. Nothing was installed."
    M_SUDO="Administrator rights are needed: your password may be asked."
    M_NOROOT="Cannot get administrator rights: install sudo, run this command as root, or use --appimage (no administrator rights needed)."
    M_DEPS="Installing the libraries TAMGA needs (%s)…"
    M_DONE="TAMGA %s is installed. Open it from the applications menu, or type: tamga"
    M_DONE_AI="TAMGA %s is installed in %s. Open it from the applications menu, or type: tamga"
    M_PATH="Add %s to your PATH to type « tamga » in a terminal."
    M_FAIL="The installation failed."
    M_UNINST="Uninstalling TAMGA (%s)…"
    M_UNDONE="TAMGA is uninstalled."
    M_NOTINST="TAMGA is not installed."
    M_NOAI="No AppImage for this processor (%s): use the normal installation."
    M_HELP="Usage: curl -fsSL https://raw.githubusercontent.com/$REPO/main/install.sh | bash -s -- [options]
  --yes        no questions
  --appimage   AppImage in ~/.local, no administrator rights needed
  --uninstall  uninstall TAMGA
Variable TAMGA_VERSION=0.1.10: a given version instead of the latest one."
    ;;
  esac
}

# ---------------------------------------------------------------- outils

say() { printf '%s\n' "$*"; }
sayf() { tamga_f=$1; shift; printf "$tamga_f\n" "$@"; }
die() { printf '\033[31m%s\033[0m\n' "$*" >&2; exit 1; }
step() { printf '\033[36m→\033[0m %s\n' "$*"; }

have() { command -v "$1" >/dev/null 2>&1; }

# Version a.b.c >= x.y.z ? (en sh pur : certains systèmes minimaux n'ont pas awk)
ver_ge() {
  va=$1; vb=$2
  while [ -n "$va$vb" ]; do
    x=${va%%.*}; y=${vb%%.*}
    if [ "$va" = "$x" ]; then va=""; else va=${va#*.}; fi
    if [ "$vb" = "$y" ]; then vb=""; else vb=${vb#*.}; fi
    case "$x" in "" | *[!0-9]*) x=0 ;; esac
    case "$y" in "" | *[!0-9]*) y=0 ;; esac
    if [ "$x" -gt "$y" ]; then return 0; fi
    if [ "$x" -lt "$y" ]; then return 1; fi
  done
  return 0
}

fetch() {
  if have curl; then curl -fsSL --retry 3 -o "$2" "$1"
  elif have wget; then wget -q -O "$2" "$1"
  else die "$M_NOFETCH"; fi
}

sha256_of() {
  if have sha256sum; then tamga_s=$(sha256sum "$1")
  elif have shasum; then tamga_s=$(shasum -a 256 "$1")
  elif have openssl; then tamga_s=$(openssl dgst -sha256 -r "$1")
  else die "$M_NOSUM"; fi
  printf '%s' "${tamga_s%% *}"
}

# Un clavier est-il là ? (curl | bash dans un terminal : oui ; tâche automatique : non)
tty_ok() {
  ( exec < /dev/tty > /dev/tty ) 2>/dev/null
}

# Une question, lue au clavier même quand le script arrive par un tuyau (curl | bash).
confirm() {
  if [ "$ASSUME_YES" = 1 ] || ! tty_ok; then return 0; fi
  printf '%s' "$M_ASK" > /dev/tty
  read -r tamga_a < /dev/tty || return 0
  case "$tamga_a" in [nNhH]* | "ل"*) say "$M_ABORT"; exit 1 ;; esac
  return 0
}

as_root() {
  if [ "$(id -u)" = 0 ]; then "$@"
  elif have sudo; then sudo "$@"
  elif have doas; then doas "$@"
  else die "$M_NOROOT"; fi
}

# ---------------------------------------------------------------- système

detect_system() {
  OS_ID=""; OS_LIKE=""; OS_NAME="Linux"
  if [ -r /etc/os-release ]; then
    OS_ID=$(. /etc/os-release && printf '%s' "${ID:-}")
    OS_LIKE=$(. /etc/os-release && printf '%s' "${ID_LIKE:-}")
    OS_NAME=$(. /etc/os-release && printf '%s' "${PRETTY_NAME:-${NAME:-Linux}}")
  fi
  [ "$(uname -s)" = Linux ] || die "$(sayf "$M_ARCH" "$(uname -s)")"

  # Processeur (un noyau 64 bits peut porter un système 32 bits : Raspberry Pi OS).
  CPU=$(uname -m)
  case "$CPU" in
    x86_64 | amd64) ARCH=x86_64 ;;
    aarch64 | arm64) ARCH=aarch64 ;;
    armv7* | armv8l | armhf) ARCH=armhf ;;
    *) die "$(sayf "$M_ARCH" "$CPU")" ;;
  esac
  if [ "$ARCH" = aarch64 ]; then
    if have dpkg && [ "$(dpkg --print-architecture 2>/dev/null)" = armhf ]; then ARCH=armhf
    elif [ "$(getconf LONG_BIT 2>/dev/null)" = 32 ]; then ARCH=armhf; fi
  fi
  case "$ARCH" in
    x86_64) DEB_ARCH=amd64; RPM_ARCH=x86_64; AI_ARCH=amd64 ;;
    aarch64) DEB_ARCH=arm64; RPM_ARCH=aarch64; AI_ARCH=aarch64 ;;
    armhf) DEB_ARCH=armhf; RPM_ARCH=armhfp; AI_ARCH="" ;;
  esac

  # Famille de la distribution et gestionnaire de paquets.
  FAMILY=other
  case " $OS_ID $OS_LIKE " in
    *" debian "* | *" ubuntu "*) if have apt-get; then FAMILY=deb; fi ;;
    *" fedora "* | *" rhel "* | *" centos "*) if have dnf || have yum; then FAMILY=dnf; fi ;;
    *suse*) if have zypper; then FAMILY=zypper; fi ;;
    *" arch "* | *" archlinux "*) if have pacman; then FAMILY=pacman; fi ;;
  esac
  if [ "$FAMILY" = other ]; then
    if have apt-get && have dpkg; then FAMILY=deb
    elif have dnf; then FAMILY=dnf
    elif have zypper; then FAMILY=zypper
    elif have pacman; then FAMILY=pacman; fi
  fi
}

check_glibc() {
  tamga_o=$(getconf GNU_LIBC_VERSION 2>/dev/null || true)
  g=${tamga_o#glibc }
  if [ "$g" = "$tamga_o" ]; then
    # « ldd (Ubuntu GLIBC 2.39-0ubuntu8) 2.39 » : le dernier mot de la première ligne.
    tamga_o=$(ldd --version 2>&1 || true)
    tamga_o=$(printf '%s\n' "$tamga_o" | { read -r l || true; printf '%s' "$l"; })
    g=${tamga_o##* }
    case "$g" in [0-9]*.[0-9]*) ;; *) g="" ;; esac
  fi
  if [ -z "$g" ]; then die "$M_MUSL"; fi
  ver_ge "$g" "$GLIBC_MIN" || die "$(sayf "$M_GLIBC" "$g" "$GLIBC_MIN")"
}

# ---------------------------------------------------------------- téléchargement

prepare_download() {
  WORK=$(mktemp -d 2>/dev/null || mktemp -d -t tamga)
  chmod 755 "$WORK"
  trap 'rm -rf "$WORK"' EXIT INT TERM
  if [ -n "${TAMGA_VERSION:-}" ]; then
    BASE="https://github.com/$REPO/releases/download/v${TAMGA_VERSION#v}"
  else
    BASE="https://github.com/$REPO/releases/latest/download"
  fi
  step "$M_LATEST"
  fetch "$BASE/SHA256SUMS.txt" "$WORK/SHA256SUMS.txt" 2>/dev/null || die "$(sayf "$M_NORELEASE" "$BASE")"
}

# Nom du fichier de SHA256SUMS.txt qui correspond au motif (« TAMGA_*_amd64.deb »).
pick() {
  while read -r tamga_sum tamga_name tamga_rest; do
    tamga_name=${tamga_name#\*}
    # shellcheck disable=SC2254
    case "$tamga_name" in $1) printf '%s' "$tamga_name"; return 0 ;; esac
  done < "$WORK/SHA256SUMS.txt"
  return 0
}

download() {
  FILE=$1
  [ -n "$FILE" ] || die "$M_NOTFOUND"
  step "$(sayf "$M_DOWNLOAD" "$FILE")"
  fetch "$BASE/$FILE" "$WORK/$FILE" || die "$M_FAIL"
  chmod 644 "$WORK/$FILE"
  expected=""
  while read -r tamga_sum tamga_name tamga_rest; do
    if [ "${tamga_name#\*}" = "$FILE" ]; then expected=$tamga_sum; break; fi
  done < "$WORK/SHA256SUMS.txt"
  actual=$(sha256_of "$WORK/$FILE")
  [ -n "$expected" ] && [ "$expected" = "$actual" ] || { rm -f "$WORK/$FILE"; die "$M_SUMBAD"; }
  step "$M_SUMOK"
}

# « TAMGA_0.1_amd64.deb », « TAMGA-0.1-1.x86_64.rpm », « tamga-0.1-x86_64.sh » → 0.1
version_of() {
  tamga_v=${1#TAMGA_}; tamga_v=${tamga_v#TAMGA-}; tamga_v=${tamga_v#tamga-}
  printf '%s' "${tamga_v%%[_-]*}"
}

# ---------------------------------------------------------------- installation

install_system() {
  case "$FAMILY" in
    deb) FILE=$(pick "TAMGA_*_${DEB_ARCH}.deb"); HOW="apt" ;;
    dnf) FILE=$(pick "TAMGA-*-*.${RPM_ARCH}.rpm"); if have dnf; then HOW="dnf"; else HOW="yum"; fi ;;
    zypper) FILE=$(pick "TAMGA-*-*.${RPM_ARCH}.rpm"); HOW="zypper" ;;
    *) FILE=$(pick "tamga-*-${ARCH}.sh"); HOW="sh"; if [ "$FAMILY" = pacman ]; then HOW="pacman + sh"; fi ;;
  esac
  [ -n "$FILE" ] || die "$M_NOTFOUND"
  VERSION=$(version_of "$FILE")
  sayf "$M_PLAN" "$VERSION" "$HOW" "$FILE"
  confirm
  download "$FILE"
  [ "$(id -u)" = 0 ] || say "$M_SUDO"
  P="$WORK/$FILE"
  case "$FAMILY" in
    deb)
      as_root env DEBIAN_FRONTEND=noninteractive apt-get install -y -q "$P" < /dev/null \
        || { as_root apt-get update < /dev/null && as_root env DEBIAN_FRONTEND=noninteractive apt-get install -y -q "$P" < /dev/null; } \
        || die "$M_FAIL"
      ;;
    dnf)
      if have dnf; then as_root dnf install -y "$P" < /dev/null || die "$M_FAIL"
      else as_root yum install -y "$P" < /dev/null || die "$M_FAIL"; fi
      ;;
    zypper)
      as_root zypper --non-interactive install --allow-unsigned-rpm "$P" < /dev/null \
        || as_root zypper --non-interactive --no-gpg-checks install "$P" < /dev/null \
        || die "$M_FAIL"
      ;;
    pacman)
      step "$(sayf "$M_DEPS" "webkit2gtk-4.1, gtk3")"
      as_root pacman -S --needed --noconfirm webkit2gtk-4.1 gtk3 < /dev/null || die "$M_FAIL"
      as_root sh "$P" --yes < /dev/null || die "$M_FAIL"
      ;;
    *)
      # Autre distribution : l'installateur .sh vérifie les bibliothèques et dit quoi installer.
      if [ "$ASSUME_YES" = 1 ] || ! tty_ok; then as_root sh "$P" --yes < /dev/null || die "$M_FAIL"
      else as_root sh "$P" < /dev/tty || die "$M_FAIL"; fi
      ;;
  esac
  printf '\033[32m✓\033[0m '; sayf "$M_DONE" "$VERSION"
}

# AppImage dans ~/.local : sans droits administrateur.
install_appimage() {
  [ -n "$AI_ARCH" ] || die "$(sayf "$M_NOAI" "$ARCH")"
  FILE=$(pick "TAMGA_*_${AI_ARCH}.AppImage")
  [ -n "$FILE" ] || die "$M_NOTFOUND"
  VERSION=$(version_of "$FILE")
  DATA="${XDG_DATA_HOME:-$HOME/.local/share}"
  BIN="$HOME/.local/bin"
  sayf "$M_PLAN" "$VERSION" "AppImage" "$FILE"
  confirm
  download "$FILE"
  mkdir -p "$DATA/tamga" "$BIN" "$DATA/applications" "$DATA/icons/hicolor/128x128/apps"
  mv -f "$WORK/$FILE" "$DATA/tamga/TAMGA.AppImage"
  chmod 755 "$DATA/tamga/TAMGA.AppImage"
  # Sans FUSE 2 (Ubuntu 22.04 et plus récents), l'AppImage se lance quand même en s'extrayant.
  cat > "$BIN/tamga" <<EOF
#!/bin/sh
# Lanceur de TAMGA (AppImage) — créé par install.sh
if ! { ldconfig -p 2>/dev/null || /sbin/ldconfig -p 2>/dev/null; } | grep -q 'libfuse\.so\.2'; then
  export APPIMAGE_EXTRACT_AND_RUN=1
fi
exec "$DATA/tamga/TAMGA.AppImage" "\$@"
EOF
  chmod 755 "$BIN/tamga"
  fetch "https://raw.githubusercontent.com/$REPO/main/src-tauri/icons/128x128.png" "$DATA/icons/hicolor/128x128/apps/tamga.png" 2>/dev/null || true
  cat > "$DATA/applications/tamga.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=TAMGA
Comment=Linux package converter and Windows installer maker
Exec=$BIN/tamga
Icon=tamga
Terminal=false
Categories=Utility;
EOF
  if have update-desktop-database; then update-desktop-database "$DATA/applications" >/dev/null 2>&1 || true; fi
  printf '\033[32m✓\033[0m '; sayf "$M_DONE_AI" "$VERSION" "$DATA/tamga"
  case ":$PATH:" in *":$BIN:"*) ;; *) sayf "$M_PATH" "$BIN" ;; esac
}

# ---------------------------------------------------------------- désinstallation

uninstall() {
  DATA="${XDG_DATA_HOME:-$HOME/.local/share}"
  done_any=0
  if [ -f "$DATA/tamga/TAMGA.AppImage" ]; then
    step "$(sayf "$M_UNINST" "AppImage")"
    rm -f "$DATA/tamga/TAMGA.AppImage" "$HOME/.local/bin/tamga" "$DATA/applications/tamga.desktop" "$DATA/icons/hicolor/128x128/apps/tamga.png"
    rmdir "$DATA/tamga" 2>/dev/null || true
    done_any=1
  fi
  if have dpkg && dpkg -s tamga >/dev/null 2>&1; then
    step "$(sayf "$M_UNINST" "apt")"
    as_root env DEBIAN_FRONTEND=noninteractive apt-get remove -y -q tamga < /dev/null || die "$M_FAIL"
    done_any=1
  elif have rpm && rpm -q tamga >/dev/null 2>&1; then
    if have dnf; then step "$(sayf "$M_UNINST" "dnf")"; as_root dnf remove -y tamga < /dev/null || die "$M_FAIL"
    elif have zypper; then step "$(sayf "$M_UNINST" "zypper")"; as_root zypper --non-interactive remove tamga < /dev/null || die "$M_FAIL"
    else step "$(sayf "$M_UNINST" "rpm")"; as_root rpm -e tamga < /dev/null || die "$M_FAIL"; fi
    done_any=1
  elif [ -f /var/lib/tamga/tamga.uninstall ]; then
    step "$(sayf "$M_UNINST" "sh")"
    as_root sh /var/lib/tamga/tamga.uninstall < /dev/null || die "$M_FAIL"
    done_any=1
  fi
  if [ "$done_any" = 1 ]; then printf '\033[32m✓\033[0m '; say "$M_UNDONE"; else say "$M_NOTINST"; fi
}

# ---------------------------------------------------------------- départ

main() {
  set -eu
  set_language
  ACTION=install
  ASSUME_YES=0
  for a in "$@"; do
    case "$a" in
      -y | --yes) ASSUME_YES=1 ;;
      --appimage) ACTION=appimage ;;
      --uninstall) ACTION=uninstall ;;
      -h | --help) say "$M_HELP"; exit 0 ;;
      *) say "$M_HELP"; exit 2 ;;
    esac
  done
  printf '\033[1;36m%s\033[0m\n' "$M_TITLE"
  if [ "$ACTION" = uninstall ]; then uninstall; exit 0; fi
  detect_system
  sayf "$M_SYSTEM" "$OS_NAME" "$ARCH"
  check_glibc
  prepare_download
  if [ "$ACTION" = appimage ]; then install_appimage; else install_system; fi
}

main "$@"
