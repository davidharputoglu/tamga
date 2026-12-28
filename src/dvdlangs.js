/* TAMGA — langues et sous-titres du DVD vidéo : toutes les pistes de son des vidéos (français, anglais…),
 * les sous-titres (ceux des vidéos, les fichiers .srt / .ass posés à côté, ou ajoutés ici), et ce qui part
 * dans le plan du DVD. La page « Langues » du menu se fait dans dvdmenu.js. */
"use strict";

const DVD_LANG_CODES = ["fr", "en", "tr", "ar", "de", "es", "it", "pt", "nl", "ru", "ja", "zh", "ko", "pl", "el", "sv", "da", "no", "fi", "he", "hi", "fa", "ku", "az", "ro", "hu", "cs", "uk", "bg", "sr", "hr", "bs", "sq", "hy", "ka", "vi", "th", "id", "ca", "eu", "br", "co", "la"];
const DVD_SUB_EXT = ["srt", "ass", "ssa", "vtt"];

const dvdLangs = {
  audio: [], // langue choisie pour chaque piste de son (vide : celle des vidéos)
  subs: [], // langue choisie pour chaque piste de sous-titres
  on: false,
  size: "",
  color: "",
};

/** Nom d'une langue, dans la langue de l'écran (« Français », « English »…). */
function langName(code) {
  if (!code) return t("dvdl.unknown");
  try {
    const n = new Intl.DisplayNames([currentLang], { type: "language" }).of(code);
    if (n && n !== code) return n.charAt(0).toUpperCase() + n.slice(1);
  } catch (e) { /* navigateur sans noms de langues */ }
  return code.toUpperCase();
}

/** Langue devinée d'après le nom d'un fichier de sous-titres (« film.fr.srt », « film.English.srt »). */
function langFromName(name) {
  const parts = name.toLowerCase().split(".");
  if (parts.length < 3) return "";
  const p = parts[parts.length - 2];
  const names = { fre: "fr", fra: "fr", french: "fr", francais: "fr", "français": "fr", eng: "en", english: "en", tur: "tr", turkish: "tr", "türkçe": "tr", ger: "de", deu: "de", german: "de", spa: "es", spanish: "es", ita: "it", italian: "it", por: "pt", portuguese: "pt", ara: "ar", arabic: "ar", rus: "ru", russian: "ru", dut: "nl", nld: "nl", dutch: "nl" };
  if (names[p]) return names[p];
  return /^[a-z]{2}$/.test(p) ? p : "";
}

/** Range les pistes des vidéos en pistes du DVD, par langue (comme TAMGA le fait en ligne de commande) :
 *  une piste du DVD par langue, 8 au plus ; une piste sans langue va dans la première place libre de sa
 *  vidéo. Rend { langs, map } : map[vidéo][piste du DVD] = numéro de la piste de la vidéo, ou null. */
function groupTracks(lists) {
  const langs = [];
  lists.forEach(l => l.forEach(tr => { if (tr.lang && !langs.includes(tr.lang) && langs.length < 8) langs.push(tr.lang); }));
  const map = lists.map(() => langs.map(() => null));
  lists.forEach((l, v) => l.forEach((tr, i) => { const k = langs.indexOf(tr.lang); if (tr.lang && k >= 0 && map[v][k] === null) map[v][k] = i; }));
  lists.forEach((l, v) => l.forEach((tr, i) => {
    if (tr.lang && langs.includes(tr.lang)) return;
    const k = map[v].findIndex(x => x === null);
    if (k >= 0) map[v][k] = i;
    else if (langs.length < 8) { langs.push(""); map.forEach(m => m.push(null)); map[v][langs.length - 1] = i; }
  }));
  return { langs, map };
}

function audioGroups() { return groupTracks(dvdv.videos.map(v => v.audios || [])); }
function subGroups() { return groupTracks(dvdv.videos.map(v => v.subs || [])); }

function audioCount() {
  return Math.max(1, audioGroups().langs.length);
}

function subCount() {
  return subGroups().langs.length;
}

/** Langue de la piste `k` du DVD : choisie ici, sinon celle des vidéos. */
function audioLang(k) {
  if (dvdLangs.audio[k] !== undefined) return dvdLangs.audio[k];
  return audioGroups().langs[k] || "";
}

function subLang(s) {
  if (dvdLangs.subs[s] !== undefined) return dvdLangs.subs[s];
  return subGroups().langs[s] || "";
}

/** Langues et sous-titres pour le plan du DVD. */
function langsForPlan() {
  const n = audioCount(), ga = audioGroups(), gs = subGroups();
  const subs = gs.langs.map((_, s) => ({
    lang: subLang(s),
    sources: dvdv.videos.map((v, i) => { const idx = gs.map[i][s]; if (idx === null || idx === undefined) return null; const tr = v.subs[idx]; return tr.file || "stream:" + tr.stream; }),
  }));
  return {
    audio_langs: Array.from({ length: n }, (_, k) => audioLang(k)),
    audio_map: dvdv.videos.map((v, i) => Array.from({ length: n }, (_, k) => { const x = (ga.map[i] || [])[k]; return x === null || x === undefined ? 0 : x; })),
    subs,
    sub_on: gs.langs.length > 0 && dvdLangs.on,
    sub_size: dvdLangs.size,
    sub_color: dvdLangs.color,
  };
}

