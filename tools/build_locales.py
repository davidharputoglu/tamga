"""Génère src/locales/*.json. Les traductions existantes de l'utilisateur sont conservées."""
import json, os, sys
sys.path.insert(0, os.path.dirname(__file__))
from locales_fr_en import FR, EN
from locales_tr_ar import TR, AR
from locales_it_pt_es import IT, PT, ES
from locales_extra import EXTRA
ALL = {"fr": FR, "en": EN, "tr": TR, "ar": AR, "it": IT, "pt": PT, "es": ES}
# Textes ajoutés ensuite (Slackware, tar, .slp, Solaris, installation) : ils complètent
# ou remplacent les textes de base.
for code, extra in EXTRA.items():
    ALL[code] = {**ALL[code], **extra}
FR = ALL["fr"]
EN = ALL["en"]
keys = list(FR.keys())
out_dir = sys.argv[1]
existing_dir = sys.argv[2] if len(sys.argv) > 2 else None
ok = True
for code, d in ALL.items():
    missing = [k for k in keys if k not in d]
    extra = [k for k in d if k not in FR]
    if missing or extra:
        ok = False
        print(code, "missing:", missing, "extra:", extra)
    merged = {k: d.get(k, EN.get(k)) for k in keys}
    if existing_dir:
        p = os.path.join(existing_dir, code + ".json")
        if os.path.exists(p):
            old = json.load(open(p, encoding="utf-8"))
            for k, v in old.items():
                merged[k] = v  # garder la traduction de l'utilisateur
    with open(os.path.join(out_dir, code + ".json"), "w", encoding="utf-8") as f:
        json.dump(merged, f, ensure_ascii=False, indent=2)
        f.write("\n")
print("OK" if ok else "INCOMPLET", len(keys), "clés")

# Textes des avertissements et des erreurs (« warn.… », « err.… ») pour le mode texte :
# core/src/messages.rs, dans les 7 langues (le mode texte choisit celle du terminal).
CLI_LANGS = ["en", "fr", "tr", "ar", "it", "pt", "es"]
msg_keys = sorted(k for k in keys if k.startswith(("warn.", "err.", "winconv.")))
def _rs(v):
    return '"' + v.replace("\\", "\\\\").replace('"', '\\"') + '"'
rs = ["//! Textes des avertissements et des erreurs pour le mode texte, dans 7 langues.",
      "//! Fichier créé par tools/build_locales.py à partir des traductions de l'interface :",
      "//! modifiez les traductions, pas ce fichier.", "",
      "/// Langues, dans l'ordre des colonnes.",
      "pub const LANGS: [&str; 7] = [" + ", ".join(_rs(c) for c in CLI_LANGS) + "];", "",
      "/// (clé, textes), triés par clé.",
      "pub const TEXTS: &[(&str, [&str; 7])] = &["]
for k in msg_keys:
    rs.append("    (" + _rs(k) + ", [" + ", ".join(_rs({**EN, **ALL[c]}.get(k, EN.get(k, ""))) for c in CLI_LANGS) + "]),")
rs += ["];", "",
       "/// Texte d'une clé dans une langue (« fr », « tr_TR.UTF-8 »…), sinon en anglais.",
       "pub fn text(key: &str, lang: &str) -> Option<&'static str> {",
       "    let i = TEXTS.binary_search_by(|(k, _)| k.cmp(&key)).ok()?;",
       "    let l = LANGS.iter().position(|c| lang.starts_with(c)).unwrap_or(0);",
       "    Some(TEXTS[i].1[l])",
       "}", ""]
core = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "core", "src", "messages.rs")
with open(core, "w", encoding="utf-8") as f:
    f.write("\n".join(rs))
print("core/src/messages.rs :", len(msg_keys), "messages")

