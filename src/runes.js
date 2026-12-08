// TAMGA — écriture en runes turciques (alphabet des inscriptions de l'Orkhon, U+10C00–U+10C48)
// Old Turkic (Orkhon) transliteration of words typed in Latin letters.
//
// Mêmes règles que le jeu Akbuzat (core/rune_script.gd), pour que chaque mot s'écrive avec les
// mêmes runes dans les deux programmes :
// - chaque voyelle est écrite : a/e → 𐰀, ı/i → 𐰃, o/u → 𐰆, ö/ü → 𐰇 ;
// - beaucoup de consonnes ont deux formes, l'une pour les voyelles « dures » (a, ı, o, u), l'autre
//   pour les « douces » (e, i, ö, ü) : la forme suit la voyelle la plus proche (la suivante,
//   sinon la précédente) ;
// - le K a cinq formes selon cette voyelle : aq, ıq, oq/uq, ek/ik, ök/ük ;
// - groupes écrits d'une seule rune : nt, lt, nç, ng, ny ;
// - sons absents de l'alphabet : h, q → K ; v, f, w → B ; c, j → Ç ; x → K + S.
// Les runes s'écrivent de droite à gauche (le navigateur s'en charge).

// Mots par défaut : ceux du jeu Akbuzat (core/settings.gd, DEFAULT_RUNE_WORDS).
const RUNE_DEFAULT_WORDS = ["TÜRK", "ALLAH", "TÜRKİYE", "MOHAMED S.A.V.", "İSLAM"];
const RUNE_DEFAULT = RUNE_DEFAULT_WORDS.join(", ");

// Mots du vieux turc proposés dans « Vos mots en runes » (sens traduits : runes.w.<id>).
const RUNE_SUGGESTED = [
  { id: "tamga", latin: "tamga" }, { id: "turuk", latin: "türük" }, { id: "tengri", latin: "tengri" },
  { id: "kok", latin: "kök" }, { id: "otuken", latin: "ötüken" }, { id: "bengu", latin: "bengü" },
  { id: "budun", latin: "budun" }, { id: "kagan", latin: "kağan" }, { id: "bilge", latin: "bilge" },
  { id: "umay", latin: "Umay" }, { id: "kut", latin: "kut" }, { id: "yol", latin: "yol" },
  { id: "kun", latin: "kün" }, { id: "ay", latin: "ay" }, { id: "yer", latin: "yer" }, { id: "boru", latin: "börü" }
];

const RUNE_VOWELS_BACK = "aıou";
const RUNE_VOWELS_FRONT = "eiöü";
const RUNE_A = "\u{10C00}", RUNE_I = "\u{10C03}", RUNE_O = "\u{10C06}", RUNE_OE = "\u{10C07}";
// Consonne → [forme dure, forme douce].
const RUNE_PAIRS = {
  b: ["\u{10C09}", "\u{10C0B}"], v: ["\u{10C09}", "\u{10C0B}"], f: ["\u{10C09}", "\u{10C0B}"], w: ["\u{10C09}", "\u{10C0B}"],
  g: ["\u{10C0D}", "\u{10C0F}"], "ğ": ["\u{10C0D}", "\u{10C0F}"],
  d: ["\u{10C11}", "\u{10C13}"],
  y: ["\u{10C16}", "\u{10C18}"],
  l: ["\u{10C1E}", "\u{10C20}"],
  n: ["\u{10C23}", "\u{10C24}"],
  r: ["\u{10C3A}", "\u{10C3C}"],
  s: ["\u{10C3D}", "\u{10C3E}"],
  "ş": ["\u{10C3F}", "\u{10C41}"],
  t: ["\u{10C43}", "\u{10C45}"]
};
const RUNE_SINGLES = { m: "\u{10C22}", p: "\u{10C2F}", "ç": "\u{10C32}", c: "\u{10C32}", j: "\u{10C32}", z: "\u{10C14}" };
const RUNE_CLUSTERS = { nt: "\u{10C26}", lt: "\u{10C21}", "nç": "\u{10C28}", ng: "\u{10C2D}", ny: "\u{10C2A}" };
// Majuscules turques et lettres à accent circonflexe (comme dans Akbuzat).
const RUNE_CASE = { "İ": "i", "I": "i", "Ö": "ö", "Ü": "ü", "Ç": "ç", "Ş": "ş", "Ğ": "ğ", "Â": "a", "â": "a", "Î": "i", "î": "i", "Û": "u", "û": "u" };
// En plus d'Akbuzat : lettres accentuées d'autres langues, ramenées à la voyelle la plus proche
// (sans cela elles couperaient le mot en deux).
const RUNE_ACCENTS = {
  "é": "e", "è": "e", "ê": "e", "ë": "e", "ə": "e", "ä": "e", "æ": "e",
  "à": "a", "á": "a", "ã": "a", "å": "a",
  "í": "i", "ì": "i", "ï": "i",
  "ó": "o", "ò": "o", "ô": "o", "õ": "o", "œ": "ö", "ø": "ö",
  "ú": "u", "ù": "u", "ÿ": "y", "ý": "y", "ñ": "n"
};

