//! Textes du programme d'installation, dans les 7 langues de TAMGA.
//! Installer texts in TAMGA's 7 languages (fr, en, tr, es, it, pt, ar).

/// Ordre des colonnes : fr, en, tr, es, it, pt, ar.
fn col(lang: &str) -> usize {
    match lang {
        "fr" => 0,
        "tr" => 2,
        "es" => 3,
        "it" => 4,
        "pt" => 5,
        "ar" => 6,
        _ => 1,
    }
}

/// Nom de chaque langue, dans cette langue (liste de choix).
pub fn native_name(lang: &str) -> &'static str {
    match lang {
        "fr" => "Français",
        "en" => "English",
        "tr" => "Türkçe",
        "es" => "Español",
        "it" => "Italiano",
        "pt" => "Português",
        "ar" => "العربية",
        _ => "English",
    }
}

/// Langue de Windows (code à deux lettres) d'après l'identifiant de langue.
pub fn from_langid(id: u16) -> &'static str {
    match id & 0x3ff {
        0x0c => "fr",
        0x09 => "en",
        0x1f => "tr",
        0x0a => "es",
        0x10 => "it",
        0x16 => "pt",
        0x01 => "ar",
        _ => "en",
    }
}

/// Texte avec ses paramètres : {name}, {version}, {size}, {error}, {file}, {exts}.
pub fn t(lang: &str, key: &str, params: &[(&str, &str)]) -> String {
    let mut s = raw(key)[col(lang)].to_string();
    for (k, v) in params {
        s = s.replace(&format!("{{{k}}}"), v);
    }
    s
}