/** Résumé d'une vidéo pour sa ligne : « Son : Français, English · Sous-titres : Français ». */
function langsOfVideo(v) {
  const parts = [];
  const names = list => list.map(x => x.lang ? langName(x.lang) : "?").join(", ");
  if ((v.audios || []).length > 1) parts.push(t("dvdl.sound") + " : " + names(v.audios));
  if ((v.subs || []).length) parts.push(t("dvdl.subs") + " : " + names(v.subs));
  return parts.join(" · ");
}

/** Ajoute un fichier de sous-titres à la vidéo `i`. */
async function langsAddSub(i) {
  const f = await TAURI.dialog.open({ multiple: true, filters: [{ name: t("dvdl.sub_files"), extensions: DVD_SUB_EXT }] });
  if (!f) return;
  const v = dvdv.videos[i];
  v.subs = v.subs || [];
  (Array.isArray(f) ? f : [f]).map(x => typeof x === "string" ? x : x.path).forEach(path => {
    if (v.subs.some(s => s.file === path) || v.subs.length >= 8) return;
    v.subs.push({ lang: langFromName(baseName(path)), title: baseName(path), stream: 0, file: path });
  });
  renderDiscPanel();
}

/** Retire la piste de sous-titres `s` de toutes les vidéos. */
function langsDropSub(s) {
  const g = subGroups();
  dvdv.videos.forEach((v, i) => { const idx = g.map[i][s]; if (idx !== null && idx !== undefined) v.subs.splice(idx, 1); });
  dvdLangs.subs.splice(s, 1);
  renderDiscPanel();
}

function langSelect(value, onChange) {
  const sel = el("select");
  const opts = [""].concat(DVD_LANG_CODES);
  if (value && !opts.includes(value)) opts.push(value);
  opts.forEach(c => { const o = el("option", "", c ? langName(c) : t("dvdl.unknown")); o.value = c; sel.appendChild(o); });
  sel.value = value || "";
  sel.addEventListener("change", e => onChange(e.target.value));
  return sel;
}

function renderDvdLangs() {
  const box = $("dvd-langs");
  if (!box) return;
  const show = dvdKind() === "dvd" && dvdv.videos.length > 0;
  box.hidden = !show;
  if (!show) return;
  const n = audioCount(), ns = subCount();
  const sig = JSON.stringify([currentLang, n, ns, dvdLangs, dvdv.videos.map(v => [(v.audios || []).map(a => a.lang), (v.subs || []).map(s => s.file || s.stream)]), disc.running]);
  if (box.dataset.sig === sig) return;
  box.dataset.sig = sig;
  const list = $("dvd-langs-list");
  list.innerHTML = "";
  const row = (label, sel, extra) => {
    const r = el("div", "dvd-lang-row");
    r.appendChild(el("span", "", label));
    r.appendChild(sel);
    if (extra) r.appendChild(extra);
    list.appendChild(r);
  };
  if (n > 1) {
    for (let k = 0; k < n; k++) row(t("dvdl.sound_n", { n: k + 1 }), langSelect(audioLang(k), v => { dvdLangs.audio[k] = v; renderDiscPanel(); }));
  }
  for (let s = 0; s < ns; s++) {
    const x = el("button", "link-btn small", "×");
    x.type = "button";
    x.title = t("dvdl.drop");
    x.setAttribute("aria-label", t("dvdl.drop"));
    x.disabled = disc.running;
    x.addEventListener("click", () => langsDropSub(s));
    row(t("dvdl.subs_n", { n: s + 1 }), langSelect(subLang(s), v => { dvdLangs.subs[s] = v; renderDiscPanel(); }), x);
  }
  $("dvd-langs-none").hidden = n > 1 || ns > 0;
  $("dvd-subs-opts").hidden = ns === 0;
  $("dvd-sub-on").checked = dvdLangs.on;
  $("dvd-sub-size").value = dvdLangs.size;
  $("dvd-sub-color").value = dvdLangs.color;
  $("dvd-langs-add").hidden = dvdv.videos.length !== 1;
}

function initDvdLangs() {
  if (!$("dvd-langs")) return;
  $("dvd-sub-on").addEventListener("change", e => { dvdLangs.on = e.target.checked; renderDiscPanel(); });
  $("dvd-sub-size").addEventListener("change", e => { dvdLangs.size = e.target.value; renderDiscPanel(); });
  $("dvd-sub-color").addEventListener("change", e => { dvdLangs.color = e.target.value; renderDiscPanel(); });
  $("dvd-langs-add").addEventListener("click", () => langsAddSub(0));
}

initDvdLangs();