const has = (o, k) => Object.prototype.hasOwnProperty.call(o, k);

function isRune(ch) {
  const c = ch.codePointAt(0);
  return c >= 0x10C00 && c <= 0x10C48;
}

/** Le texte contient déjà des runes : on le garde tel quel. */
function hasRunes(text) {
  return Array.from(String(text)).some(ch => { const c = ch.codePointAt(0); return c >= 0x10C00 && c <= 0x10C4F; });
}

/** Minuscules à la turque : I et İ deviennent i (on écrit souvent « ISLAM » pour « İslam »). */
function runeNormalize(text) {
  let out = "";
  for (const ch of String(text)) {
    let c = has(RUNE_CASE, ch) ? RUNE_CASE[ch] : ch.toLowerCase();
    if (has(RUNE_ACCENTS, c)) c = RUNE_ACCENTS[c];
    out += c;
  }
  return out;
}

function runeIsVowel(ch) { return RUNE_VOWELS_BACK.includes(ch) || RUNE_VOWELS_FRONT.includes(ch); }
function runeIsK(ch) { return ch === "k" || ch === "q" || ch === "h" || ch === "x"; }
function runeIsLetter(ch) { return runeIsVowel(ch) || has(RUNE_PAIRS, ch) || has(RUNE_SINGLES, ch) || runeIsK(ch); }

/** Voyelle qui décide de la forme d'une consonne : la suivante, sinon la précédente. */
function runeVowelNear(w, j) {
  for (let i = j + 1; i < w.length; i++) if (runeIsVowel(w[i])) return w[i];
  for (let i = j - 1; i >= 0; i--) if (runeIsVowel(w[i])) return w[i];
  return "a";
}

/** Le K a cinq formes selon la voyelle : aq, ıq, oq/uq (dures), ek/ik, ök/ük (douces). */
function runeKForm(v) {
  if (v === "a") return "\u{10C34}";
  if (v === "ı") return "\u{10C36}";
  if (v === "o" || v === "u") return "\u{10C38}";
  if (v === "ö" || v === "ü") return "\u{10C1C}";
  return "\u{10C1A}";
}

/** Un mot (lettres seulement, déjà normalisé) en runes. */
function runeWord(word) {
  const w = Array.from(word);
  let out = "";
  let j = 0;
  while (j < w.length) {
    const ch = w[j];
    const pair = j + 1 < w.length ? ch + w[j + 1] : "";
    if (pair && has(RUNE_CLUSTERS, pair)) { out += RUNE_CLUSTERS[pair]; j += 2; continue; }
    if (runeIsVowel(ch)) {
      if (ch === "a" || ch === "e") out += RUNE_A;
      else if (ch === "ı" || ch === "i") out += RUNE_I;
      else if (ch === "o" || ch === "u") out += RUNE_O;
      else out += RUNE_OE;
    } else if (has(RUNE_PAIRS, ch)) {
      const front = RUNE_VOWELS_FRONT.includes(runeVowelNear(w, j));
      out += RUNE_PAIRS[ch][front ? 1 : 0];
    } else if (has(RUNE_SINGLES, ch)) {
      out += RUNE_SINGLES[ch];
    } else if (runeIsK(ch)) {
      const v = runeVowelNear(w, j);
      out += runeKForm(v);
      if (ch === "x") out += RUNE_PAIRS.s[RUNE_VOWELS_FRONT.includes(v) ? 1 : 0];
    }
    j++;
  }
  return out;
}