fn raw(key: &str) -> [&'static str; 7] {
    match key {
        "lang_title" => ["Langue de l'installation", "Setup language", "Kurulum dili", "Idioma de la instalación", "Lingua dell'installazione", "Idioma da instalação", "لغة التثبيت"],
        "lang_prompt" => ["Choisissez la langue de l'installation :", "Choose the setup language:", "Kurulum dilini seçin:", "Elija el idioma de la instalación:", "Scegli la lingua dell'installazione:", "Escolha o idioma da instalação:", "اختر لغة التثبيت:"],
        "ok" => ["OK", "OK", "Tamam", "Aceptar", "OK", "OK", "موافق"],
        "cancel" => ["Annuler", "Cancel", "İptal", "Cancelar", "Annulla", "Cancelar", "إلغاء"],
        "back" => ["< Précédent", "< Back", "< Geri", "< Atrás", "< Indietro", "< Voltar", "< السابق"],
        "next" => ["Suivant >", "Next >", "İleri >", "Siguiente >", "Avanti >", "Avançar >", "التالي >"],
        "install" => ["Installer", "Install", "Kur", "Instalar", "Installa", "Instalar", "تثبيت"],
        "finish" => ["Terminer", "Finish", "Bitir", "Finalizar", "Fine", "Concluir", "إنهاء"],
        "browse" => ["Parcourir…", "Browse…", "Gözat…", "Examinar…", "Sfoglia…", "Procurar…", "استعراض…"],
        "welcome_h" => ["Installation de {name}", "{name} setup", "{name} kurulumu", "Instalación de {name}", "Installazione di {name}", "Instalação do {name}", "تثبيت {name}"],
        "welcome_sub" => ["Version {version}", "Version {version}", "Sürüm {version}", "Versión {version}", "Versione {version}", "Versão {version}", "الإصدار {version}"],
        "welcome_text" => [
            "Cet assistant va installer {name} {version} sur votre ordinateur.\n\nIl est conseillé de fermer les autres programmes avant de continuer.\n\nCliquez sur « Suivant » pour continuer.",
            "This assistant will install {name} {version} on your computer.\n\nIt is recommended to close other programs before continuing.\n\nClick “Next” to continue.",
            "Bu yardımcı {name} {version} programını bilgisayarınıza kuracak.\n\nDevam etmeden önce diğer programları kapatmanız önerilir.\n\nDevam etmek için «İleri»ye tıklayın.",
            "Este asistente instalará {name} {version} en su ordenador.\n\nSe recomienda cerrar los demás programas antes de continuar.\n\nHaga clic en «Siguiente» para continuar.",
            "Questo assistente installerà {name} {version} sul tuo computer.\n\nTi consigliamo di chiudere gli altri programmi prima di continuare.\n\nFai clic su «Avanti» per continuare.",
            "Este assistente vai instalar o {name} {version} no seu computador.\n\nRecomenda-se fechar os outros programas antes de continuar.\n\nClique em «Avançar» para continuar.",
            "سيقوم هذا المساعد بتثبيت {name} {version} على حاسوبك.\n\nيُنصح بإغلاق البرامج الأخرى قبل المتابعة.\n\nانقر «التالي» للمتابعة.",
        ],
        "license_h" => ["Licence", "License", "Lisans", "Licencia", "Licenza", "Licença", "الترخيص"],
        "license_sub" => ["Lisez les conditions d'utilisation de {name}.", "Read the terms of use of {name}.", "{name} kullanım koşullarını okuyun.", "Lea las condiciones de uso de {name}.", "Leggi le condizioni d'uso di {name}.", "Leia os termos de uso do {name}.", "اقرأ شروط استخدام {name}."],
        "license_accept" => ["J'accepte les conditions", "I accept the terms", "Koşulları kabul ediyorum", "Acepto las condiciones", "Accetto le condizioni", "Aceito os termos", "أوافق على الشروط"],
        "license_refuse" => ["Je n'accepte pas", "I do not accept", "Kabul etmiyorum", "No acepto", "Non accetto", "Não aceito", "لا أوافق"],
        "type_h" => ["Type d'installation", "Setup type", "Kurulum türü", "Tipo de instalación", "Tipo di installazione", "Tipo de instalação", "نوع التثبيت"],
        "type_sub" => ["Choisissez comment installer {name}.", "Choose how to install {name}.", "{name} nasıl kurulacak, seçin.", "Elija cómo instalar {name}.", "Scegli come installare {name}.", "Escolha como instalar o {name}.", "اختر طريقة تثبيت {name}."],
        "type_standard" => ["Installation standard (recommandée)", "Standard installation (recommended)", "Standart kurulum (önerilen)", "Instalación estándar (recomendada)", "Installazione standard (consigliata)", "Instalação padrão (recomendada)", "تثبيت قياسي (موصى به)"],
        "type_standard_desc" => [
            "Installe {name} pour vous, avec les réglages habituels : raccourcis sur le Bureau et dans le menu Démarrer.",
            "Installs {name} for you, with the usual settings: shortcuts on the desktop and in the Start menu.",
            "{name} programını sizin için olağan ayarlarla kurar: Masaüstünde ve Başlat menüsünde kısayollar.",
            "Instala {name} para usted, con los ajustes habituales: accesos directos en el escritorio y en el menú Inicio.",
            "Installa {name} per te, con le impostazioni abituali: collegamenti sul desktop e nel menu Start.",
            "Instala o {name} para você, com as configurações habituais: atalhos na área de trabalho e no menu Iniciar.",
            "يثبّت {name} لك بالإعدادات المعتادة: اختصارات على سطح المكتب وفي قائمة ابدأ.",
        ],
        "type_custom" => ["Installation personnalisée", "Custom installation", "Özel kurulum", "Instalación personalizada", "Installazione personalizzata", "Instalação personalizada", "تثبيت مخصّص"],
        "type_custom_desc" => [
            "Choisissez le dossier, les éléments à installer et les raccourcis.",
            "Choose the folder, the parts to install and the shortcuts.",
            "Klasörü, kurulacak öğeleri ve kısayolları seçin.",
            "Elija la carpeta, los elementos que instalar y los accesos directos.",
            "Scegli la cartella, gli elementi da installare e i collegamenti.",
            "Escolha a pasta, os itens a instalar e os atalhos.",
            "اختر المجلد والعناصر المطلوب تثبيتها والاختصارات.",
        ],
        "custom_h" => ["Installation personnalisée", "Custom installation", "Özel kurulum", "Instalación personalizada", "Installazione personalizzata", "Instalação personalizada", "تثبيت مخصّص"],
        "custom_sub" => ["Choisissez où et comment installer {name}.", "Choose where and how to install {name}.", "{name} nereye ve nasıl kurulacak, seçin.", "Elija dónde y cómo instalar {name}.", "Scegli dove e come installare {name}.", "Escolha onde e como instalar o {name}.", "اختر أين وكيف يُثبَّت {name}."],
        "folder" => ["Dossier d'installation :", "Installation folder:", "Kurulum klasörü:", "Carpeta de instalación:", "Cartella di installazione:", "Pasta de instalação:", "مجلد التثبيت:"],
        "for_me" => ["Pour moi seulement", "Just for me", "Yalnızca benim için", "Solo para mí", "Solo per me", "Somente para mim", "لي فقط"],
        "for_all" => ["Pour tous les utilisateurs (droits d'administrateur)", "For all users (administrator rights)", "Tüm kullanıcılar için (yönetici hakları)", "Para todos los usuarios (derechos de administrador)", "Per tutti gli utenti (diritti di amministratore)", "Para todos os usuários (direitos de administrador)", "لجميع المستخدمين (صلاحيات المسؤول)"],
        "components" => ["Éléments à installer :", "Parts to install:", "Kurulacak öğeler:", "Elementos que instalar:", "Elementi da installare:", "Itens a instalar:", "العناصر المطلوب تثبيتها:"],
        "desktop" => ["Créer un raccourci sur le Bureau", "Create a desktop shortcut", "Masaüstünde kısayol oluştur", "Crear un acceso directo en el escritorio", "Crea un collegamento sul desktop", "Criar um atalho na área de trabalho", "إنشاء اختصار على سطح المكتب"],
        "startmenu" => ["Ajouter au menu Démarrer", "Add to the Start menu", "Başlat menüsüne ekle", "Añadir al menú Inicio", "Aggiungi al menu Start", "Adicionar ao menu Iniciar", "إضافة إلى قائمة ابدأ"],
        "assoc" => ["Ouvrir les fichiers {exts} avec {name}", "Open {exts} files with {name}", "{exts} dosyalarını {name} ile aç", "Abrir los archivos {exts} con {name}", "Apri i file {exts} con {name}", "Abrir os arquivos {exts} com o {name}", "فتح ملفات {exts} باستخدام {name}"],
        "space" => ["Espace nécessaire : {size}", "Space required: {size}", "Gereken alan: {size}", "Espacio necesario: {size}", "Spazio necessario: {size}", "Espaço necessário: {size}", "المساحة المطلوبة: {size}"],
        "progress_h" => ["Installation en cours", "Installing", "Kuruluyor", "Instalando", "Installazione in corso", "Instalando", "جارٍ التثبيت"],
        "progress_sub" => ["Veuillez patienter pendant l'installation de {name}.", "Please wait while {name} is being installed.", "{name} kurulurken lütfen bekleyin.", "Espere mientras se instala {name}.", "Attendi mentre {name} viene installato.", "Aguarde enquanto o {name} é instalado.", "يرجى الانتظار أثناء تثبيت {name}."],
        "progress_copy" => ["Copie : {file}", "Copying: {file}", "Kopyalanıyor: {file}", "Copiando: {file}", "Copia: {file}", "Copiando: {file}", "نسخ: {file}"],
        "progress_shortcuts" => ["Création des raccourcis…", "Creating shortcuts…", "Kısayollar oluşturuluyor…", "Creando accesos directos…", "Creazione dei collegamenti…", "Criando atalhos…", "جارٍ إنشاء الاختصارات…"],
        "progress_registry" => ["Enregistrement dans Windows…", "Registering with Windows…", "Windows'a kaydediliyor…", "Registrando en Windows…", "Registrazione in Windows…", "Registrando no Windows…", "جارٍ التسجيل في ويندوز…"],
        "finish_h" => ["Installation terminée", "Setup complete", "Kurulum tamamlandı", "Instalación completada", "Installazione completata", "Instalação concluída", "اكتمل التثبيت"],
        "finish_sub" => ["{name} est prêt.", "{name} is ready.", "{name} hazır.", "{name} está listo.", "{name} è pronto.", "O {name} está pronto.", "{name} جاهز."],
        "finish_text" => [
            "{name} a été installé sur votre ordinateur.\n\nVous pouvez le lancer depuis le menu Démarrer ou le Bureau. Pour le désinstaller : Paramètres de Windows > Applications.",
            "{name} has been installed on your computer.\n\nYou can start it from the Start menu or the desktop. To uninstall it: Windows Settings > Apps.",
            "{name} bilgisayarınıza kuruldu.\n\nBaşlat menüsünden veya Masaüstünden başlatabilirsiniz. Kaldırmak için: Windows Ayarları > Uygulamalar.",
            "{name} se ha instalado en su ordenador.\n\nPuede iniciarlo desde el menú Inicio o el escritorio. Para desinstalarlo: Configuración de Windows > Aplicaciones.",
            "{name} è stato installato sul tuo computer.\n\nPuoi avviarlo dal menu Start o dal desktop. Per disinstallarlo: Impostazioni di Windows > App.",
            "O {name} foi instalado no seu computador.\n\nVocê pode iniciá-lo pelo menu Iniciar ou pela área de trabalho. Para desinstalá-lo: Configurações do Windows > Aplicativos.",
            "تم تثبيت {name} على حاسوبك.\n\nيمكنك تشغيله من قائمة ابدأ أو من سطح المكتب. لإزالته: إعدادات ويندوز > التطبيقات.",
        ],
        "finish_launch" => ["Lancer {name} maintenant", "Start {name} now", "{name} programını şimdi başlat", "Iniciar {name} ahora", "Avvia {name} ora", "Iniciar o {name} agora", "تشغيل {name} الآن"],
        "cancel_confirm" => ["Voulez-vous vraiment arrêter l'installation de {name} ?", "Do you really want to stop the installation of {name}?", "{name} kurulumunu gerçekten durdurmak istiyor musunuz?", "¿Seguro que quiere detener la instalación de {name}?", "Vuoi davvero interrompere l'installazione di {name}?", "Deseja mesmo interromper a instalação do {name}?", "هل تريد حقاً إيقاف تثبيت {name}؟"],
        "error_title" => ["Erreur", "Error", "Hata", "Error", "Errore", "Erro", "خطأ"],
        "error_install" => ["L'installation a échoué :\n\n{error}", "The installation failed:\n\n{error}", "Kurulum başarısız oldu:\n\n{error}", "La instalación ha fallado:\n\n{error}", "L'installazione non è riuscita:\n\n{error}", "A instalação falhou:\n\n{error}", "فشل التثبيت:\n\n{error}"],
        "error_damaged" => [
            "Ce fichier est abîmé ou incomplet. Téléchargez-le à nouveau.",
            "This file is damaged or incomplete. Please download it again.",
            "Bu dosya bozuk veya eksik. Lütfen yeniden indirin.",
            "Este archivo está dañado o incompleto. Descárguelo de nuevo.",
            "Questo file è danneggiato o incompleto. Scaricalo di nuovo.",
            "Este arquivo está danificado ou incompleto. Baixe-o novamente.",
            "هذا الملف تالف أو غير مكتمل. يرجى تنزيله مرة أخرى.",
        ],
        "error_folder" => ["Choisissez un dossier d'installation.", "Choose an installation folder.", "Bir kurulum klasörü seçin.", "Elija una carpeta de instalación.", "Scegli una cartella di installazione.", "Escolha uma pasta de instalação.", "اختر مجلد التثبيت."],
        "uninstall_title" => ["Désinstallation de {name}", "Uninstall {name}", "{name} kaldırma", "Desinstalar {name}", "Disinstallazione di {name}", "Desinstalar o {name}", "إزالة {name}"],
        "uninstall_confirm" => ["Voulez-vous désinstaller {name} et tous ses éléments ?", "Do you want to uninstall {name} and all its parts?", "{name} ve tüm öğeleri kaldırılsın mı?", "¿Quiere desinstalar {name} y todos sus elementos?", "Vuoi disinstallare {name} e tutti i suoi elementi?", "Deseja desinstalar o {name} e todos os seus itens?", "هل تريد إزالة {name} وكل عناصره؟"],
        "uninstall_done" => ["{name} a été désinstallé.", "{name} has been uninstalled.", "{name} kaldırıldı.", "{name} se ha desinstalado.", "{name} è stato disinstallato.", "O {name} foi desinstalado.", "تمت إزالة {name}."],
        "uninstall_partial" => [
            "{name} a été désinstallé, mais certains fichiers n'ont pas pu être supprimés (programme encore ouvert ?) :\n\n{error}",
            "{name} has been uninstalled, but some files could not be deleted (program still open?):\n\n{error}",
            "{name} kaldırıldı, ancak bazı dosyalar silinemedi (program hâlâ açık mı?):\n\n{error}",
            "{name} se ha desinstalado, pero algunos archivos no se han podido borrar (¿programa todavía abierto?):\n\n{error}",
            "{name} è stato disinstallato, ma alcuni file non sono stati eliminati (programma ancora aperto?):\n\n{error}",
            "O {name} foi desinstalado, mas alguns arquivos não puderam ser apagados (programa ainda aberto?):\n\n{error}",
            "تمت إزالة {name}، لكن تعذّر حذف بعض الملفات (هل البرنامج ما زال مفتوحاً؟):\n\n{error}",
        ],
        "portable_error" => ["Impossible de lancer {name} :\n\n{error}", "Cannot start {name}:\n\n{error}", "{name} başlatılamıyor:\n\n{error}", "No se puede iniciar {name}:\n\n{error}", "Impossibile avviare {name}:\n\n{error}", "Não é possível iniciar o {name}:\n\n{error}", "تعذّر تشغيل {name}:\n\n{error}"],
        "portable_preparing" => ["Préparation de {name}…", "Preparing {name}…", "{name} hazırlanıyor…", "Preparando {name}…", "Preparazione di {name}…", "Preparando o {name}…", "جارٍ تحضير {name}…"],
        "port_prompt" => ["Programmes portables de cette clé :", "Portable programs on this drive:", "Bu sürücüdeki taşınabilir programlar:", "Programas portátiles de esta memoria:", "Programmi portatili di questa chiavetta:", "Programas portáteis desta pen:", "البرامج المحمولة على هذا القرص:"],
        "port_launch" => ["Lancer", "Start", "Başlat", "Iniciar", "Avvia", "Iniciar", "تشغيل"],
        "port_close" => ["Fermer", "Close", "Kapat", "Cerrar", "Chiudi", "Fechar", "إغلاق"],
        "port_none" => [
            "Aucun programme portable ici : TAMGA les range dans le dossier « {port} » à côté de ce menu.",
            "No portable program here: TAMGA puts them in the “{port}” folder next to this menu.",
            "Burada taşınabilir program yok: TAMGA onları bu menünün yanındaki « {port} » klasörüne koyar.",
            "No hay programas portátiles aquí: TAMGA los pone en la carpeta « {port} », junto a este menú.",
            "Nessun programma portatile qui: TAMGA li mette nella cartella « {port} », accanto a questo menu.",
            "Nenhum programa portátil aqui: o TAMGA coloca-os na pasta « {port} », ao lado deste menu.",
            "لا توجد برامج محمولة هنا: يضعها TAMGA في المجلد «{port}» بجانب هذه القائمة.",
        ],
        "port_unknown" => ["Programme introuvable sur cette clé : {name}", "Program not found on this drive: {name}", "Bu sürücüde program bulunamadı: {name}", "Programa no encontrado en esta memoria: {name}", "Programma non trovato su questa chiavetta: {name}", "Programa não encontrado nesta pen: {name}", "البرنامج غير موجود على هذا القرص: {name}"],
        "port_busy" => ["{name} est déjà lancé depuis cette clé.", "{name} is already running from this drive.", "{name} bu sürücüden zaten çalışıyor.", "{name} ya se está ejecutando desde esta memoria.", "{name} è già avviato da questa chiavetta.", "O {name} já está a ser executado a partir desta pen.", "{name} يعمل بالفعل من هذا القرص."],
        "port_save_error" => [
            "{name} est fermé, mais ses réglages n'ont pas pu être rangés sur la clé :\n\n{error}\n\nTamgaPort réessaiera au prochain lancement : ne supprimez rien.",
            "{name} is closed, but its settings could not be put back on the drive:\n\n{error}\n\nTamgaPort will try again at the next start: do not delete anything.",
            "{name} kapandı, ancak ayarları sürücüye geri konamadı:\n\n{error}\n\nTamgaPort bir sonraki başlatmada yeniden deneyecek: hiçbir şeyi silmeyin.",
            "{name} se ha cerrado, pero sus ajustes no se han podido guardar en la memoria:\n\n{error}\n\nTamgaPort lo volverá a intentar en el próximo inicio: no borre nada.",
            "{name} è chiuso, ma le sue impostazioni non sono state rimesse sulla chiavetta:\n\n{error}\n\nTamgaPort riproverà al prossimo avvio: non cancellate nulla.",
            "O {name} foi fechado, mas as suas definições não puderam ser guardadas na pen:\n\n{error}\n\nO TamgaPort tentará de novo no próximo arranque: não apague nada.",
            "أُغلق {name}، لكن تعذّر إعادة إعداداته إلى القرص:\n\n{error}\n\nسيحاول TamgaPort مجددًا عند التشغيل التالي: لا تحذف شيئًا.",
        ],
        _ => ["?", "?", "?", "?", "?", "?", "?"],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texts() {
        assert_eq!(t("fr", "welcome_h", &[("name", "Bonjour")]), "Installation de Bonjour");
        assert_eq!(t("xx", "ok", &[]), "OK");
        assert_eq!(from_langid(0x040c), "fr");
        assert_eq!(from_langid(0x0c0c), "fr");
        assert_eq!(from_langid(0x041f), "tr");
    }
}