/** Écrit un texte en runes (mots séparés par une espace), comme RuneScript.transliterate d'Akbuzat. */
function wordToRunes(text) {
  if (hasRunes(text)) return String(text);
  const t = runeNormalize(text).replace(/[.'’]/g, "");
  const words = [];
  let current = "";
  for (const ch of t) {
    if (runeIsLetter(ch)) current += ch;
    else if (current) { words.push(current); current = ""; }
  }
  if (current) words.push(current);
  return words.map(runeWord).join(" ");
}

/** Liste des mots saisis (séparés par des virgules, points-virgules ou retours à la ligne). */
function parseRuneWords(text) {
  return String(text || "")
    .split(/[,;\n]+/)
    .map(w => w.trim().replace(/\s+/g, " "))
    .filter(Boolean)
    .map(latin => ({ latin, runes: wordToRunes(latin) }))
    .filter(w => w.runes);
}

/** Nombre de runes (sans les séparateurs). */
function runeCount(words) {
  return words.reduce((n, w) => n + Array.from(w.runes).filter(isRune).length, 0);
}

// Mots choisis : gardés dans les paramètres de TAMGA (fichier settings.json, voir i18n.js).
// Chaque mot dit où il apparaît : `ring` (l'anneau autour du sceau), `rain` (la pluie de runes), ou les deux.
function runeDefaults() {
  return RUNE_DEFAULT_WORDS.map(latin => ({ latin, ring: true, rain: true }));
}

function cleanRuneList(v) {
  if (!Array.isArray(v)) return [];
  return v
    .filter(x => x && typeof x.latin === "string" && x.latin.trim() && wordToRunes(x.latin))
    .map(x => {
      const ring = x.ring !== false, rain = x.rain !== false;
      // Un mot va au moins quelque part.
      return { latin: x.latin.trim(), ring: ring || !rain, rain };
    });
}

function loadRuneList() {
  try {
    const list = cleanRuneList(JSON.parse(storageGet("tamga-rune-words") || "null"));
    if (list.length) return list;
  } catch (e) { /* réglage abîmé : mots par défaut */ }
  // Ancien format (TAMGA 0.1) : « mot, mot » ; chaque mot allait dans l'anneau et dans la pluie.
  const old = storageGet("tamga-runes");
  if (old && parseRuneWords(old).length) return parseRuneWords(old).map(w => ({ latin: w.latin, ring: true, rain: true }));
  return runeDefaults();
}

function sameRuneList(a, b) {
  return JSON.stringify(cleanRuneList(a)) === JSON.stringify(cleanRuneList(b));
}

function saveRuneList(list) {
  storageRemove("tamga-runes");
  if (sameRuneList(list, runeDefaults())) storageRemove("tamga-rune-words");
  else storageSet("tamga-rune-words", JSON.stringify(cleanRuneList(list)));
}

/** Mots avec leurs runes : [{ latin, runes, ring, rain }]. */
function runeEntries(list) {
  return cleanRuneList(list).map(x => ({ latin: x.latin, runes: wordToRunes(x.latin), ring: x.ring, rain: x.rain }));
}

if (typeof module !== "undefined") module.exports = { wordToRunes, parseRuneWords, runeCount, runeNormalize, RUNE_SUGGESTED, RUNE_DEFAULT, runeDefaults, cleanRuneList, runeEntries };
