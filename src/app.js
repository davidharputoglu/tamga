// TAMGA — logique de l'interface / UI logic
// Les écrans : legal → home → busy → package → deps → result (ou error).

const TAURI = window.__TAURI__ || null;
const invoke = (cmd, args) => TAURI ? TAURI.core.invoke(cmd, args) : Promise.reject("Tauri indisponible");

const LEGAL_VERSION = "1";
const TARGETS = [
  { id: "deb", ext: ".deb", desc: "target.deb" },
  { id: "rpm", ext: ".rpm", desc: "target.rpm" },
  { id: "arch", ext: ".pkg.tar.zst", desc: "target.arch" },
  { id: "sh", ext: ".sh", desc: "target.sh" },
  { id: "appimage", ext: ".AppImage", desc: "target.appimage" },
  { id: "snap", ext: ".snap", desc: "target.snap" },
  { id: "flatpak", ext: ".flatpak", desc: "target.flatpak" },
  { id: "slack", ext: ".txz", desc: "target.slack" },
  { id: "tar", ext: ".tar.*", desc: "target.tar" },
  { id: "slp", ext: ".slp", desc: "target.slp" }
];
// Nom affiché du format d'origine.
const FORMAT_LABEL = {
  deb: ".deb", rpm: ".rpm", arch: ".pkg.tar.zst", sh: ".sh",
  slack: "Slackware", tar: ".tar", slp: ".slp", solaris: "Solaris .pkg", appimage: ".AppImage",
  snap: ".snap", flatpak: ".flatpak"
};
// Formats sans dépendances déclarées : on vérifie seulement les bibliothèques.
const GENERIC = ["sh", "slack", "tar", "slp", "appimage", "snap", "flatpak"];
// Compressions proposées.
const COMPRESSIONS = {
  tar: [["gz", ".tar.gz"], ["xz", ".tar.xz"], ["zst", ".tar.zst"], ["bz2", ".tar.bz2"], ["none", ".tar"]],
  slack: [["xz", ".txz"], ["gz", ".tgz"], ["bz2", ".tbz"]]
};

const state = {
  sys: null,
  analysis: null,
  target: null,
  deps: [],
  extraDeps: [],
  result: null,
  installable: [],
  installed: false,
  busyTimer: null
};

const $ = id => document.getElementById(id);
const el = (tag, cls, text) => {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text !== undefined) e.textContent = text;
  return e;
};

function fmtSize(n) {
  if (n == null) return "—";
  const u = ["o", "Ko", "Mo", "Go"];
  let i = 0, v = n;
  while (v >= 1024 && i < u.length - 1) { v /= 1024; i++; }
  const num = i ? v.toLocaleString(currentLang, { maximumFractionDigits: 1 }) : String(v);
  return num + " " + t("unit." + u[i]);
}

/** Taille d'un disque comme sur sa boîte (en milliers : un DVD fait 4,7 Go, un CD 700 Mo). */
function fmtDisc(n) {
  const u = ["o", "Ko", "Mo", "Go"];
  let i = 0, v = n;
  while (v >= 1000 && i < u.length - 1) { v /= 1000; i++; }
  const num = i ? v.toLocaleString(currentLang, { maximumFractionDigits: v < 10 ? 2 : 1 }) : String(Math.round(v));
  return num + " " + t("unit." + u[i]);
}

/** Tailles des écrans de gravure : comme sur les boîtes des disques (Go en 1000, Mo en 1024). */
function fmtDiscSize(n) {
  return n >= 1e9 ? fmtDisc(n) : fmtSize(n);
}

/** Pourcentage écrit à la manière de la langue choisie (60 %, 60%, ٪60…). */
function pct(v) {
  try { return (Number(v) / 100).toLocaleString(currentLang, { style: "percent" }); } catch (e) { return v + " %"; }
}

function show(id) {
  const prev = state.screen;
  document.querySelectorAll(".screen").forEach(s => { s.hidden = s.id !== id; });
  state.screen = id;
  screenSound(prev, id);
  if (id !== "screen-busy" && typeof RuneVoyage !== "undefined") RuneVoyage.stop();
  window.scrollTo(0, 0);
}

/** Son d'un changement d'écran (voir sounds.js). Aucun son au démarrage de TAMGA. */
function screenSound(prev, id) {
  if (typeof Sons === "undefined" || !prev || prev === id) return;
  if (id === "screen-error") return Sons.play("error");
  if (id === "screen-busy") return; // son choisi par busy()
  if (prev === "screen-busy") {
    // Fin d'un travail (conversion, installation…) : carillon. Après une simple lecture de fichier : rien,
    // sauf un avertissement à lire (boîte jaune, ou conversion d'un paquet Linux sous Windows).
    if (state.busySound === "start") Sons.play("success");
    const a = state.analysis;
    if (id === "screen-package" && ((a && a.warnings && a.warnings.length) || onWindows())) Sons.play("warning");
    return;
  }
  if (id === "screen-batch" && onWindows()) return Sons.play("warning");
  Sons.play("page");
}

/** Petit message en bas de la fenêtre ; `sound` : « notify » (par défaut) ou « warning ». */
function toast(msg, sound, ms) {
  if (typeof Sons !== "undefined") Sons.play(sound || "notify");
  const tEl = $("toast");
  tEl.textContent = msg;
  tEl.hidden = false;
  clearTimeout(toast._t);
  toast._t = setTimeout(() => { tEl.hidden = true; }, ms || 1800);
}

// ---------------------------------------------------------------- runes
// Mots écrits en runes turciques (alphabet de l'Orkhon) autour du sceau pendant le travail.
// Mots choisis dans les Paramètres (runes.js) : `words` pour l'anneau, `rain` pour la pluie de runes.
const runeState = { words: [], rain: [], index: 0, timer: null };

function runeTitle() {
  const latin = runeState.words.map(w => w.latin).join(", ");
  return sameRuneList(loadRuneList(), runeDefaults()) ? t("busy.runes") : t("busy.runes_words", { words: latin });
}

// Anneau autour du sceau : au plus RING_MAX runes visibles. Avec beaucoup de mots, l'anneau les fait
// défiler (il recommence au mot affiché) : aucun mot n'est laissé de côté.
const RING_MAX = 72;

function ringUnit(start) {
  const words = runeState.words;
  const unit = [];
  for (let k = 0; k < words.length; k++) {
    const w = words[(start + k) % words.length];
    const part = Array.from(w.runes.replace(/ /g, ":")).concat(":");
    if (unit.length && unit.length + part.length > RING_MAX) break;
    unit.push(...part);
  }
  return unit;
}

function drawRing(start) {
  const ring = $("rune-ring");
  if (!ring) return;
  ring.innerHTML = "";
  // Les mots séparés par « : », répétés pour faire le tour, comme l'anneau du logo.
  const unit = ringUnit(start);
  const reps = Math.max(1, Math.round(30 / unit.length));
  const glyphs = [];
  for (let r = 0; r < reps; r++) glyphs.push(...unit);
  const n = glyphs.length;
  ring.style.setProperty("--step", (360 / n) + "deg");
  ring.style.setProperty("--delay", (3 / n) + "s");  // une vague de lumière fait le tour en 3 s
  ring.style.setProperty("--size", Math.max(10, Math.min(21, Math.floor(21 * 32 / n))) + "px");
  glyphs.forEach((g, i) => {
    const sp = el("span", "", g);
    sp.style.setProperty("--i", i);
    ring.appendChild(sp);
  });
}

function buildRunes(list) {
  if (!$("rune-ring")) return;
  const all = runeEntries(list || loadRuneList());
  runeState.words = all.filter(w => w.ring);
  runeState.rain = all.filter(w => w.rain);
  runeState.index = 0;
  // Aucun mot pour l'anneau : le sceau reste seul.
  $("rune-ring").hidden = !runeState.words.length;
  $("rune-word").hidden = !runeState.words.length;
  const total = runeState.words.reduce((n, w) => n + Array.from(w.runes).length + 1, 0);
  runeState.ringScrolls = total > RING_MAX;
  drawRing(0);
  showRuneWord();
  const stage = document.querySelector(".rune-stage");
  if (stage) stage.title = runeTitle();
}

/** Affiche le mot courant sous le sceau, lettre par lettre (de droite à gauche). */
function showRuneWord() {
  const word = $("rune-word");
  if (!runeState.words.length) { word.innerHTML = ""; return; }
  const w = runeState.words[runeState.index % runeState.words.length];
  word.innerHTML = "";
  word.classList.remove("fade");
  void word.offsetWidth; // relance l'animation d'apparition
  word.classList.add("fade");
  Array.from(w.runes).forEach((g, i) => {
    const sp = el("span", "", g);
    sp.style.setProperty("--i", i);
    word.appendChild(sp);
  });
}

/** Plusieurs mots : ils défilent un par un pendant le travail. */
function startRuneWords() {
  clearInterval(runeState.timer);
  runeState.index = 0;
  if (runeState.ringScrolls) drawRing(0);
  showRuneWord();
  if (runeState.words.length < 2) return;
  runeState.timer = setInterval(() => {
    runeState.index++;
    showRuneWord();
    if (runeState.ringScrolls) drawRing(runeState.index % runeState.words.length);
  }, 4000);
}

// Fenêtre « Vos mots en runes » (comme dans le jeu Akbuzat) : liste des mots, ajout avec aperçu
// en direct, mots du vieux turc proposés, mots par défaut, aperçu du voyage.
const runeDraft = { words: [] };          // mots en cours de modification : [{ latin, ring, rain }]
const runePreview = { active: false, back: "screen-home", timer: null };

function draftRunes() {
  return runeEntries(runeDraft.words);
}

/** Petit bouton « Anneau » ou « Pluie » d'un mot : allume ou éteint cet endroit. */
function runePlaceButton(i, place, on) {
  const b = el("button", "rune-place" + (on ? " on" : ""), t(place === "ring" ? "runes.place_ring" : "runes.place_rain"));
  b.type = "button";
  b.setAttribute("aria-pressed", on ? "true" : "false");
  b.title = t(place === "ring" ? "runes.place_ring_hint" : "runes.place_rain_hint");
  b.addEventListener("click", () => {
    const w = runeDraft.words[i];
    const other = place === "ring" ? "rain" : "ring";
    // Un mot apparaît au moins à un endroit : éteindre le dernier allume l'autre.
    w[place] = !w[place];
    if (!w[place] && !w[other]) w[other] = true;
    runesChanged();
  });
  return b;
}

function renderRuneDialog() {
  const words = draftRunes();
  const list = $("runes-list");
  list.innerHTML = "";
  words.forEach((w, i) => {
    const li = el("li", "runes-row");
    li.appendChild(el("span", "r", w.runes));
    li.appendChild(el("span", "l", w.latin));
    const places = el("span", "rune-places");
    places.appendChild(runePlaceButton(i, "ring", w.ring));
    places.appendChild(runePlaceButton(i, "rain", w.rain));
    li.appendChild(places);
    const del = el("button", "runes-del", "✕");
    del.type = "button";
    del.title = t("runes.remove");
    del.setAttribute("aria-label", t("runes.remove") + " : " + w.latin);
    del.addEventListener("click", () => { runeDraft.words.splice(i, 1); runesChanged(); });
    li.appendChild(del);
    list.appendChild(li);
  });
  const count = runeCount(words);
  const c = $("runes-count");
  let bad = false;
  // Aucun plafond : autant de mots et de runes que l'on veut (seule une liste vide est refusée).
  if (!words.length) { c.textContent = t("runes.empty"); bad = true; }
  else c.textContent = t("runes.counter_free", { n: words.length, r: count });
  c.classList.toggle("bad", bad);
  runeDraft.valid = !bad;
  $("btn-runes-preview").disabled = !words.length;
  // Aperçu en direct du mot en cours d'écriture
  const typed = parseRuneWords($("runes-input").value);
  $("runes-live").textContent = typed.map(w => w.runes).join(" ");
  $("btn-runes-add").disabled = !typed.length || typed.every(w => words.some(x => x.runes === w.runes));
}

/** Ajoute un mot (ou plusieurs, séparés par des virgules) ; un mot déjà présent n'est pas doublé. */
function addRuneWords(text) {
  parseRuneWords(text).forEach(p => {
    if (!draftRunes().some(w => w.runes === p.runes)) runeDraft.words.push({ latin: p.latin, ring: true, rain: true });
  });
}

/** Rubrique « Runes » des Paramètres : les mots enregistrés (ou le brouillon gardé pendant l'aperçu). */
function fillRunes(keepDraft) {
  if (!keepDraft) runeDraft.words = loadRuneList().map(w => Object.assign({}, w));
  $("runes-input").value = "";
  $("runes-saved").textContent = "";
  renderRuneDialog();
}

/** Un mot ajouté, retiré ou les mots par défaut : enregistré tout de suite (si la liste est valable). */
function runesChanged() {
  renderRuneDialog();
  if (!runeDraft.valid) { $("runes-saved").textContent = ""; return; }
  if (sameRuneList(runeDraft.words, loadRuneList())) return;
  saveRuneList(runeDraft.words);
  buildRunes();
  const st = $("runes-saved");
  st.textContent = "✓ " + t("runes.saved");
  clearTimeout(runeDraft.savedTimer);
  runeDraft.savedTimer = setTimeout(() => { st.textContent = ""; }, 2500);
}

/** Aperçu : l'écran de travail avec les mots en cours, sans rien enregistrer. */
function previewRunes() {
  if (!runeDraft.words.length) return;
  runePreview.back = state.screen || "screen-home";
  runePreview.active = true;
  $("settings").close();
  buildRunes(runeDraft.words);
  busy("runes.preview_title", t("runes.preview_hint"));
  $("busy-wait-line").hidden = true;
  const end = e => { if (e) e.preventDefault(); endRunePreview(); };
  setTimeout(() => {
    if (!runePreview.active) return;
    document.addEventListener("pointerdown", end, { once: true });
    document.addEventListener("keydown", end, { once: true });
  }, 400);
  runePreview.timer = setTimeout(end, 12000);
}

function endRunePreview() {
  if (!runePreview.active) return;
  runePreview.active = false;
  clearTimeout(runePreview.timer);
  stopBusy();
  $("busy-wait-line").hidden = false;
  buildRunes();
  show(runePreview.back);
  // Après l'événement qui a fini l'aperçu (sinon la touche Échap refermerait aussitôt la fenêtre).
  setTimeout(() => openSettings("set-sec-runes", true), 60);
}

// ---------------------------------------------------------------- paramètres
// Mode verbeux : TAMGA écrit tout ce qu'il fait dans un journal, affiché en direct dans un terminal.
const settings = {
  // Voyage en runes pendant le travail (saut dans l'hyperespace, pluie de runes) : oui par défaut.
  get runeAnimation() { return storageGet("tamga-rune-anim") !== "0"; },
  set runeAnimation(v) { storageSet("tamga-rune-anim", v ? "1" : "0"); },
  get verbose() { return storageGet("tamga-verbose") === "1"; },
  set verbose(v) { storageSet("tamga-verbose", v ? "1" : "0"); },
  // Où afficher le journal : « tamga » (dans TAMGA, par défaut), « auto », un terminal, « custom ».
  get terminal() { return storageGet("tamga-terminal") || "tamga"; },
  set terminal(v) { storageSet("tamga-terminal", v); },
  get custom() { return storageGet("tamga-terminal-custom") || ""; },
  set custom(v) { storageSet("tamga-terminal-custom", v); },
  // Installateurs install4j : « ask » (par défaut), « always » ou « never ».
  get installers() { return storageGet("tamga-installers") || "ask"; },
  set installers(v) { storageSet("tamga-installers", v); },
  // Mises à jour de TAMGA : recherche au démarrage et installation automatique, oui par défaut.
  get updateCheck() { return storageGet("tamga-update-check") !== "0"; },
  set updateCheck(v) { storageSet("tamga-update-check", v ? "1" : "0"); },
  get updateAuto() { return storageGet("tamga-update-auto") !== "0"; },
  set updateAuto(v) { storageSet("tamga-update-auto", v ? "1" : "0"); },
  // Thème : « dark » (par défaut), « light » ou « system ».
  get theme() { const v = storageGet("tamga-theme"); return ["dark", "light", "system"].includes(v) ? v : "dark"; },
  set theme(v) { storageSet("tamga-theme", v); },
  // Taille de l'interface (zoom de la fenêtre) : 1 = 100 %.
  get zoom() { const z = parseFloat(storageGet("tamga-zoom")); return z >= 0.5 && z <= 2 ? z : 1; },
  set zoom(v) { storageSet("tamga-zoom", String(v)); },
  // Dossier d'enregistrement proposé : « source » (à côté du fichier d'origine) ou « fixed ».
  get outdirMode() { return storageGet("tamga-outdir-mode") === "fixed" && this.outdir ? "fixed" : "source"; },
  set outdirMode(v) { storageSet("tamga-outdir-mode", v); },
  get outdir() { return storageGet("tamga-outdir") || ""; },
  set outdir(v) { storageSet("tamga-outdir", v); },
  terminals: null,
  journal: ""
};

function settingsMsg(text, bad) {
  $("set-msg").textContent = text || "";
  $("set-msg").classList.toggle("bad", !!bad);
}

function errText(e) {
  const raw = String(e && e.message ? e.message : e);
  const key = raw.split(/[\s:]/)[0];
  return key.startsWith("err.") && hasT(key) ? t(key) : raw;
}

function fillTerminals() {
  const sel = $("set-terminal");
  sel.innerHTML = "";
  const tl = settings.terminals || { auto: null, available: [], all: [] };
  const add = (parent, value, label, disabled) => {
    const o = document.createElement("option");
    o.value = value; o.textContent = label; o.disabled = !!disabled;
    parent.appendChild(o);
  };
  add(sel, "tamga", t("settings.terminal_tamga"));
  add(sel, "auto", tl.auto ? t("settings.terminal_auto", { name: tl.auto.label }) : t("settings.terminal_auto_none"));
  // Liste complète : les terminaux installés, puis ceux que TAMGA connaît mais qui manquent ici.
  const all = tl.all && tl.all.length ? tl.all : tl.available.map(x => Object.assign({ installed: true }, x));
  const group = (label, items, disabled) => {
    if (!items.length) return;
    const g = document.createElement("optgroup");
    g.label = label;
    items.forEach(x => add(g, x.id, disabled ? t("settings.terminal_missing", { name: x.label }) : x.label, disabled));
    sel.appendChild(g);
  };
  group(t("settings.terminal_installed"), all.filter(x => x.installed), false);
  group(t("settings.terminal_others"), all.filter(x => !x.installed), true);
  if (!onWindows()) add(sel, "custom", t("settings.terminal_custom"));
  // « hyper -e {cmd} » écrit à la main : Hyper est maintenant reconnu (même en AppImage).
  if (settings.terminal === "custom" && /^\s*hyper\b/i.test(settings.custom) && all.some(x => x.id === "hyper" && x.installed)) settings.terminal = "hyper";
  sel.value = Array.from(sel.options).some(o => o.value === settings.terminal && !o.disabled) ? settings.terminal : "tamga";
  $("set-custom-row").hidden = sel.value !== "custom";
}

// Le journal s'affiche dans TAMGA quand c'est le choix fait, ou quand aucun terminal n'est trouvé.
function journalInTamga() {
  return settings.terminal === "tamga" || (settings.terminal === "auto" && settings.terminals && !settings.terminals.auto);
}

async function openTerminal(quiet) {
  if (journalInTamga()) { showJournal(); return; }
  try {
    const r = await invoke("open_terminal", { terminal: settings.terminal, custom: settings.custom || null });
    const name = r && typeof r === "object" ? r.name : String(r);
    if (r && r.typed) {
      // Hyper : il s'ouvre dans le dossier du journal ; la commande est copiée, il reste à la coller.
      let copied = false;
      try { await navigator.clipboard.writeText(r.typed); copied = true; } catch (e) { copied = false; }
      const msg = t(copied ? "settings.opened_paste" : "settings.opened_paste_nocopy", { name, cmd: r.typed });
      settingsMsg(msg);
      if (quiet) toast(msg);
    } else if (!quiet) settingsMsg(t("settings.opened", { name }));
  } catch (e) {
    settingsMsg(errText(e), true);
    if (quiet) toast(errText(e), "warning");
  }
}

async function applyVerbose(openTerm) {
  try {
    const r = await invoke("set_verbose", { enabled: settings.verbose });
    settings.journal = r.journal;
    $("set-journal").textContent = r.journal;
    if (settings.verbose && openTerm) await openTerminal(true);
    if (!settings.verbose) hideJournal();
  } catch (e) { console.error(e); }
}

// ---------------------------------------------------------------- journal dans TAMGA
// Le journal du mode verbeux, affiché en bas de la fenêtre : aucun terminal n'est nécessaire.
const journalView = { timer: null, next: null };

function journalEmptyText() {
  const pre = $("journal-text");
  const empty = !pre.textContent;
  $("journal-empty").hidden = !empty;
  if (empty) $("journal-empty").textContent = t(settings.verbose ? "journal.empty" : "journal.off");
}

async function pollJournal() {
  try {
    const c = await invoke("journal_read", { from: journalView.next });
    const pre = $("journal-text");
    const atBottom = pre.scrollTop + pre.clientHeight >= pre.scrollHeight - 40;
    if (c.reset) pre.textContent = "";
    if (c.text) {
      let txt = pre.textContent + c.text;
      // Au plus ~300 000 caractères affichés : les plus anciennes lignes s'en vont.
      if (txt.length > 400000) txt = txt.slice(-300000).replace(/^[^\n]*\n/, "");
      pre.textContent = txt;
    }
    journalView.next = c.next;
    if (atBottom || c.reset) pre.scrollTop = pre.scrollHeight;
    journalEmptyText();
  } catch (e) { console.error(e); }
}

function showJournal() {
  if (!TAURI) return;
  $("journal-panel").hidden = false;
  document.body.classList.add("with-journal");
  journalEmptyText();
  if (journalView.timer) return;
  journalView.next = null;
  pollJournal();
  journalView.timer = setInterval(pollJournal, 800);
}

function hideJournal() {
  $("journal-panel").hidden = true;
  document.body.classList.remove("with-journal", "journal-big");
  if (journalView.timer) clearInterval(journalView.timer);
  journalView.timer = null;
}

function toggleJournalSize() {
  const big = $("journal-panel").classList.toggle("big");
  document.body.classList.toggle("journal-big", big);
  $("btn-journal-size").textContent = t(big ? "journal.smaller" : "journal.bigger");
}

// ---------------------------------------------------------------- apparence
const themeQuery = window.matchMedia ? window.matchMedia("(prefers-color-scheme: light)") : null;

function applyTheme() {
  const pref = settings.theme;
  const light = pref === "light" || (pref === "system" && !!themeQuery && themeQuery.matches);
  document.documentElement.dataset.theme = light ? "light" : "dark";
  document.querySelectorAll("#set-theme button").forEach(b => b.setAttribute("aria-checked", b.dataset.value === pref ? "true" : "false"));
}

function applyZoom() {
  const z = settings.zoom;
  const view = TAURI && TAURI.webview && TAURI.webview.getCurrentWebview ? TAURI.webview.getCurrentWebview() : null;
  const css = () => { document.documentElement.style.zoom = z === 1 ? "" : String(z); };
  if (view && view.setZoom) view.setZoom(z).catch(css); else css();
  $("set-zoom").value = String(z);
}

// ---------------------------------------------------------------- dossier d'enregistrement
/** Dossier proposé pour enregistrer ce qui vient du fichier `source`. */
function outputDirFor(source) {
  return settings.outdirMode === "fixed" ? settings.outdir : dirName(source);
}

function joinPath(dir, name) {
  const sep = dir.includes("\\") && !dir.includes("/") ? "\\" : "/";
  return dir.replace(/[\\/]+$/, "") + sep + name;
}

function renderOutdir() {
  const mode = settings.outdirMode;
  document.querySelectorAll("input[name='set-outdir']").forEach(r => { r.checked = r.value === mode; });
  $("set-outdir-path").textContent = settings.outdir || t("settings.outdir_none");
}

async function chooseOutdir() {
  if (!TAURI || !TAURI.dialog) return;
  try {
    const dir = await TAURI.dialog.open({ directory: true, multiple: false, defaultPath: settings.outdir || undefined, title: t("settings.outdir") });
    if (dir) { settings.outdir = typeof dir === "string" ? dir : dir.path; settings.outdirMode = "fixed"; }
  } catch (e) { settingsMsg(errText(e), true); }
  renderOutdir();
}

// ---------------------------------------------------------------- page des paramètres
/** Rubrique affichée dans la colonne de gauche. */
function markSettingsSection(id) {
  document.querySelectorAll("#settings-nav button").forEach(b => b.classList.toggle("active", b.dataset.sec === id));
}

function settingsScrollSpy() {
  const body = $("settings-body");
  let current = null;
  document.querySelectorAll("#settings-body .set-sec").forEach(sec => {
    if (sec.offsetParent !== null && sec.offsetTop - body.offsetTop <= body.scrollTop + 40) current = sec.id;
  });
  if (body.scrollTop + body.clientHeight >= body.scrollHeight - 4) {
    const all = Array.from(document.querySelectorAll("#settings-body .set-sec")).filter(x => x.offsetParent !== null);
    if (all.length) current = all[all.length - 1].id;
  }
  markSettingsSection(current || "set-sec-general");
}

let resetArmed = null;

async function resetSettings() {
  const b = $("btn-set-reset");
  if (!resetArmed) {
    b.textContent = t("settings.reset_confirm");
    resetArmed = setTimeout(() => { resetArmed = null; b.textContent = t("settings.reset_button"); }, 6000);
    return;
  }
  clearTimeout(resetArmed);
  resetArmed = null;
  b.textContent = t("settings.reset_button");
  const wasVerbose = settings.verbose;
  resetPrefs(["tamga-legal"]);
  applyTheme();
  applyZoom();
  await loadLang(detectLang());
  buildRunes();
  if (wasVerbose) await applyVerbose(false);
  await fillSettings();
  scheduleUpdateChecks();
  settingsMsg(t("settings.reset_done"));
  $("set-msg").classList.add("ok");
}

async function fillSettings(keepRuneDraft) {
  if (!settings.terminals) {
    try { settings.terminals = await invoke("list_terminals"); } catch (e) { settings.terminals = { auto: null, available: [] }; }
  }
  fillTerminals();
  $("set-verbose").checked = settings.verbose;
  $("set-rune-anim").checked = settings.runeAnimation;
  if (!onWindows()) syncFollowMode();
  $("set-sounds").checked = Sons.enabled;
  $("set-sound-volume").value = String(Sons.volume);
  $("set-sound-volume-val").textContent = pct(Sons.volume);
  $("set-update-check").checked = settings.updateCheck;
  $("set-update-auto").checked = settings.updateAuto;
  $("set-installers").value = settings.installers;
  $("set-custom").value = settings.custom;
  $("set-zoom").value = String(settings.zoom);
  applyTheme();
  renderOutdir();
  fillRunes(keepRuneDraft);
  updateStatus("");
  if (!upd.info && TAURI) { try { upd.info = await invoke("update_info"); } catch (e) { upd.info = null; } }
  renderUpdateVersion();
  if (TAURI) { try { $("set-file-path").textContent = await invoke("settings_location"); } catch (e) { $("set-file-path").textContent = ""; } }
  if (!settings.journal) await applyVerbose(false);
}

async function openSettings(section, keepRuneDraft) {
  settingsMsg("");
  $("set-msg").classList.remove("ok");
  await fillSettings(keepRuneDraft === true);
  $("settings").showModal();
  const sec = typeof section === "string" && $(section) ? section : "set-sec-general";
  $("settings-body").scrollTop = 0;
  if (sec !== "set-sec-general") $(sec).scrollIntoView({ block: "start" });
  markSettingsSection(sec);
  // Le focus va sur la langue choisie (et non sur la première langue de la liste).
  const active = document.querySelector("#lang-selector .lang-btn.active");
  if (active && sec === "set-sec-general") active.focus({ preventScroll: true });
}

// ---------------------------------------------------------------- mise à jour de TAMGA
const UPDATE_PAGE = "https://github.com/davidharputoglu/tamga/releases/latest";
const UPDATE_EVERY = 12 * 3600 * 1000;
const upd = { info: null, check: null, stage: "", busy: false, dismissed: -1, timer: null, first: null, pct: 0 };

function openPage(url) {
  if (TAURI && TAURI.opener && TAURI.opener.openUrl) TAURI.opener.openUrl(url).catch(err => console.error(err));
  else window.open(url, "_blank");
}

function updateMethodLabel(m) { return t("update.method." + (m || "manual")); }

/** Ligne « Version 0.1 · construction 57 (abc1234) · paquet .deb » des Paramètres. */
function renderUpdateVersion() {
  const i = upd.info;
  if (!i) { $("update-version").textContent = ""; return; }
  document.querySelectorAll(".app-version").forEach(e => { e.textContent = i.version; });
  const build = i.dev ? t("update.dev_build") : t("update.build", { build: i.build }) + (i.commit ? " (" + i.commit + ")" : "");
  $("update-version").textContent = t("update.version_line", { version: i.version, build, method: updateMethodLabel(i.method) });
}

/** Message d'erreur de la mise à jour, avec le détail (code, adresse…). */
function updErrText(e) {
  const raw = String(e && e.message ? e.message : e);
  const i = raw.indexOf(" : ");
  const key = (i > 0 ? raw.slice(0, i) : raw).trim();
  const detail = i > 0 ? raw.slice(i + 3).trim() : "";
  return key.startsWith("err.") && hasT(key) ? t(key) + (detail ? " (" + detail + ")" : "") : raw;
}

function updateStatus(text, bad) {
  $("update-status").textContent = text || "";
  $("update-status").classList.toggle("bad", !!bad);
}

/** Bandeau sous l'en-tête : « available », « download », « install », « done », « error », « manual ». */
function updateBar(stage, extra) {
  upd.stage = stage;
  upd.lastExtra = extra;
  const c = upd.check;
  const bar = $("update-bar");
  const latest = c ? c.latest : { version: "", build: 0 };
  const vars = Object.assign({ version: latest.version, build: latest.build }, extra || {});
  const texts = {
    available: c && c.silent ? "update.available" : "update.available_admin",
    manual: "update.manual",
    download: "update.downloading",
    install: "update.installing",
    done: "update.done",
    error: "update.failed"
  };
  $("update-text").textContent = t(texts[stage], vars);
  bar.classList.toggle("bad", stage === "error");
  $("update-progress").hidden = stage !== "download";
  if (stage === "download") $("update-progress").value = vars.pct || 0;
  $("btn-update-install").hidden = !(stage === "available" || stage === "error") || !c || !c.asset;
  $("btn-update-install").textContent = t(stage === "error" ? "update.retry" : "update.install");
  $("btn-update-restart").hidden = stage !== "done";
  $("btn-update-page").hidden = !(stage === "manual" || stage === "error");
  $("btn-update-later").hidden = stage === "download" || stage === "install";
  bar.hidden = false;
}

/** Cherche une nouvelle version. `auto` : recherche du démarrage (sans message si rien de neuf). */
async function runUpdateCheck(auto) {
  if (!TAURI || upd.busy) return;
  if (!auto) updateStatus(t("update.checking"));
  let c;
  try {
    c = await invoke("update_check");
  } catch (e) {
    if (!auto) updateStatus(t("update.check_failed", { error: updErrText(e) }), true);
    return;
  }
  upd.check = c;
  upd.info = c.current;
  renderUpdateVersion();
  if (!c.newer) {
    if (!auto) updateStatus(t("update.uptodate"));
    if (upd.stage !== "done") $("update-bar").hidden = true;
    return;
  }
  if (!auto) updateStatus(t("update.found", { version: c.latest.version, build: c.latest.build }));
  if (upd.stage === "done") return;
  if (auto && upd.dismissed === c.latest.build) return;
  if (!c.asset) { updateBar("manual"); return; }
  // Installation sans fenêtre : AppImage, Windows pour cet utilisateur, version portable.
  if (auto && settings.updateAuto && c.silent) { installUpdate(); return; }
  updateBar("available");
  if (typeof Sons !== "undefined") Sons.play("notify");
}

/** Télécharge et installe la nouvelle version ; elle démarre au prochain lancement. */
async function installUpdate() {
  if (!TAURI || upd.busy || !upd.check) return;
  upd.busy = true;
  if (typeof Sons !== "undefined") Sons.play("start");
  updateBar("download", { pct: 0 });
  try {
    await invoke("update_install");
    updateBar("done");
    if (typeof Sons !== "undefined") Sons.play("success");
    upd.info = Object.assign({}, upd.check.current, { version: upd.check.latest.version, build: upd.check.latest.build, commit: (upd.check.latest.commit || "").slice(0, 7), dev: false });
    renderUpdateVersion();
  } catch (e) {
    updateBar("error", { error: updErrText(e) });
    if (typeof Sons !== "undefined") Sons.play("error");
  } finally {
    upd.busy = false;
  }
}

/** Recherche au démarrage puis toutes les 12 heures (si la case est cochée). */
function scheduleUpdateChecks() {
  clearTimeout(upd.first);
  clearInterval(upd.timer);
  if (!TAURI || !settings.updateCheck || !upd.info || upd.info.dev) return;
  upd.first = setTimeout(() => runUpdateCheck(true), 5000);
  upd.timer = setInterval(() => runUpdateCheck(true), UPDATE_EVERY);
}

async function initUpdates() {
  if (!TAURI) return;
  try { upd.info = await invoke("update_info"); } catch (e) { upd.info = null; }
  renderUpdateVersion();
  if (TAURI.event) TAURI.event.listen("update-progress", ev => {
    const p = ev.payload || {};
    if (p.stage === "install") updateBar("install");
    else if (p.total) updateBar("download", { pct: Math.floor(p.done * 100 / p.total) });
  }).catch(() => {});
  onLangChange(() => { renderUpdateVersion(); if (upd.stage && !$("update-bar").hidden) updateBar(upd.stage, upd.lastExtra); });
  scheduleUpdateChecks();
}

// ---------------------------------------------------------------- attente
// ---------------------------------------------------------------- suivre un logiciel
// TAMGA suit la source d'un éditeur (dépôt APT ou RPM signé, GitHub, programme Electron, lien),
// vérifie chaque téléchargement, convertit et installe ; les nouvelles versions sont proposées.
const follow = { view: null, busy: false, installedVersion: null, probeInput: null, codeInput: null };

/** Message d'erreur « err.x: valeur » traduit, avec la valeur à sa place ({n}). */
function followErr(e) {
  const raw = String(e && e.message ? e.message : e);
  const m = raw.match(/^(err\.[a-z_]+)(?::\s*(.*))?$/s);
  if (m && hasT(m[1])) return t(m[1], { n: m[2] || "" });
  return errText(raw);
}

// ---------------------------------------------------------------- TamgaPort (Windows)
// Le nom (provisoire) vient du moteur de TAMGA : il ne se change qu'à un seul endroit.
let PORT_NAME = "";
const port = { found: null };

async function openPort() {
  if (!PORT_NAME) { try { PORT_NAME = await invoke("port_name"); } catch (e) { PORT_NAME = "TamgaPort"; } }
  document.querySelectorAll(".port-name").forEach(e => { e.textContent = PORT_NAME; });
  $("port-start-status").textContent = "";
  $("port-status").hidden = true;
  $("port-found").hidden = true;
  $("port-done").hidden = true;
  $("port-finish").disabled = true;
  $("port-build").disabled = true;
  port.found = null;
  show("screen-port");
}

function portStatus(text, ok) {
  const st = $("port-status");
  st.hidden = false;
  st.className = "install-status " + (ok ? "ok" : "bad");
  st.textContent = text;
}

async function portStart() {
  busy("port.noting", "");
  try {
    await invoke("port_start");
    stopBusy();
    show("screen-port");
    $("port-start-status").textContent = "✓ " + t("port.noted");
    $("port-finish").disabled = false;
    if (typeof Sons !== "undefined") Sons.play("ok");
  } catch (e) { stopBusy(); show("screen-port"); portStatus(followErr(e), false); }
}

async function portFinish() {
  busy("port.looking", "");
  try {
    const f = await invoke("port_finish");
    stopBusy();
    show("screen-port");
    port.found = f;
    $("port-status").hidden = true;
    $("port-name").value = f.name;
    const sel = $("port-exe");
    sel.innerHTML = "";
    f.exes.forEach(e => { const o = el("option", "", e.split("\\").pop() + "  —  " + e); o.value = e; sel.appendChild(o); });
    $("port-dir").textContent = f.install_dir;
    const ul = $("port-data");
    ul.innerHTML = "";
    f.data.forEach(d => ul.appendChild(el("li", "", "%" + d.base + "%\\" + d.rel)));
    f.registry.forEach(k => ul.appendChild(el("li", "", k)));
    if (!ul.children.length) ul.appendChild(el("li", "muted", t("port.no_data")));
    $("port-left").textContent = f.left.length ? t("port.left", { list: f.left.join(", ") }) : "";
    $("port-found").hidden = false;
    $("port-build").disabled = false;
    if (typeof Sons !== "undefined") Sons.play("ok");
  } catch (e) { stopBusy(); show("screen-port"); portStatus(followErr(e), false); }
}

async function portPickOut() {
  if (!TAURI) return;
  try {
    const d = await TAURI.dialog.open({ directory: true, multiple: false, title: t("port.out") });
    if (d) $("port-out").value = d;
  } catch (e) { console.error(e); }
}

async function portBuild() {
  if (!port.found) return;
  const out = $("port-out").value.trim();
  if (!out) { portStatus(t("port.out_needed"), false); return; }
  busy("port.building", out);
  try {
    const dir = await invoke("port_build", { found: port.found, choices: { name: $("port-name").value.trim(), exe: $("port-exe").value, out } });
    stopBusy();
    show("screen-port");
    $("port-found").hidden = true;
    $("port-build").disabled = true;
    $("port-done-path").textContent = dir;
    $("port-done-text").textContent = t("port.done_text", { port: PORT_NAME, exe: PORT_NAME + ".exe" });
    $("port-done").hidden = false;
    if (typeof Sons !== "undefined") Sons.play("success");
  } catch (e) { stopBusy(); show("screen-port"); portStatus(followErr(e), false); }
}

async function openFollow(prefill) {
  $("follow-status").hidden = true;
  $("follow-keys").hidden = true;
  $("follow-pick-row").hidden = true;
  follow.probeInput = null;
  follow.installedVersion = null;
  if (prefill) {
    $("follow-source").value = prefill.input || "";
    $("follow-name").value = prefill.id || "";
    $("follow-package").value = "";
    $("follow-key").value = "";
    follow.installedVersion = prefill.version || null;
  }
  show("screen-follow");
  try { follow.view = await invoke("follow_list"); } catch (e) { follow.view = null; }
  renderFollow();
}

function describeSource(s) {
  if (!s) return "";
  switch (s.type) {
    case "apt": return "APT · " + s.base + " " + s.suite + " " + s.component + " · " + s.package;
    case "rpm": return "RPM · " + s.base + " · " + s.package;
    case "feed": return "Electron · " + s.url;
    case "github": return "GitHub · " + s.repo;
    case "code": return t("follow.code_source") + " · " + s.url;
    default: return s.url || "";
  }
}

function guaranteeChip(g) {
  const map = {
    signed: ["installed", "follow.g_signed", "follow.g_signed_hint"],
    checksum: ["available", "follow.g_checksum", "follow.g_checksum_hint"],
    https: ["estimated", "follow.g_https", "follow.g_https_hint"]
  };
  const [cls, key, hint] = map[g && g.level] || map.https;
  const c = el("span", "chip " + cls, t(key));
  // Nom de la clé qui a signé (« Microsoft (Release signing) <…> »), s'il est connu.
  const who = g && g.level === "signed" && g.signer;
  c.title = who ? t("follow.g_signed_by_hint", { who: g.signer, fp: g.fingerprint || "" }) : t(hint, { fp: (g && g.fingerprint) || "" });
  return c;
}

function renderFollow() {
  const box = $("follow-list");
  box.innerHTML = "";
  const v = follow.view;
  const items = v ? v.follows.items : [];
  const updates = v ? v.updates : [];
  $("follow-count").textContent = items.length ? "(" + items.length + ")" : "";
  $("follow-bg").textContent = !items.length ? "" : t(v.scheduled ? "follow.background_on" : "follow.background_off");
  if (!items.length) box.appendChild(el("li", "muted", t("follow.empty")));
  const sysv = v ? v.system : null;
  items.forEach(f => {
    const up = updates.includes(f.id);
    const li = el("li", "installed-item follow-item");
    const top = el("div", "installed-top");
    top.appendChild(el("span", "installed-name", f.id));
    if (f.latest) top.appendChild(guaranteeChip(f.latest.guarantee));
    // Mis à jour par le système : il s'en occupe, TAMGA ne propose plus d'installer.
    const depotItem = f.system && sysv && sysv.depot ? (sysv.depot.items || []).find(x => x.id === f.id) : null;
    if (f.system) top.appendChild(el("span", "chip installed", t("follow.by_system")));
    else if (f.error) top.appendChild(el("span", "chip missing", t("follow.error")));
    else if (up && f.installed) top.appendChild(el("span", "chip available", t("follow.new_version")));
    else if (f.installed) top.appendChild(el("span", "chip installed", t("follow.up_to_date")));
    li.appendChild(top);
    const latest = f.latest ? (f.latest.version || f.latest.file_name) : "";
    const line = [f.installed ? t("follow.installed_v", { v: f.installed }) : t("follow.not_installed")];
    if (latest && !f.system) line.push(t("follow.available_v", { v: latest }));
    li.appendChild(el("div", "small muted", line.join(" · ")));
    li.appendChild(el("div", "small muted installed-sum mono", describeSource(f.source)));
    if (f.system) {
      const m = sysv && sysv.manager ? sysv.manager : "";
      const entry = sysv ? (sysv.entries || []).find(x => x.id === f.id) : null;
      let text;
      if (f.system === "native") text = t(entry && entry.existing ? "follow.sys_existing" : "follow.sys_native", { m });
      else text = depotItem && depotItem.version ? t("follow.sys_local", { v: depotItem.version }) : t("follow.sys_local_wait");
      li.appendChild(el("div", "small muted", text));
      if (depotItem && depotItem.error) li.appendChild(el("div", "small follow-err", followErr(depotItem.error)));
    } else if (f.error) li.appendChild(el("div", "small follow-err", followErr(f.error)));
    const act = el("div", "follow-actions");
    if (!f.system && (up || !f.installed)) {
      const b = el("button", "btn small primary", t(f.installed ? "follow.update" : "follow.install"));
      b.type = "button";
      b.disabled = follow.busy || !f.latest;
      b.addEventListener("click", () => installFollowed(f.id));
      act.appendChild(b);
    }
    // Un seul bouton : les mises à jour passent par le système (seulement une fois le logiciel installé).
    if (!f.system && f.installed && sysv && sysv.manager && !(f.source && f.source.type === "code")) {
      const b = el("button", "btn small", t("follow.system"));
      b.type = "button";
      b.title = t("follow.system_hint");
      b.disabled = follow.busy;
      b.addEventListener("click", () => followSystemAction("follow_system", f.id));
      act.appendChild(b);
    }
    if (f.system) {
      const b = el("button", "btn small ghost", t("follow.take_back"));
      b.type = "button";
      b.title = t("follow.take_back_hint");
      b.disabled = follow.busy;
      b.addEventListener("click", () => followSystemAction("follow_take_back", f.id));
      act.appendChild(b);
    }
    const r = el("button", "btn small ghost", t("follow.remove"));
    r.type = "button";
    r.title = t("follow.remove_hint");
    r.disabled = follow.busy;
    r.addEventListener("click", () => removeFollowed(f.id));
    act.appendChild(r);
    li.appendChild(act);
    box.appendChild(li);
  });
  $("follow-check").disabled = follow.busy || !items.length;
  $("follow-add").disabled = follow.busy;
}

// « Suivre » : une adresse, un bouton. TAMGA regarde d'abord l'adresse (follow_probe) : s'il faut
// choisir un logiciel dans un dépôt, la liste s'affiche avec le plus probable déjà choisi ; la clé de
// l'éditeur est cherchée et vérifiée par TAMGA. Puis le logiciel est suivi et, si la case est cochée,
// installé tout de suite.
async function addFollowed() {
  const input = $("follow-source").value.trim();
  if (!input) { toast(t("follow.need_source"), "warning"); $("follow-source").focus(); return; }
  const st = $("follow-status");
  const say = (text, cls) => { st.hidden = false; st.className = "install-status" + (cls ? " " + cls : ""); st.textContent = text; };
  // Liste « Quel logiciel de ce dépôt ? » : valable pour l'adresse qui l'a remplie.
  const pickRow = $("follow-pick-row");
  const picked = !pickRow.hidden && follow.probeInput === input ? $("follow-pick").value : "";
  if (follow.probeInput !== input) pickRow.hidden = true;
  let pkg = $("follow-package").value.trim() || picked || null;
  let key = $("follow-key").value.trim() || null;
  let found = null;
  follow.busy = true;
  renderFollow();
  $("follow-keys").hidden = true;
  $("follow-code").hidden = true;
  say(t("follow.looking"));
  try {
    const p = await invoke("follow_probe", { input, package: pkg });
    follow.probeInput = input;
    if (p.detected.needs_package) {
      if (p.packages.length === 1) pkg = p.packages[0];
      else if (!p.packages.length) throw "err.follow_no_packages";
      else {
        const sel = $("follow-pick");
        sel.innerHTML = "";
        p.packages.forEach(n => { const o = document.createElement("option"); o.value = n; o.textContent = n; sel.appendChild(o); });
        sel.value = p.suggested || p.packages[0];
        pickRow.hidden = false;
        say(t(p.suggested ? "follow.pick_check" : "follow.pick_choose", { n: sel.value }));
        sel.focus();
        follow.busy = false;
        renderFollow();
        return;
      }
    }
    if (!key && p.key) { key = p.key.url; found = p.key; }
    if (!key && p.needs_key) {
      $("follow-advanced").open = true;
      say(t("follow.key_not_found"), "bad");
      $("follow-key").focus();
      follow.busy = false;
      renderFollow();
      return;
    }
    say(t("follow.adding"));
    const r = await invoke("follow_add", { input, package: pkg, key, name: $("follow-name").value.trim() || null, installed: follow.installedVersion });
    if (r.keys && r.keys.length) {
      const kb = $("follow-keys");
      kb.innerHTML = "";
      const how = found && found.origin === "keyserver" ? "follow.key_found_keyserver" : found && found.origin === "site" ? "follow.key_found_site" : "follow.keys_check";
      kb.appendChild(el("p", "small", t(how)));
      r.keys.forEach(k => kb.appendChild(el("p", "small mono", k.fingerprint + (k.user ? "  " + k.user : ""))));
      kb.hidden = false;
    }
    ["follow-source", "follow-package", "follow-key", "follow-name"].forEach(id => { $(id).value = ""; });
    pickRow.hidden = true;
    follow.probeInput = null;
    follow.installedVersion = null;
    follow.view = await invoke("follow_list");
    follow.busy = false;
    if ($("follow-install-now").checked && !r.item.installed && r.item.latest) {
      await installFollowed(r.item.id);
      return;
    }
    say(t("follow.added", { n: r.item.id }), "ok");
    if (typeof Sons !== "undefined") Sons.play("success");
  } catch (e) {
    say(followErr(e), "bad");
    // Projet sans programme tout prêt pour Linux : TAMGA peut suivre son code source.
    const k = String(e && e.message ? e.message : e).split(/[\s:]/)[0];
    if ((k === "err.follow_no_asset" || k === "err.follow_code_only" || k === "err.follow_no_release") && /^(https:\/\/)?(github\.com|gitlab\.|codeberg\.org)/.test(input)) {
      $("follow-code").hidden = false;
      follow.codeInput = input;
    }
    if (typeof Sons !== "undefined") Sons.play("error");
  }
  follow.busy = false;
  renderFollow();
}

/** Suivre le code source d'un projet : fabriqué et installé à chaque nouvelle version. */
async function addFollowedCode() {
  const input = follow.codeInput || $("follow-source").value.trim();
  if (!input) return;
  const st = $("follow-status");
  st.hidden = false;
  st.className = "install-status";
  st.textContent = t("follow.adding");
  $("follow-code").hidden = true;
  follow.busy = true;
  renderFollow();
  try {
    const r = await invoke("follow_add", { input, package: null, key: null, name: $("follow-name").value.trim() || null, installed: null, code: true });
    $("follow-source").value = "";
    follow.view = await invoke("follow_list");
    follow.busy = false;
    if ($("follow-install-now").checked && r.item.latest) { await installFollowed(r.item.id); return; }
    st.className = "install-status ok";
    st.textContent = t("follow.added", { n: r.item.id });
  } catch (e) {
    st.className = "install-status bad";
    st.textContent = followErr(e);
  }
  follow.busy = false;
  renderFollow();
}

async function checkFollowed() {
  follow.busy = true;
  renderFollow();
  $("follow-bg").textContent = t("follow.checking");
  try {
    follow.view = await invoke("follow_check");
    if (typeof Sons !== "undefined") Sons.play(follow.view.updates.length ? "notify" : "ok");
  } catch (e) { toast(followErr(e), "warning"); }
  follow.busy = false;
  renderFollow();
}

async function installFollowed(id) {
  if (follow.busy) return;
  follow.busy = true;
  $("busy-log").textContent = "";
  $("busy-log").hidden = false;
  busy("follow.installing", id);
  let error = null;
  try { follow.view = await invoke("follow_install", { id }); } catch (e) { error = e; }
  stopBusy();
  $("busy-log").hidden = true;
  follow.busy = false;
  if (error) {
    try { follow.view = await invoke("follow_list"); } catch (e) { /* liste inchangée */ }
  }
  show("screen-follow");
  renderFollow();
  const st = $("follow-status");
  st.hidden = false;
  if (error) {
    st.className = "install-status bad";
    st.textContent = followErr(error);
    if (typeof Sons !== "undefined") Sons.play("error");
  } else {
    const f = follow.view.follows.items.find(x => x.id === id);
    st.className = "install-status ok";
    st.textContent = t("follow.done", { n: id, v: (f && f.installed) || "" });
  }
}

async function removeFollowed(id) {
  const f = follow.view && follow.view.follows.items.find(x => x.id === id);
  // Mis à jour par le système : TAMGA enlève d'abord ce qu'il y avait ajouté (mot de passe).
  if (f && f.system) return followSystemAction("follow_remove", id);
  try { follow.view = await invoke("follow_remove", { id }); } catch (e) { toast(followErr(e), "warning"); }
  renderFollow();
}

/** « Mises à jour par le système », « Annuler » et « Retirer » d'un logiciel confié au système : mot de
 *  passe administrateur, journal des commandes dans « Détails », puis une phrase simple. */
async function followSystemAction(cmd, id) {
  if (follow.busy) return;
  follow.busy = true;
  $("busy-log").textContent = "";
  $("busy-log").hidden = false;
  busy("follow.sys_working", id);
  let error = null;
  try { follow.view = await invoke(cmd, { id }); } catch (e) { error = e; }
  stopBusy();
  $("busy-log").hidden = true;
  follow.busy = false;
  if (error) {
    try { follow.view = await invoke("follow_list"); } catch (e) { /* liste inchangée */ }
  }
  show("screen-follow");
  renderFollow();
  const st = $("follow-status");
  st.hidden = false;
  if (error) {
    st.className = "install-status bad";
    st.textContent = followErr(error);
    if (typeof Sons !== "undefined") Sons.play("error");
    return;
  }
  st.className = "install-status ok";
  if (cmd === "follow_system") st.textContent = t("follow.sys_done", { n: id });
  else if (cmd === "follow_take_back") st.textContent = t("follow.sys_back_done", { n: id });
  else st.textContent = "";
  st.hidden = !st.textContent;
  if (typeof Sons !== "undefined") Sons.play("ok");
}

async function syncFollowMode() {
  try {
    const v = await invoke("follow_list");
    const mode = v.follows.auto_install ? "auto" : "notify";
    document.querySelectorAll("#set-follow-mode button").forEach(b => b.setAttribute("aria-checked", b.dataset.value === mode ? "true" : "false"));
  } catch (e) { /* Windows ou pas de suivi */ }
}

async function setFollowMode(mode) {
  try { await invoke("follow_set_auto", { auto: mode === "auto" }); } catch (e) { toast(followErr(e), "warning"); }
  syncFollowMode();
}

/** Après une conversion : le paquet sait-il où paraissent ses mises à jour ? */
async function offerFollow() {
  const box = $("follow-offer");
  if (!box) return;
  box.hidden = true;
  follow.offer = null;
  if (onWindows()) return;
  try { follow.offer = await invoke("follow_package_source"); } catch (e) { follow.offer = null; }
  if (!follow.offer) return;
  try {
    const v = await invoke("follow_list");
    if (v.follows.items.some(f => describeSource(f.source).includes(follow.offer.input.replace(/^https:\/\/github\.com\//, "")))) return;
  } catch (e) { /* rien */ }
  box.hidden = false;
}

// Son du début d'un travail : lire un fichier fait un « pop », un vrai travail (convertir, installer…) un clic franc.
const BUSY_SOUNDS = { "busy.analyzing": "file", "install4j.running": "file", "busy.installed": "file", "busy.resolving": "page", "runes.preview_title": "page" };

function busy(titleKey, file) {
  $("busy-steps").hidden = true;
  $("busy-steps").innerHTML = "";
  $("busy-details").open = false;
  state.busySound = BUSY_SOUNDS[titleKey] || "start";
  if (typeof Sons !== "undefined") Sons.play(state.busySound);
  $("busy-title").textContent = t(titleKey);
  $("busy-title").dataset.key = titleKey;
  $("busy-file").textContent = file || "";
  const start = Date.now();
  clearInterval(state.busyTimer);
  $("busy-time").textContent = "";
  state.busyTimer = setInterval(() => {
    const s = Math.floor((Date.now() - start) / 1000);
    $("busy-time").textContent = s >= 3 ? "(" + s + " s)" : "";
  }, 500);
  startRuneWords();
  show("screen-busy");
  // Saut dans l'hyperespace, puis pluie de runes où passent les mots choisis, tant que TAMGA travaille.
  if (settings.runeAnimation) RuneVoyage.start(runeState.rain.map(w => w.runes), false);
}
function stopBusy() { clearInterval(state.busyTimer); clearInterval(runeState.timer); }

// ---------------------------------------------------------------- erreurs
function showError(err) {
  stopBusy();
  const raw = String(err && err.message ? err.message : err);
  const key = raw.split(/[\s:]/)[0];
  if (key.startsWith("err.") && hasT(key)) {
    $("error-message").textContent = t(key);
    $("error-detail").textContent = "";
  } else {
    $("error-message").textContent = t("err.generic");
    $("error-detail").textContent = raw;
  }
  show("screen-error");
}

// ---------------------------------------------------------------- système
/** TAMGA pour Windows : seulement les installateurs Windows. */
function onWindows() {
  return !!(state.sys && state.sys.os === "windows");
}

function systemLabel() {
  return systemParts().join(" · ");
}

// Morceaux du texte du système : nom, famille (et le format de ses paquets).
function systemParts() {
  const s = state.sys;
  if (!s) return [];
  if (s.os === "windows") return ["Windows", s.arch];
  const ext = { debian: ".deb", fedora: ".rpm", suse: ".rpm", arch: ".pkg.tar.zst" }[s.family];
  const fam = s.family ? t("family." + s.family) : t("home.system_unknown");
  return [s.name || s.id || "Linux", ext ? fam + " — " + t("home.system_pkg", { ext }) : fam];
}

// Badge du système : tout le texte est visible (sur deux lignes si la place manque).
function renderSysBadge() {
  const b = $("sys-badge");
  const parts = systemParts();
  b.innerHTML = "";
  parts.forEach((p, i) => b.appendChild(el("span", "sys-part", i === 0 ? t("home.system") + " : " + p : p)));
  b.title = t("home.system") + " : " + parts.join(" · ");
}

async function loadSystem() {
  try {
    state.sys = await invoke("system_info");
    document.body.classList.toggle("os-windows", onWindows());
    const b = $("sys-badge");
    renderSysBadge();
    b.hidden = false;
  } catch (e) { console.error(e); }
}

// ---------------------------------------------------------------- écran du paquet : le plus simple
// « Que voulez-vous faire ? » : l'installer ici en un clic (le plus courant), ou en faire un paquet pour
// un autre système (l'écran complet, avec les formats, les détails et les options).
const NATIVE_FORMAT = { debian: "deb", fedora: "rpm", suse: "rpm", arch: "arch" };

/** AppImage signée : « Signée par l'éditeur ✓ » (nom et empreinte), ou alerte si le fichier ne
 *  correspond plus à sa signature. */
function signatureNote(a) {
  const s = a && a.signature;
  if (!s) return null;
  const d = el("div", "note " + (s.valid ? "sig-ok" : "sig-bad"), t(s.valid ? "sig.ok" : "sig.bad", { n: s.signer || "?" }));
  d.appendChild(el("div", "small mono", s.fingerprint));
  return d;
}

function quickAvailable(a) {
  return !onWindows() && !!state.sys && !!NATIVE_FORMAT[state.sys.family] && !a.is_folder;
}

function renderQuick(a) {
  const ok = quickAvailable(a);
  $("pkg-quick").hidden = !ok;
  $("screen-package").classList.toggle("quick-only", ok && !state.showExpert);
  if (!ok) return;
  const m = a.meta;
  // Logiciel déjà installé : TAMGA refait son fichier d'installation (le garder, l'installer ailleurs).
  const inst = a.source_kind === "installed";
  $("quick-title").textContent = t(inst ? "qi.title" : "quick.title");
  $("quick-install").textContent = inst ? t("qi.make", { h: systemPackageFormat() }) : t("quick.install");
  $("quick-name").textContent = m.name;
  $("quick-version").textContent = m.version + (m.release ? "-" + m.release : "");
  $("quick-summary").textContent = m.summary || "";
  const here = systemPackageFormat();
  // Paquet fait par TAMGA (dossier d'un programme) : pas de « format .tar » qui ne dit rien à personne.
  const made = a.source_kind === "program";
  $("quick-what").textContent = inst ? t("qi.what", { h: here })
    : made ? t("quick.what_made", { h: here })
    : a.format === NATIVE_FORMAT[state.sys.family]
    ? t("quick.what_same", { f: here })
    : t("quick.what_convert", { f: FORMAT_LABEL[a.format] || a.format, h: here });
  const w = $("quick-warnings");
  w.innerHTML = "";
  const sn = signatureNote(a);
  if (sn) w.appendChild(sn);
  // « vérifiez le nom… avant de convertir » : utile seulement sur l'écran complet.
  (a.warnings || []).filter(k => !(made && k === "warn.folder_packaged")).forEach(k => w.appendChild(el("div", "note", tWarn(k))));
  w.hidden = !w.children.length;
  $("quick-more").hidden = !!state.showExpert;
  $("quick-status").hidden = true;
  $("quick-launch").hidden = true;
}

/** « Le lancer » : le programme qui vient d'être installé, depuis son entrée du menu. */
async function launchInstalled(desktop, name) {
  if (!desktop) return;
  try {
    await invoke("launch_installed", { desktop });
    toast(t("launch.started", { n: name || "" }), "success", 3000);
  } catch (e) { toast(errText(e), "warning", 6000); }
}

async function quickInstall() {
  const a = state.analysis;
  if (!a) return;
  $("busy-log").textContent = "";
  $("busy-log").hidden = false;
  busy("quick.busy", a.meta.name);
  const steps = (a.format === NATIVE_FORMAT[state.sys.family] ? [] : ["quick.step_package"]).concat(["quick.step_install"]);
  const ol = $("busy-steps");
  ol.innerHTML = "";
  steps.forEach(k => { const li = el("li", "", t(k)); li.dataset.key = k; ol.appendChild(li); });
  ol.hidden = false;
  let un = null;
  if (TAURI && TAURI.event) un = await TAURI.event.listen("quick-step", ev => {
    let seen = false;
    [...ol.children].forEach(li => {
      if (li.dataset.key === ev.payload) { li.className = "now"; seen = true; } else li.className = seen ? "" : "done";
    });
  });
  let ok = false, msg = "", desktop = "";
  try {
    const r = await invoke("quick_install");
    ok = r.code === 0;
    if (ok && r.desktops && r.desktops.length) desktop = r.desktops[0];
    const prog = (r.programs || []).slice(0, 3).join(", ");
    msg = ok ? t(prog ? "quick.done" : "quick.done_menu", { n: r.name, p: prog }) + (r.converted ? " " + t("quick.kept", { f: r.file }) : "") : t("install.failed");
  } catch (e) { msg = errText(e); }
  if (un) un();
  const log = $("busy-log").textContent.trim().split("\n").slice(-20).join("\n");
  stopBusy();
  $("busy-log").hidden = true;
  show("screen-package");
  const st = $("quick-status");
  st.textContent = msg + (!ok && log ? "\n\n" + log : "");
  st.className = "install-status " + (ok ? "ok" : "bad");
  st.style.whiteSpace = ok ? "" : "pre-wrap";
  st.hidden = false;
  const lb = $("quick-launch");
  lb.dataset.desktop = desktop;
  lb.dataset.name = a.meta.name;
  lb.hidden = !desktop;
  if (typeof Sons !== "undefined") Sons.play(ok ? "success" : "error");
}

/** Logiciel installé, version simple : son fichier d'installation au format de ce système, rangé dans
 *  le dossier proposé (Téléchargements), puis l'écran du résultat. */
async function quickMakeInstalled() {
  const fmt = NATIVE_FORMAT[state.sys && state.sys.family];
  if (!state.analysis || !fmt) return;
  selectTarget(fmt);
  await doConvert(false, true);
}

function showPackageExpert() {
  state.showExpert = true;
  $("screen-package").classList.remove("quick-only");
  $("quick-more").hidden = true;
  const c = document.querySelector("#screen-package .pkg-card");
  if (c) c.scrollIntoView({ behavior: "smooth", block: "start" });
}

// ---------------------------------------------------------------- analyse
async function openFile(path, allowInstaller) {
  busy(allowInstaller ? "install4j.running" : "busy.analyzing", baseName(path));
  try {
    try {
      state.analysis = await invoke("analyze", { path, allowInstaller: allowInstaller === true || settings.installers === "always" });
    } catch (e) {
      // Installateur install4j : TAMGA doit le lancer, avec l'accord de l'utilisateur.
      if (String(e).startsWith("err.install4j_permission") && settings.installers === "ask") {
        stopBusy();
        const kind = (String(e).split(": ")[1] || "install4j").trim();
        if (await askInstallerConsent(path, kind)) return openFile(path, true);
        goHome();
        return;
      }
      if (String(e).startsWith("err.install4j_permission")) throw "err.install4j_disabled";
      throw e;
    }
    state.target = null;
    state.targetChosen = false;
    state.extraDeps = [];
    state.showExpert = false;
    stopBusy();
    renderPackage();
    show("screen-package");
  } catch (e) { showError(e); }
}

/** Clé de traduction avec un nombre : « warn.installed_missing: 4 » → texte avec {n}. */
function tWarn(k) {
  const i = String(k).indexOf(": ");
  return i > 0 && hasT(k.slice(0, i)) ? t(k.slice(0, i), { n: k.slice(i + 2) }) : t(k);
}

/* --- Paquet à partir du dossier d'un programme ----------------------------------------- */
const progfolder = { info: null };

async function openProgFolder() {
  const d = await TAURI.dialog.open({ directory: true, multiple: false, title: t("progfolder.title") });
  if (!d) return;
  busy("busy.analyzing", baseName(d));
  try {
    progfolder.info = await invoke("folder_inspect", { path: d });
  } catch (e) { showError(e); return; }
  stopBusy();
  const i = progfolder.info;
  $("pf-path").textContent = i.path;
  $("pf-stats").textContent = t("progfolder.stats", { n: i.file_count, size: fmtSize(i.size) });
  $("pf-title").value = i.title;
  $("pf-name").value = i.name;
  $("pf-version").value = i.version;
  $("pf-dest").value = i.dest;
  const sel = $("pf-main");
  sel.innerHTML = "";
  i.candidates.forEach(c => { const o = el("option", "", c); o.value = c; sel.appendChild(o); });
  if (!i.candidates.length) { const o = el("option", "", t("progfolder.no_program")); o.value = ""; sel.appendChild(o); }
  $("pf-icon").textContent = i.icon ? t("progfolder.icon_found", { file: i.icon }) : t("progfolder.icon_generated");
  $("pf-menu").checked = true;
  // Version simple d'abord ; « Modifier les informations… » montre le formulaire.
  $("screen-progfolder").classList.add("quick-only");
  const q = $("pfq-main");
  q.innerHTML = "";
  i.candidates.forEach(c => { const o = el("option", "", c); o.value = c; q.appendChild(o); });
  renderProgFolderQuick();
  show("screen-progfolder");
}

function renderProgFolderQuick() {
  const i = progfolder.info;
  if (!i) return;
  $("pfq-name").textContent = $("pf-title").value.trim() || i.title;
  $("pfq-folder").textContent = t("progfolder.folder") + " " + i.path + " — " + t("progfolder.stats", { n: i.file_count, size: fmtSize(i.size) });
  $("pfq-main-row").hidden = i.candidates.length < 2;
  $("pfq-main").value = $("pf-main").value;
  const dest = $("pf-dest").value.trim() || i.dest;
  const main = $("pf-main").value;
  const name = $("pf-name").value.trim() || i.name;
  $("pfq-what").textContent = !main ? t("pfq.what_nomain", { d: dest })
    : $("pf-menu").checked ? t("pfq.what", { d: dest, c: name }) : t("pfq.what_nomenu", { d: dest, c: name });
  $("pfq-install").hidden = onWindows() || !state.sys || !NATIVE_FORMAT[state.sys.family];
}

/** Ce que l'utilisateur a choisi (vide = ce que TAMGA a trouvé). */
function progFolderChoice() {
  return {
    title: $("pf-title").value.trim() || null,
    name: $("pf-name").value.trim() || null,
    version: $("pf-version").value.trim() || null,
    main: $("pf-main").value || null,
    dest: $("pf-dest").value.trim() || null,
    menu: $("pf-menu").checked
  };
}

async function runProgFolder(expert) {
  const i = progfolder.info;
  if (!i) return false;
  const choice = progFolderChoice();
  busy("busy.analyzing", i.title);
  try {
    state.analysis = await invoke("folder_package", { path: i.path, choice });
    state.target = null; state.targetChosen = false; state.extraDeps = [];
    state.showExpert = expert === true;
    stopBusy();
    renderPackage();
    show("screen-package");
    return true;
  } catch (e) { showError(e); return false; }
}

/** « L'installer sur cet ordinateur » : paquet fait depuis le dossier, puis installé (un mot de passe). */
async function progFolderQuickInstall() {
  if (await runProgFolder(false)) await quickInstall();
}

/* --- Installer un programme depuis son code source (ou un script .sh) -------------------- */
// Une case (lien ou dossier), « Lire », puis un bouton « Installer » : tout se fait en une fois, avec un
// seul mot de passe (source_install). « Faire seulement le paquet » garde l'ancien chemin (capture_run →
// écran du paquet). Les commandes devinées sont dans « Options avancées ».
const capture = { guess: null, reading: false };

async function openCapture() {
  capture.guess = null;
  $("cap-form").hidden = true;
  $("cap-status").hidden = true;
  $("cap-go").disabled = true;
  $("cap-install-go").disabled = true;
  show("screen-capture");
  $("cap-input").focus();
}

function capStatus(text, cls) {
  const st = $("cap-status");
  st.hidden = !text;
  st.className = "install-status" + (cls ? " " + cls : "");
  st.textContent = text || "";
}

async function chooseCapture(dir) {
  const p = await TAURI.dialog.open(dir
    ? { directory: true, multiple: false, title: t("capture.choose_dir") }
    : { multiple: false, title: t("capture.choose_file"), filters: [{ name: t("capture.scripts"), extensions: ["sh", "run", "bin"] }, { name: "*", extensions: ["*"] }] });
  if (!p) return;
  $("cap-input").value = p;
  await readSource();
}

/** Lit le lien ou le dossier donné : téléchargement s'il le faut, puis ce que TAMGA a compris. */
async function readSource() {
  const input = $("cap-input").value.trim();
  if (!input) { capStatus(t("source.need_input"), "bad"); $("cap-input").focus(); return; }
  if (capture.reading) return;
  capture.reading = true;
  capture.guess = null;
  $("cap-form").hidden = true;
  $("cap-go").disabled = true;
  $("cap-install-go").disabled = true;
  $("cap-read").disabled = true;
  capStatus(t("source.reading"));
  let un = null;
  if (TAURI && TAURI.event) {
    un = await TAURI.event.listen("source-progress", ev => {
      const p = ev.payload || {};
      capStatus(t(p.key === "source.progress" ? "source.downloading" : p.key === "source.unpack" ? "source.unpacking" : "source.reading") + (p.key === "source.progress" ? " " + p.detail : ""));
    });
  }
  try {
    capture.guess = await invoke("source_open", { input });
    capStatus("");
    fillCapture(capture.guess);
  } catch (e) {
    capStatus(errText(e), "bad");
    if (typeof Sons !== "undefined") Sons.play("error");
  }
  if (un) un();
  $("cap-read").disabled = false;
  capture.reading = false;
}

function fillCapture(g) {
  $("cap-path").textContent = g.path;
  $("cap-kind").textContent = t("capture.kind_" + g.kind);
  $("cap-understood").textContent = t("source.understood", { n: g.name, v: g.version || "?" });
  $("cap-name").value = g.name;
  $("cap-version").value = g.version;
  $("cap-build").value = g.build;
  $("cap-install").value = g.install;
  // Java : pas d'installation à capturer, le .jar fabriqué devient le paquet.
  $("cap-install").closest("label").hidden = !!g.artifact;
  // Outils et bibliothèques qui manquent : installés d'abord.
  const needs = g.needs || [];
  $("cap-needs").hidden = !needs.length;
  $("cap-needs-list").textContent = needs.map(w => needLabel(w.need)).join(", ");
  $("cap-install-needs").checked = true;
  $("cap-missing").hidden = true;
  // Ce que disent INSTALL, README… : commandes, et paquets du système à installer d'abord.
  const list = $("cap-docs-list");
  list.innerHTML = "";
  const docs = [...(g.system_hints || []), ...(g.hints || [])];
  docs.slice(0, 30).forEach(h => list.appendChild(el("li", "", h.file + " : " + h.command)));
  $("cap-docs").hidden = !docs.length;
  // Ce que TAMGA va faire, en mots simples.
  const plan = $("cap-plan");
  plan.innerHTML = "";
  if (needs.length) plan.appendChild(el("li", "", t("source.plan_needs", { n: needs.slice(0, 8).map(w => needLabel(w.need)).join(", ") + (needs.length > 8 ? "…" : "") })));
  if (g.build) plan.appendChild(el("li", "", t("source.plan_build")));
  plan.appendChild(el("li", "", t(g.artifact ? "source.plan_java" : "source.plan_capture")));
  plan.appendChild(el("li", "", t("source.plan_package", { f: systemPackageFormat() })));
  plan.appendChild(el("li", "", t("source.plan_install")));
  // Projet GitHub, GitLab ou Codeberg : TAMGA peut le refaire à chaque nouvelle version.
  const link = $("cap-input").value.trim();
  $("cap-follow-row").hidden = !/^(https:\/\/)?(github\.com|gitlab\.|codeberg\.org)\//.test(link);
  $("cap-follow").checked = true;
  $("cap-form").hidden = false;
  syncCaptureGo();
}

/** « .deb », « .rpm »… : le format des paquets de ce système. */
function systemPackageFormat() {
  const s = state.sys;
  return (s && { debian: ".deb", fedora: ".rpm", suse: ".rpm", arch: ".pkg.tar.zst" }[s.family]) || "";
}

/** Un besoin de fabrication, en court : « gtk+-3.0 », « cmake », « Qt6 (CMake) ». */
function needLabel(n) {
  if (!n) return "";
  if (n.type === "tool") return String(n.name).split("|")[0];
  if (n.type === "cmake") return n.name + " (CMake)";
  if (n.type === "library") return "lib" + n.name;
  return n.name;
}

function syncCaptureGo() {
  const g = capture.guess;
  const install = g && g.artifact ? $("cap-build").value.trim() : $("cap-install").value.trim();
  const ok = !!g && !!install && !!$("cap-name").value.trim();
  $("cap-go").disabled = !ok;
  $("cap-install-go").disabled = !ok;
}

const SOURCE_STEPS = ["source.step_needs", "source.step_build", "source.step_capture", "source.step_package", "source.step_install"];

/** « Installer » : tout en une fois, un seul mot de passe. Les étapes s'affichent en mots simples,
 *  les lignes des commandes dans « Détails ». */
async function installSource() {
  const g = capture.guess;
  if (!g) return;
  const name = $("cap-name").value.trim();
  $("busy-log").textContent = "";
  $("busy-log").hidden = false;
  busy("source.busy", name);
  // Étapes prévues : celles qui serviront pour ce projet.
  const steps = SOURCE_STEPS.filter(k => (k !== "source.step_needs" || (g.needs || []).length) && (k !== "source.step_build" || $("cap-build").value.trim()) && (k !== "source.step_capture" || !g.artifact));
  const ol = $("busy-steps");
  ol.innerHTML = "";
  steps.forEach(k => { const li = el("li", "", t(k)); li.dataset.key = k; ol.appendChild(li); });
  ol.hidden = false;
  const mark = key => {
    let seen = false;
    [...ol.children].forEach(li => {
      if (li.dataset.key === key) { li.className = "now"; seen = true; }
      else li.className = seen ? "" : "done";
    });
  };
  let un = null;
  if (TAURI && TAURI.event) un = await TAURI.event.listen("source-step", ev => mark((ev.payload || {}).key));
  try {
    const r = await invoke("source_install", {
      guess: g,
      choices: { name, version: $("cap-version").value.trim(), build: $("cap-build").value.trim(), install: $("cap-install").value.trim() }
    });
    if (un) un();
    [...ol.children].forEach(li => { li.className = "done"; });
    stopBusy();
    $("busy-log").hidden = true;
    show("screen-capture");
    const prog = (r.programs || []).slice(0, 3).join(", ");
    let msg = t(prog ? "source.done" : "source.done_menu", { n: r.name, v: r.version, p: prog, f: r.file });
    // « Le refaire à chaque nouvelle version » : le projet est suivi (déjà installé à cette version).
    if (!$("cap-follow-row").hidden && $("cap-follow").checked) {
      try {
        const fa = await invoke("follow_add", { input: $("cap-input").value.trim(), package: null, key: null, name: null, installed: r.version, code: true });
        msg += " " + t("source.followed", { n: fa.item.id });
      } catch (e) { msg += " " + followErr(e); }
    }
    capStatus(msg, "ok");
    if (typeof Sons !== "undefined") Sons.play("success");
  } catch (e) {
    if (un) un();
    const log = $("busy-log").textContent.trim().split("\n").slice(-25).join("\n");
    $("busy-log").hidden = true;
    showError(e);
    if (log) $("error-detail").textContent = ($("error-detail").textContent ? $("error-detail").textContent + "\n\n" : "") + log;
  }
}

async function runCapture() {
  const g = capture.guess;
  if (!g) return;
  $("busy-log").textContent = "";
  $("busy-log").hidden = false;
  busy("busy.capturing", $("cap-name").value.trim());
  // Java : TAMGA fabrique le .jar, puis l'ouvre comme n'importe quel .jar (assistant Java).
  if (g.artifact) {
    try {
      const jar = await invoke("capture_build_artifact", { workdir: g.workdir, build: $("cap-build").value.trim(), pattern: g.artifact });
      $("busy-log").hidden = true;
      stopBusy();
      openFile(jar);
    } catch (e) {
      $("busy-log").hidden = true;
      const log = $("busy-log").textContent.trim().split("\n").slice(-25).join("\n");
      showError(e);
      if (log) $("error-detail").textContent = ($("error-detail").textContent ? $("error-detail").textContent + "\n\n" : "") + log;
    }
    return;
  }
  try {
    state.analysis = await invoke("capture_run", {
      workdir: g.workdir, build: $("cap-build").value.trim(), install: $("cap-install").value.trim(),
      name: $("cap-name").value.trim(), version: $("cap-version").value.trim(),
      installNeeds: $("cap-install-needs").checked, needs: (g.needs || []).map(w => w.need),
      pythonRequires: g.kind === "python" ? (g.python_requires || []) : []
    });
    $("busy-log").hidden = true;
    state.target = null; state.targetChosen = false; state.extraDeps = [];
    stopBusy();
    renderPackage();
    show("screen-package");
  } catch (e) {
    $("busy-log").hidden = true;
    const log = $("busy-log").textContent.trim().split("\n").slice(-25).join("\n");
    showError(e);
    // Ce que l'installation a affiché : pour comprendre ce qui n'a pas marché.
    if (log) $("error-detail").textContent = ($("error-detail").textContent ? $("error-detail").textContent + "\n\n" : "") + log;
  }
}

/* --- Guide : toutes les fonctions, de la plus facile à la plus technique ----------------- */
// Chaque fonction : niveau, système (linux, win, ou les deux), et le bouton qui y mène. Les textes sont
// dans les traductions : guide.<id>.t (titre), guide.<id>.w (à quoi ça sert), guide.<id>.h (comment faire).
const GUIDE = [
  { id: "install", level: "easy", os: "linux", open: "dropzone" },
  { id: "convert", level: "easy", os: "linux", open: "dropzone" },
  { id: "follow", level: "easy", os: "linux", open: "btn-open-follow" },
  { id: "appimages", level: "easy", os: "linux", open: "btn-open-appimages" },
  { id: "multi", level: "easy", os: "linux", open: "btn-open-multi" },
  { id: "port", level: "easy", os: "win", open: "btn-open-port" },
  { id: "settings", level: "easy", os: "both", open: "btn-settings" },
  { id: "source", level: "medium", os: "linux", open: "btn-open-capture" },
  { id: "installed", level: "medium", os: "linux", open: "btn-open-installed" },
  { id: "wininstalled", level: "medium", os: "win", open: "btn-open-wininstalled" },
  { id: "progfolder", level: "medium", os: "linux", open: "btn-open-progfolder" },
  { id: "winfolder", level: "medium", os: "win", open: "btn-open-winfolder" },
  { id: "java", level: "medium", os: "both", open: "btn-open-wizard" },
  { id: "system", level: "medium", os: "linux", open: "btn-open-follow" },
  { id: "verbose", level: "medium", os: "both", open: "settings-advanced" },
  { id: "winprog", level: "expert", os: "both", open: "btn-open-winprog" },
  { id: "winconvert", level: "expert", os: "win", open: "btn-open-winconvert" },
  { id: "buildfolder", level: "expert", os: "linux", open: "btn-open-build-folder" },
  { id: "discburn", level: "easy", os: "both", open: "btn-open-disc-burn" },
  { id: "discisob", level: "easy", os: "both", open: "btn-open-disc-isob" },
  { id: "disccda", level: "easy", os: "both", open: "btn-open-disc-cda" },
  { id: "discdvdv", level: "easy", open: "btn-open-disc-dvdv" },
  { id: "disccover", level: "easy", os: "both", open: "btn-open-disc-cover" },
  { id: "disciso", level: "easy", os: "both", open: "btn-open-disc-iso" },
  { id: "discerase", level: "easy", os: "both", open: "btn-open-disc-era" },
  { id: "disccopy", level: "easy", os: "both", open: "btn-open-disc-copy" },
  { id: "discconv", level: "easy", os: "both", open: "btn-open-disc-conv" },
  { id: "usb", level: "easy", os: "both", open: "btn-open-usb" },
  { id: "options", level: "expert", os: "both", open: null },
  { id: "cli", level: "expert", os: "both", open: null }
];

function openGuide() {
  renderGuide();
  show("screen-guide");
  window.scrollTo(0, 0);
}

function renderGuide() {
  const body = $("guide-body");
  body.innerHTML = "";
  const os = onWindows() ? "win" : "linux";
  [["easy", "guide.level_easy"], ["medium", "guide.level_medium"], ["expert", "guide.level_expert"]].forEach(([level, key]) => {
    const items = GUIDE.filter(g => g.level === level && (g.os === "both" || g.os === os));
    if (!items.length) return;
    const card = el("div", "card guide-level");
    const h = el("h3", "");
    h.appendChild(el("span", "guide-dot " + level, ""));
    h.appendChild(el("span", "", t(key)));
    card.appendChild(h);
    card.appendChild(el("p", "small muted", t(key + "_hint")));
    const list = el("div", "guide-items");
    items.forEach(g => {
      const it = el("div", "guide-item");
      it.appendChild(el("h4", "", t("guide." + g.id + ".t")));
      it.appendChild(el("p", "", t("guide." + g.id + ".w")));
      it.appendChild(el("p", "guide-how", t("guide." + g.id + ".h")));
      if (g.open) {
        const b = el("button", "btn small", t("guide.open"));
        b.type = "button";
        b.addEventListener("click", () => guideOpen(g.open));
        it.appendChild(b);
      }
      list.appendChild(it);
    });
    card.appendChild(list);
    body.appendChild(card);
  });
}

function guideOpen(target) {
  if (target === "dropzone") { goHome(); $("dropzone").focus(); $("dropzone").click(); return; }
  if (target === "settings-advanced") { openSettings("set-sec-advanced"); return; }
  const b = $(target);
  if (b) { goHome(); b.click(); }
}

/* --- Mes AppImage : trouver, vérifier, mettre à jour ------------------------------------- */
// Une ligne par AppImage : son état en mots simples et un bouton. Après une mise à jour, l'ancienne
// version reste de côté : « Lancer pour essayer », « Supprimer l'ancienne version » (Corbeille),
// « Revenir à l'ancienne ».
const ai = { view: null, checks: {}, busy: null, launched: {} };

async function openAppImages() {
  ai.checks = {};
  aiStatus("");
  show("screen-appimages");
  await loadAppImages();
  // Première visite : les nouvelles versions sont cherchées tout de suite.
  if (ai.view && ai.view.items.length) checkAppImages();
}

function aiStatus(text, cls) {
  const st = $("ai-status");
  st.hidden = !text;
  st.className = "install-status" + (cls ? " " + cls : "");
  st.textContent = text || "";
}

async function loadAppImages() {
  try { ai.view = await invoke("appimages_list"); } catch (e) { ai.view = { items: [], folders: [], added: [], auto_remove_old: false }; aiStatus(errText(e), "bad"); }
  renderAppImages();
}

async function checkAppImages() {
  $("ai-check").disabled = true;
  aiStatus(t("ai.checking"));
  try {
    const list = await invoke("appimages_check", {});
    list.forEach(c => { ai.checks[c.path] = c; });
    const n = list.filter(c => c.status === "available").length;
    aiStatus(n ? t("ai.found_n", { n }) : t("ai.all_up_to_date"), n ? "" : "ok");
  } catch (e) { aiStatus(errText(e), "bad"); }
  $("ai-check").disabled = false;
  renderAppImages();
}

function renderAppImages() {
  const v = ai.view || { items: [], folders: [], added: [] };
  const box = $("ai-list");
  box.innerHTML = "";
  $("ai-count").textContent = v.items.length ? "(" + v.items.length + ")" : "";
  if (!v.items.length) box.appendChild(el("li", "muted", t("ai.none")));
  v.items.forEach(a => {
    const c = ai.checks[a.path];
    const li = el("li", "installed-item follow-item");
    const top = el("div", "installed-top");
    top.appendChild(el("span", "installed-name", a.name));
    if (ai.busy === a.path) top.appendChild(el("span", "chip estimated", t("ai.updating")));
    else if (c && c.status === "available") top.appendChild(el("span", "chip available", t("ai.new_version", { v: c.version || "" })));
    else if (c && c.status === "up_to_date") top.appendChild(el("span", "chip installed", t("follow.up_to_date")));
    else if (!a.source || (c && c.status === "no_source")) top.appendChild(el("span", "chip missing", t("ai.no_source")));
    else if (c && c.status === "error") top.appendChild(el("span", "chip missing", t("follow.error")));
    if (a.signer_fp) { const sc = el("span", "chip installed", t("sig.chip")); sc.title = (a.signer || "") + "\n" + a.signer_fp; top.appendChild(sc); }
    li.appendChild(top);
    li.appendChild(el("div", "small muted", (a.version ? t("ai.version", { v: a.version }) + " · " : "") + a.path));
    if (c && c.status === "error" && c.error) li.appendChild(el("div", "small follow-err", errText(c.error)));
    const act = el("div", "follow-actions");
    const btn = (key, cls, fn, title) => { const b = el("button", "btn small " + (cls || ""), t(key)); b.type = "button"; b.disabled = !!ai.busy; if (title) b.title = t(title); b.addEventListener("click", fn); act.appendChild(b); return b; };
    if (c && c.status === "available") btn("ai.update", "primary", () => updateAppImage(a.path));
    if (a.backup) {
      li.appendChild(el("div", "small ai-note", t(ai.launched[a.path] ? "ai.old_kept_tried" : "ai.old_kept")));
      btn("ai.try", "", () => launchAppImage(a.path));
      btn("ai.remove_old", "", () => removeOldAppImage(a.path), "ai.remove_old_hint");
      btn("ai.restore", "ghost", () => restoreAppImage(a.path));
    }
    if (!a.source) {
      // Une AppImage qui ne dit pas où paraissent ses mises à jour : l'adresse de son projet GitHub.
      const b = btn("ai.where", "ghost", () => { form.hidden = !form.hidden; if (!form.hidden) input.focus(); });
      b.title = t("ai.where_hint");
      const form = el("div", "ai-source");
      form.hidden = true;
      const input = el("input", "mono");
      input.type = "text"; input.spellcheck = false; input.placeholder = "https://github.com/…";
      const ok = el("button", "btn small", t("ai.where_save"));
      ok.type = "button";
      ok.addEventListener("click", async () => {
        try {
          await invoke("appimage_set_source", { path: a.path, url: input.value.trim() });
          await loadAppImages();
          const list = await invoke("appimages_check", { paths: [a.path] });
          list.forEach(x => { ai.checks[x.path] = x; });
          renderAppImages();
        } catch (e) { toast(errText(e), "warning"); }
      });
      form.appendChild(input);
      form.appendChild(ok);
      li.appendChild(act);
      li.appendChild(form);
    } else li.appendChild(act);
    box.appendChild(li);
  });
  const avail = v.items.filter(a => ai.checks[a.path] && ai.checks[a.path].status === "available");
  $("ai-all").disabled = !!ai.busy || !avail.length;
  // Dossiers regardés (ceux ajoutés peuvent être retirés).
  const fl = $("ai-folders");
  fl.innerHTML = "";
  (v.folders || []).forEach(f => {
    const li = el("li", "", f.path);
    if (f.why === "added") {
      const r = el("button", "btn small ghost", t("ai.remove_folder"));
      r.type = "button";
      r.addEventListener("click", async () => { await invoke("appimages_settings", { removeFolder: f.path }); await loadAppImages(); });
      li.appendChild(r);
    } else if (f.why === "appimagelauncher") li.title = "AppImageLauncher";
    fl.appendChild(li);
  });
  $("ai-auto-remove").checked = !!v.auto_remove_old;
}

async function updateAppImage(path) {
  if (ai.busy) return;
  ai.busy = path;
  renderAppImages();
  const a = ai.view.items.find(x => x.path === path) || { name: path };
  aiStatus(t("ai.downloading", { n: a.name }));
  let un = null;
  if (TAURI && TAURI.event) un = await TAURI.event.listen("appimage-progress", ev => {
    const p = ev.payload || {};
    if (p.path === path && p.total) aiStatus(t("ai.downloading", { n: a.name }) + " " + Math.floor(p.done * 100 / p.total) + " %");
  });
  try {
    await invoke("appimage_update", { path });
    if (un) un();
    ai.busy = null;
    await loadAppImages();
    ai.checks[path] = { path, status: "up_to_date" };
    aiStatus(t("ai.updated", { n: a.name }), "ok");
    if (typeof Sons !== "undefined") Sons.play("success");
  } catch (e) {
    if (un) un();
    ai.busy = null;
    aiStatus(a.name + " : " + errText(e), "bad");
    if (typeof Sons !== "undefined") Sons.play("error");
  }
  renderAppImages();
}

async function updateAllAppImages() {
  const v = ai.view || { items: [] };
  for (const a of v.items.filter(x => ai.checks[x.path] && ai.checks[x.path].status === "available")) {
    await updateAppImage(a.path);
  }
}

async function launchAppImage(path) {
  aiStatus(t("ai.launching"));
  try {
    const ok = await invoke("appimage_launch", { path });
    ai.launched[path] = ok;
    await loadAppImages();
    const a = ai.view.items.find(x => x.path === path);
    aiStatus(t(ok ? (a && a.backup ? "ai.started" : "ai.started_cleaned") : "ai.not_started"), ok ? "ok" : "bad");
  } catch (e) { aiStatus(errText(e), "bad"); }
  renderAppImages();
}

async function removeOldAppImage(path) {
  try { await invoke("appimage_remove_old", { path }); aiStatus(t("ai.old_trashed"), "ok"); } catch (e) { aiStatus(errText(e), "bad"); }
  await loadAppImages();
}

async function restoreAppImage(path) {
  try { await invoke("appimage_restore", { path }); aiStatus(t("ai.restored"), "ok"); } catch (e) { aiStatus(errText(e), "bad"); }
  delete ai.checks[path];
  await loadAppImages();
}

async function addAppImageFolder() {
  const d = await TAURI.dialog.open({ directory: true, multiple: false, title: t("ai.add_folder") });
  if (!d) return;
  await invoke("appimages_settings", { addFolder: d });
  await loadAppImages();
}

/* --- Installer plusieurs paquets d'un coup (le dossier DEBS de LibreOffice…) ---------- */
const multi = { view: null, running: false };

async function openMulti(paths) {
  $("multi-status").hidden = true;
  $("multi-log-box").hidden = true;
  show("screen-multi");
  if (paths && paths.length) await gatherMulti(paths);
  else { multi.view = null; multi.done = false; renderMulti(); }
}

async function chooseMultiFolder() {
  const d = await TAURI.dialog.open({ directory: true, multiple: false, title: t("multi.folder") });
  if (d) await gatherMulti([d]);
}

async function chooseMultiFiles() {
  const f = await TAURI.dialog.open({
    multiple: true, title: t("multi.files"),
    filters: [{ name: t("multi.filter"), extensions: ["deb", "rpm", "zst", "xz", "gz", "tgz", "txz", "bz2", "zip", "tar", "sh", "AppImage"] }]
  });
  if (f) await gatherMulti(Array.isArray(f) ? f : [f]);
}

async function gatherMulti(paths) {
  multi.done = false;
  $("multi-status").hidden = true;
  $("multi-log-box").hidden = true;
  const box = $("multi-list");
  box.innerHTML = "";
  box.appendChild(el("li", "muted", t("multi.searching")));
  $("multi-go").disabled = true;
  try {
    multi.view = await invoke("multi_gather", { paths });
  } catch (e) {
    multi.view = null;
    box.innerHTML = "";
    box.appendChild(el("li", "note", errText(e)));
    return;
  }
  renderMulti();
}

/** Texte d'une erreur : clé de traduction (« err.xxx: détail ») ou message brut. */
function errText(e) {
  const raw = String(e && e.message ? e.message : e);
  const key = raw.split(/[\s:]/)[0];
  return key.startsWith("err.") && hasT(key) ? t(key) : raw;
}

function renderMulti() {
  const box = $("multi-list");
  box.innerHTML = "";
  const v = multi.view;
  const items = v ? v.items : [];
  $("multi-count").textContent = v ? t("multi.count", { n: items.length }) : "";
  if (!v) box.appendChild(el("li", "muted", t("multi.empty")));
  else if (!items.length) box.appendChild(el("li", "note", t("err.multi_none")));
  const target = v && v.target ? (FORMAT_LABEL[v.target] || v.target) : "";
  items.forEach(i => {
    const li = el("li", "installed-item multi-item");
    const top = el("div", "installed-top");
    top.appendChild(el("span", "installed-name", i.name));
    top.appendChild(el("span", "muted small mono", i.version));
    if (i.convert) top.appendChild(el("span", "chip estimated", t("multi.will_convert", { fmt: target })));
    top.appendChild(el("span", "installed-size muted small", fmtSize(i.size) + " · " + archShort(i.arch)));
    li.appendChild(top);
    li.appendChild(el("div", "small muted installed-sum mono", i.file_name));
    box.appendChild(li);
  });
  const sk = $("multi-skipped");
  sk.hidden = !(v && v.skipped && v.skipped.length);
  if (!sk.hidden) sk.textContent = t("multi.skipped", { n: v.skipped.length });
  if (v && !v.target) { box.appendChild(el("li", "note", t("err.install_not_here"))); }
  // Déjà installés : pas de deuxième installation des mêmes paquets par erreur.
  $("multi-go").disabled = !(v && v.target && items.length) || multi.running || !!multi.done;
  $("multi-go").textContent = items.length ? t("multi.go_n", { n: items.length }) : t("multi.go");
}

async function runMulti() {
  if (!multi.view || multi.running) return;
  multi.running = true;
  $("busy-log").textContent = "";
  $("busy-log").hidden = false;
  busy("busy.installing", t("multi.count", { n: multi.view.items.length }));
  let ok = false, msg = "";
  try {
    const res = await invoke("multi_install");
    ok = res.code === 0;
    multi.done = ok;
    msg = ok ? t("multi.done", { n: multi.view.items.length }) : t("install.failed");
  } catch (e) {
    msg = errText(e);
  }
  multi.running = false;
  stopBusy();
  $("busy-log").hidden = true;
  const st = $("multi-status");
  st.textContent = msg;
  st.className = "install-status " + (ok ? "ok" : "bad");
  st.hidden = false;
  $("multi-log").textContent = $("busy-log").textContent;
  $("multi-log-box").hidden = !$("multi-log").textContent;
  renderMulti();
  show("screen-multi");
  if (!ok && typeof Sons !== "undefined") Sons.play("error");
}

/* --- Logiciels déjà installés : TAMGA refait leur fichier d'installation -------------- */
const installed = { list: null, loading: false };

async function openInstalledScreen() {
  show("screen-installed");
  $("installed-search").value = "";
  if (!installed.list && !installed.loading) {
    installed.loading = true;
    $("installed-list").innerHTML = "";
    $("installed-list").appendChild(el("li", "muted", t("installed.loading")));
    try {
      if (onWindows()) {
        // Windows : la liste « Applications » ; un programme → l'assistant Windows sur son dossier.
        const apps = await invoke("win_installed_list");
        installed.list = { manager: "windows", items: apps.map(a => ({
          id: a.id, name: a.name, version: a.version, arch: "", summary: a.publisher, size: a.size,
          app: !!a.location, location: a.location, main_exe: a.main_exe
        })) };
      } else {
        installed.list = await invoke("installed_list");
      }
    } catch (e) {
      installed.list = { manager: null, items: [] };
      console.warn("installed_list", e);
    }
    installed.loading = false;
  }
  renderInstalled();
  $("installed-search").focus();
}

function renderInstalled() {
  const box = $("installed-list");
  box.innerHTML = "";
  const l = installed.list;
  if (!l) return;
  if (!l.manager && !l.items.length) {
    box.appendChild(el("li", "note", t(onWindows() ? "installed.none" : "installed.no_manager")));
    $("installed-count").textContent = "";
    $("installed-more").hidden = true;
    return;
  }
  const q = $("installed-search").value.trim().toLowerCase();
  const appsOnly = $("installed-apps").checked && !q && !onWindows();
  const items = l.items.filter(i => (!appsOnly || i.app) && (!q || i.name.toLowerCase().includes(q) || (i.summary || "").toLowerCase().includes(q)));
  $("installed-count").textContent = t("installed.count", { n: items.length, total: l.items.length });
  const MAX = 300;
  items.slice(0, MAX).forEach(i => {
    const li = el("li", "installed-item");
    li.tabIndex = 0;
    li.setAttribute("role", "button");
    const top = el("div", "installed-top");
    top.appendChild(el("span", "installed-name", i.name));
    top.appendChild(el("span", "muted small mono", i.version));
    if (i.app && !onWindows()) top.appendChild(el("span", "chip installed", t("installed.in_menu")));
    if (onWindows() && !i.location) top.appendChild(el("span", "chip skipped", t("installed.no_folder")));
    top.appendChild(el("span", "installed-size muted small", fmtSize(i.size) + (i.arch ? " · " + archShort(i.arch) : "")));
    li.appendChild(top);
    if (i.summary) li.appendChild(el("div", "small muted installed-sum", i.summary));
    const go = () => {
      if (!onWindows()) return openInstalled(i);
      if (!i.location) { toast(t("installed.no_folder_hint")); return; }
      openWinWizard(i.location, i.main_exe);
    };
    li.addEventListener("click", go);
    li.addEventListener("keydown", ev => { if (ev.key === "Enter" || ev.key === " ") { ev.preventDefault(); go(); } });
    box.appendChild(li);
  });
  if (!items.length) box.appendChild(el("li", "muted", t("installed.none")));
  $("installed-more").hidden = items.length <= MAX;
  $("installed-more").textContent = t("installed.more", { n: items.length - MAX });
}

async function openInstalled(i) {
  busy("busy.installed", i.name + " " + i.version);
  try {
    state.analysis = await invoke("analyze_installed", { id: i.id });
    state.target = null;
    state.targetChosen = false;
    state.extraDeps = [];
    state.showExpert = false;
    stopBusy();
    renderPackage();
    show("screen-package");
  } catch (e) { showError(e); }
}

function renderPackage() {
  const a = state.analysis;
  if (!a) return;
  renderQuick(a);
  const m = a.meta;
  $("pkg-name").textContent = m.name;
  $("pkg-version").textContent = (m.epoch ? m.epoch + ":" : "") + m.version + (m.release ? "-" + m.release : "");
  $("pkg-summary").textContent = m.summary || "";
  $("pkg-format").textContent = FORMAT_LABEL[a.format] || a.format;
  $("pkg-arch").textContent = m.arch;
  $("pkg-files").textContent = a.file_count;
  $("pkg-size").textContent = fmtSize(a.installed_size);
  $("pkg-libs").textContent = Object.keys(a.elf.needed || {}).length;
  $("pkg-glibc").textContent = a.elf.glibc || "—";
  $("pkg-scripts").textContent = a.has_scripts ? t("pkg.yes") : t("pkg.no");

  const w = $("pkg-warnings");
  w.innerHTML = "";
  const sn = signatureNote(a);
  if (sn) w.appendChild(sn);
  (a.warnings || []).forEach(k => w.appendChild(el("div", "note", tWarn(k))));
  w.hidden = !w.children.length;

  const list = $("pkg-file-list");
  list.innerHTML = "";
  a.files_preview.forEach(f => list.appendChild(el("li", "", f)));
  if (a.file_count > a.files_preview.length) list.appendChild(el("li", "", "… (+" + (a.file_count - a.files_preview.length) + ")"));

  // Cibles
  // Nouveau paquet : jamais de réparation sans l'avoir choisie (même si le format choisi avant est le sien).
  if (state.targetsFor !== a.path) {
    state.targetsFor = a.path;
    if (state.repair || isRepair(a, state.target)) state.target = null;
    state.repair = false;
    state.repairBumped = false;
  }
  const box = $("targets");
  box.innerHTML = "";
  TARGETS.forEach(tg => {
    const b = el("button", "target");
    b.type = "button";
    b.dataset.id = tg.id;
    b.appendChild(el("div", "target-ext", tg.ext));
    const off = a.targets ? !a.targets.includes(tg.id) : tg.id === a.format;
    const desc = off ? t("same_format")
      : a.source_kind === "installed" && tg.id === a.format ? t("installed.same")
      : isRepair(a, tg.id) ? t("repair.desc") : t(tg.desc);
    b.appendChild(el("div", "target-desc", desc));
    b.disabled = off;
    b.addEventListener("click", () => selectTarget(tg.id, true));
    box.appendChild(b);
  });
  if (!state.target) {
    // Par défaut : le format de cette machine, sinon le premier possible.
    const fam = state.sys && state.sys.family;
    const pref = { debian: "deb", fedora: "rpm", suse: "rpm", arch: "arch" }[fam];
    const same = a.source_kind && a.source_kind !== "package" ? null : a.format;
    state.target = (pref && pref !== same) ? pref : TARGETS.find(x => x.id !== same).id;
  }
  selectTarget(state.target);

  $("opt-scripts-row").hidden = !a.has_scripts;
  // Programme livré avec son propre Java : rien à inclure.
  $("opt-java-row").hidden = !m.java || m.java.bundled;
  // Programme Java dans le paquet : on propose de le récupérer en un seul .jar.
  const ja = a.java_app;
  $("pkg-java").hidden = !ja;
  if (ja) $("pkg-java-detail").textContent = t("javaout.detail", { n: ja.classpath.length, v: ja.min_version });
  if (state.javaResultFor !== a.path) $("pkg-java-result").hidden = true;
  $("opt-scripts").checked = false;
  $("edit-name").value = m.name;
  $("edit-version").value = m.version;
  $("edit-release").value = m.release || "";
  $("edit-license").value = m.license || "";
  $("edit-summary").value = m.summary || "";
  $("edit-maintainer").value = m.maintainer || "";
  $("edit-url").value = m.url || "";
  fillArch(m.arch);
  $("opt-bump").checked = false;
  state.releaseBeforeBump = null;
  $("opt-fixperms").checked = false;
  state.releaseBeforeBump = null;
  // Dossier de construction, programme Java, installateur : tous les formats sont possibles.
  if (a.source_kind && a.source_kind !== "package") {
    $("pkg-format").textContent = a.source_kind === "installed"
      ? t("source.installed", { fmt: FORMAT_LABEL[a.format] || a.format })
      : a.source_kind === "program" ? t("source.program")
      : a.source_kind === "captured" ? t("source.captured")
      : t({ folder: "folder.label", jar: "source.jar", install4j: "source.install4j", izpack: "source.izpack" }[a.source_kind] || "folder.label");
    document.querySelectorAll("#targets .target").forEach(b => {
      b.disabled = false;
      const tg = TARGETS.find(x => x.id === b.dataset.id);
      b.querySelector(".target-desc").textContent = t(tg.desc);
    });
    if (a.suggested && !state.targetChosen) selectTarget(a.suggested);
  }
}

// Architecture (type de processeur) du paquet créé.
const ARCHES = ["x86_64", "aarch64", "i686", "armv7", "riscv64", "ppc64le", "s390x", "noarch"];
function fillArch(current) {
  const sel = $("edit-arch");
  sel.innerHTML = "";
  const auto = el("option", "", t("edit.arch_auto", { arch: current || "?" }));
  auto.value = "auto";
  sel.appendChild(auto);
  ARCHES.forEach(a => { const o = el("option", "", t("arch." + a)); o.value = a; sel.appendChild(o); });
  // Nouveau paquet : on repart de son architecture ; même paquet : on garde la machine choisie.
  if (state.analysis && state.machineFor !== state.analysis.path) state.machine = null;
  sel.value = state.machine ? state.machine.opt.arch : "auto";
  archWarn();
  renderMachineChoice();
}

/* --- Machine visée (galerie des machines) ---------------------------------------------- */
/** Ce que montre « Machine où le paquet sera installé » sur l'écran du paquet. */
function renderMachineChoice() {
  const span = $("pkg-machine");
  if (!span || !state.analysis) return;
  if (state.machine) { span.textContent = machineLabel(state.machine.m, state.machine.opt); return; }
  const a = $("edit-arch").value;
  span.textContent = a && a !== "auto"
    ? t("machines.chosen_arch", { arch: archNames(a) })
    : t("machines.package_arch", { arch: archNames(canonArch(state.analysis.meta.arch)) });
}

function chooseMachine() {
  if (!state.analysis) return;
  const elf = state.analysis.elf || {};
  openMachinePicker({
    programs: elf.machine || null,
    javaBundle: javaBundle() && !elf.machine,
    current: state.machine ? { id: state.machine.m.id } : null,
    onPick: (m, opt) => {
      state.machine = { m, opt };
      state.machineFor = state.analysis.path;
      $("edit-arch").value = opt.arch;
      archWarn();
      renderMachineChoice();
    }
  });
}

/** Assistant Java : machine visée pour les paquets Linux (le Java inclus est le sien). */
function renderWizardMachine() {
  const row = $("wiz-machine-row");
  if (!row) return;
  row.hidden = wizard.mode === "win" || onWindows() || !$("wiz-java-include").checked;
  const host = canonArch((state.sys && state.sys.arch) || "x86_64");
  $("wiz-machine").textContent = wizard.machine
    ? machineLabel(wizard.machine.m, wizard.machine.opt)
    : t("machines.this_computer", { arch: archNames(host) });
}

function chooseWizardMachine() {
  openMachinePicker({
    programs: null,
    javaBundle: true,
    current: wizard.machine ? { id: wizard.machine.m.id } : null,
    onPick: (m, opt) => { wizard.machine = { m, opt }; renderWizardMachine(); }
  });
}

/** Architecture choisie ≠ processeur des programmes du paquet : on prévient tout de suite. */
function archWarn() {
  const w = $("edit-arch-warn");
  const chosen = $("edit-arch").value;
  const machine = state.analysis && state.analysis.elf && state.analysis.elf.machine;
  const wrong = !!machine && chosen !== "auto" && chosen !== machine;
  w.hidden = !wrong;
  // « x86_64 / amd64 » : les deux noms, sans l'explication qui suit le tiret.
  if (wrong) w.textContent = t("edit.arch_warn", { machine: t("arch." + machine).split(" — ")[0] });
}

/** Nom du fichier qui sera créé (architecture choisie comprise : …_arm64.deb, ….aarch64.rpm…). */
function outputName() {
  return invoke("default_output", { format: state.target, meta: metaOverride(), compression: compression(), javaBundle: javaBundle() });
}

/** Révision + 1 : « 3 » → « 4 », « 1ubuntu2 » → « 2ubuntu2 », « » → « 1 » (comme le moteur). */
function bumpRelease(r) {
  r = String(r || "").trim();
  if (!r) return "1";
  const m = r.match(/^(\d+)(.*)$/);
  return m ? String(Number(m[1]) + 1) + m[2] : r + ".1";
}

/** Même format qu'un paquet .deb, .rpm ou Arch ouvert : c'est une réparation (dépendances oubliées). */
function isRepair(a, id) {
  return !!a && (!a.source_kind || a.source_kind === "package") && id === a.format && ["deb", "rpm", "arch"].includes(id);
}

function selectTarget(id, byUser) {
  const was = state.repair;
  state.target = id;
  state.repair = isRepair(state.analysis, id);
  // Réparer : la révision augmente (le paquet réparé remplace celui qui est installé) ; elle se voit
  // et se corrige dans « Modifier les informations ».
  if (state.repair !== !!was) {
    const bump = $("opt-bump");
    if (state.repair && !bump.checked) { bump.checked = true; bump.dispatchEvent(new Event("change")); state.repairBumped = true; }
    else if (!state.repair && state.repairBumped) { bump.checked = false; bump.dispatchEvent(new Event("change")); state.repairBumped = false; }
  }
  $("repair-note").hidden = !state.repair;
  if (byUser) state.targetChosen = true;
  document.querySelectorAll(".target").forEach(b => b.classList.toggle("selected", b.dataset.id === id));
  fillDistros();
  fillCompression();
  $("snapmode-row").hidden = id !== "snap";
}

function fillCompression(row, sel, target) {
  row = row || $("compression-row");
  sel = sel || $("compression");
  target = target || state.target;
  const opts = COMPRESSIONS[target];
  row.hidden = !opts;
  if (!opts) return;
  const prev = sel.value;
  sel.innerHTML = "";
  opts.forEach(([v, label]) => {
    const o = el("option", "", label);
    o.value = v;
    sel.appendChild(o);
  });
  if (opts.some(o => o[0] === prev)) sel.value = prev;
}

function compression() {
  return COMPRESSIONS[state.target] ? $("compression").value : null;
}

function canInstall(fmt) {
  return state.installable.includes(fmt) && archFitsHere();
}

/** Architecture choisie à la main : installable sur cet ordinateur seulement si c'est la sienne. */
function archFitsHere() {
  const a = $("edit-arch").value;
  if (!a || a === "auto" || a === "noarch") return true;
  let host = state.sys && state.sys.arch;
  if (host === "arm") host = "armv7";
  return !host || a === host;
}

function fillDistros(sel, target) {
  sel = sel || $("distro");
  target = target || state.target;
  const prev = sel.value;
  sel.innerHTML = "";
  const fam = state.sys && state.sys.family;
  const fmtOfFam = { debian: "deb", fedora: "rpm", suse: "rpm", arch: "arch" }[fam];
  const opts = [];
  if (GENERIC.includes(target)) {
    opts.push(["any", t("distro.any")]);
  } else {
    if (fmtOfFam === target) opts.push(["this_system", t("distro.this", { name: state.sys.name || state.sys.id })]);
    if (target === "deb") opts.push(["debian", t("distro.debian")]);
    if (target === "rpm") { opts.push(["fedora", t("distro.fedora")]); opts.push(["suse", t("distro.suse")]); }
    if (target === "arch") opts.push(["arch", t("distro.arch")]);
  }
  opts.forEach(([v, label]) => {
    const o = el("option", "", label);
    o.value = v;
    sel.appendChild(o);
  });
  if (opts.some(o => o[0] === prev)) sel.value = prev;
  else if (fam === "suse" && target === "rpm" && opts.some(o => o[0] === "this_system")) sel.value = "this_system";
}

/** Récupère le programme Java du paquet ouvert en un seul .jar. */
async function extractJar() {
  const a = state.analysis;
  if (!a || !a.java_app) return;
  let dir;
  try {
    dir = await TAURI.dialog.open({ directory: true, multiple: false, defaultPath: outputDirFor(a.path) || undefined, title: t("javaout.button") });
  } catch (e) { showError(e); return; }
  if (!dir) return;
  busy("javaout.busy", a.file_name);
  try {
    const r = await invoke("extract_java", { outDir: typeof dir === "string" ? dir : dir.path });
    stopBusy();
    state.javaResult = r;
    state.javaResultFor = a.path;
    renderJavaResult();
    show("screen-package");
  } catch (e) { showError(e); }
}

function renderJavaResult() {
  const r = state.javaResult;
  if (!r) return;
  $("pkg-java-file").textContent = t("javaout.done", { file: baseName(r.path), size: fmtSize(r.size) });
  $("pkg-java-cmd").textContent = "java -jar \"" + r.path + "\"";
  const w = $("pkg-java-warnings");
  w.innerHTML = "";
  (r.warnings || []).forEach(k => w.appendChild(el("div", "note", tWarn(k))));
  $("pkg-java-result").hidden = false;
}

/** Programme Java : inclure Java dans le paquet ? */
function javaBundle() {
  return !!(state.analysis && state.analysis.meta.java && $("opt-java").checked);
}

function metaOverride() {
  const v = id => $(id).value;
  return {
    name: v("edit-name"),
    version: v("edit-version"),
    release: v("edit-release"),
    summary: v("edit-summary"),
    maintainer: v("edit-maintainer"),
    license: v("edit-license"),
    url: v("edit-url"),
    arch: v("edit-arch") === "auto" ? null : v("edit-arch")
  };
}

// ---------------------------------------------------------------- dépendances
async function checkDeps() {
  if (!$("edit-name").value.trim()) { toast(t("err.empty_name"), "warning"); return; }
  busy("busy.resolving", state.analysis.file_name);
  try {
    state.deps = await invoke("resolve_deps", {
      format: state.target,
      distro: $("distro").value,
      online: $("opt-online").checked,
      bundle: $("opt-bundle").checked,
      javaBundle: javaBundle()
    });
    state.deps.forEach(d => { if (d.bundle) d.useBundle = true; });
    stopBusy();
    renderDeps();
    show("screen-deps");
  } catch (e) { showError(e); }
}

function depText(d) {
  if (!d) return "—";
  return d.op && d.version ? d.name + " " + ({ Lt: "<", Le: "<=", Eq: "=", Ge: ">=", Gt: ">" }[d.op]) + " " + d.version : d.name;
}

function renderDeps() {
  const tb = $("deps-body");
  tb.innerHTML = "";
  const target = TARGETS.find(x => x.id === state.target);
  const comp = COMPRESSIONS[state.target] && $("compression").selectedOptions[0];
  $("deps-target").textContent = "→ " + (comp ? comp.textContent : target.ext) + " · " + $("distro").selectedOptions[0].textContent;
  $("deps-file").textContent = "";
  outputName().then(p => { $("deps-file").textContent = baseName(p); }).catch(() => {});
  $("deps-note").textContent = state.target === "sh" ? t("deps.sh_note") : (GENERIC.includes(state.target) ? t("deps.generic_note") : "");
  $("btn-convert-install").hidden = !canInstall(state.target);

  const rows = state.deps.concat(state.extraDeps);
  rows.forEach((d, i) => {
    const tr = el("tr");
    const src = el("td", "mono", d.source);
    // Ligne « fournie » : le paquet d'origine de la bibliothèque, pas un nom pour la cible.
    const tgt = el("td", "mono", d.status === "bundled" ? (d.bundle ? d.bundle.package : "—") : depText(d.target));
    if (d.method && d.method !== "none") tgt.appendChild(el("span", "method", t("method." + d.method)));
    const st = el("td");
    const chip = el("span", "chip " + d.status, t("deps." + d.status));
    if (d.detail) chip.title = d.detail;
    st.appendChild(chip);
    // Bibliothèque fournie avec le paquet : d'où elle vient, et qui en a besoin.
    if (d.status === "bundled" && d.detail) st.appendChild(el("span", "dep-detail", d.detail));
    if (d.needed_by) src.appendChild(el("span", "dep-detail", t("deps.needed_by", { lib: d.needed_by })));
    const keep = el("td");
    const cb = document.createElement("input");
    cb.type = "checkbox";
    if (d.bundle) {
      // Case cochée = la bibliothèque est fournie avec le paquet.
      cb.checked = d.useBundle !== false;
      cb.title = t("deps.bundle_keep");
      cb.addEventListener("change", () => { d.useBundle = cb.checked; tr.classList.toggle("off", !cb.checked); updateMissing(); });
      tr.classList.toggle("off", d.useBundle === false);
    } else {
      cb.checked = !!d.keep;
      cb.disabled = !d.target || d.status === "bundled";
      cb.addEventListener("change", () => { d.keep = cb.checked; tr.classList.toggle("off", !cb.checked); updateMissing(); });
      tr.classList.toggle("off", !d.keep && d.status !== "bundled");
    }
    keep.appendChild(cb);
    tr.append(src, tgt, st, keep);
    tb.appendChild(tr);
  });
  $("deps-empty").hidden = rows.length > 0;
  updateMissing();
}

function hasMissing() {
  return state.deps.concat(state.extraDeps).some(d =>
    (d.status === "missing" && (d.keep || !d.target)) || (d.bundle && d.useBundle === false));
}

/** Bibliothèques à fournir avec le paquet (lignes « fournie » gardées). */
function bundledLibs() {
  return state.deps.filter(d => d.bundle && d.useBundle !== false).map(d => d.bundle);
}

function updateMissing() {
  const missing = hasMissing();
  $("deps-missing").hidden = !missing;
  $("deps-actions").hidden = missing;
}

function addDep() {
  const v = $("dep-add-input").value.trim();
  if (!v) return;
  const m = v.match(/^([^\s<>=]+)\s*(>=|<=|=|>|<)?\s*(\S+)?$/);
  if (!m) return;
  const ops = { ">=": "Ge", "<=": "Le", "=": "Eq", ">": "Gt", "<": "Lt" };
  const target = { name: m[1], op: m[2] ? ops[m[2]] : null, version: m[2] ? m[3] : null };
  state.extraDeps.push({ source: v, origin: "declared", target, status: "estimated", method: "manual", detail: null, keep: true });
  $("dep-add-input").value = "";
  renderDeps();
}

// ---------------------------------------------------------------- conversion
async function doConvert(installAfter, noAsk) {
  const meta = metaOverride();
  let output;
  try {
    let suggested = await outputName();
    // Dossier choisi dans les Paramètres (sinon : à côté du fichier d'origine).
    if (settings.outdirMode === "fixed") suggested = joinPath(settings.outdir, baseName(suggested));
    // Version simple : rangé à l'endroit proposé, sans question.
    output = noAsk ? suggested : await TAURI.dialog.save({
      title: t("save.title"),
      defaultPath: suggested
    });
  } catch (e) { showError(e); return; }
  if (!output) return; // annulé
  const deps = state.deps.concat(state.extraDeps).filter(d => d.keep && d.target).map(d => d.target);
  busy("busy.converting", baseName(output));
  try {
    state.result = await invoke("convert_package", {
      options: {
        format: state.target,
        distro: $("distro").value,
        meta,
        deps,
        include_scripts: $("opt-scripts").checked,
        usrmerge: $("opt-usrmerge").checked,
        online: $("opt-online").checked,
        output,
        compression: compression(),
        bundle: $("opt-bundle").checked,
        bundled: bundledLibs(),
        fixperms: $("opt-fixperms").checked,
        snap_strict: state.target === "snap" && $("snap-mode").value === "strict",
        as_folder: false,
        java_bundle: javaBundle(),
        repair: !!state.repair
      }
    });
    state.installed = false;
    $("install-status").hidden = true;
    $("install-log-box").hidden = true;
    $("install-log").textContent = "";
    stopBusy();
    state.check = null;
    renderResult();
    show("screen-result");
    offerFollow();
    if (installAfter === true) await runInstall();
    if ($("opt-check").checked) runCheck();
  } catch (e) { showError(e); }
}

// ---------------------------------------------------------------- installation
async function runInstall() {
  const r = state.result;
  if (!r) return;
  $("install-log").textContent = "";
  $("busy-log").textContent = "";
  $("busy-log").hidden = false;
  busy("busy.installing", baseName(r.path));
  let ok = false, msg = "";
  try {
    const res = await invoke("install_package", { path: r.path, format: r.format });
    ok = res.code === 0;
    msg = ok ? t("install.done") : t("install.failed");
  } catch (e) {
    const raw = String(e && e.message ? e.message : e);
    const key = raw.split(/[\s:]/)[0];
    msg = key.startsWith("err.") && hasT(key) ? t(key) : t("install.failed") + " " + raw;
  }
  stopBusy();
  $("busy-log").hidden = true;
  state.installed = ok;
  const st = $("install-status");
  st.textContent = msg;
  st.className = "install-status " + (ok ? "ok" : "bad");
  st.hidden = false;
  $("install-log").textContent = $("busy-log").textContent;
  $("install-log-box").hidden = !$("install-log").textContent;
  renderResult();
  show("screen-result");
  if (!ok && typeof Sons !== "undefined") Sons.play("error");
}

function appendInstallLog(line) {
  const pre = $("busy-log");
  pre.textContent += line + "\n";
  pre.scrollTop = pre.scrollHeight;
}

function renderResult() {
  const r = state.result;
  const folder = (r.warnings || []).includes("warn.folder_written");
  document.querySelector(".result-card h2").textContent = t(folder ? "result.folder_title" : "result.title");
  document.querySelector(".result-install-label").textContent = t(folder ? "result.folder_next" : onWindows() ? "result.install_win" : "result.install");
  document.querySelector(".result-card [data-i18n='result.file']").textContent = t(folder ? "folder.label" : "result.file");
  $("btn-check").hidden = folder;
  renderCheck();
  $("result-path").textContent = r.path;
  $("result-size").textContent = fmtSize(r.size);
  $("result-cmd").textContent = r.install_command;
  const w = $("result-warnings");
  w.innerHTML = "";
  if ((r.added || []).length) w.appendChild(el("div", "note", t("result.added", { list: r.added.join(", ") })));
  (r.warnings || []).filter(k => k !== "warn.missing_deps").forEach(k => w.appendChild(el("div", "note", tWarn(k))));
  w.hidden = !w.children.length;
  const ul = $("result-deps");
  ul.innerHTML = "";
  (r.depends || []).forEach(d => ul.appendChild(el("li", "", d)));
  $("result-deps-box").hidden = !(r.depends || []).length;
  const ub = $("result-bundled");
  ub.innerHTML = "";
  (r.bundled || []).forEach(b => ub.appendChild(el("li", "", b)));
  $("result-bundled-box").hidden = !(r.bundled || []).length;
  $("btn-install").hidden = folder || !canInstall(r.format) || state.installed;
}

// ---------------------------------------------------------------- vérification du paquet
async function runCheck() {
  const r = state.result;
  if (!r) return;
  state.check = "running";
  renderCheck();
  try {
    state.check = await invoke("check_package", { path: r.path, format: r.format });
  } catch (e) {
    state.check = { lines: [{ level: "error", text: String(e) }], errors: 1, warnings: 0 };
  }
  renderCheck();
  if (typeof Sons !== "undefined") Sons.play(state.check.errors ? "warning" : "ok");
}

function checkLineText(l) {
  return l.key ? t(l.key, l.params || {}) : l.text;
}

/** Résumé en clair d'un rapport de vérification. */
function checkSummary(c) {
  if (c.errors > 0) return { cls: "bad", text: t("check.summary_errors", { n: c.errors }) };
  if (c.warnings > 0) return { cls: "warn", text: t("check.summary_warnings", { n: c.warnings }) };
  return { cls: "ok", text: t("check.summary_ok") };
}

function renderCheck() {
  const box = $("check-box");
  const c = state.check;
  box.hidden = !c;
  if (!c) return;
  const sum = $("check-summary");
  const ul = $("check-lines");
  ul.innerHTML = "";
  if (c === "running") {
    sum.textContent = t("check.running");
    sum.className = "check-summary";
    $("check-note").textContent = "";
    return;
  }
  const s = checkSummary(c);
  sum.textContent = s.text;
  sum.className = "check-summary " + s.cls;
  $("check-note").textContent = (c.tool && (c.errors || c.warnings)) ? t("check.note_converted") : "";
  (c.lines || []).forEach(l => ul.appendChild(el("li", l.level, checkLineText(l))));
  $("check-details").open = c.errors > 0;
}

// ---------------------------------------------------------------- dossier de construction
async function makeFolder() {
  let dir;
  try {
    dir = await TAURI.dialog.open({ directory: true, multiple: false, title: t("folder.choose"), defaultPath: dirName(state.analysis.path) });
  } catch (e) { showError(e); return; }
  if (!dir) return;
  const deps = state.deps.concat(state.extraDeps).filter(d => d.keep && d.target).map(d => d.target);
  busy("busy.folder", state.analysis.file_name);
  try {
    state.result = await invoke("convert_package", {
      options: {
        format: state.target,
        distro: $("distro").value,
        meta: metaOverride(),
        deps,
        include_scripts: $("opt-scripts").checked,
        usrmerge: $("opt-usrmerge").checked,
        online: $("opt-online").checked,
        output: typeof dir === "string" ? dir : dir.path,
        compression: compression(),
        bundle: $("opt-bundle").checked,
        bundled: bundledLibs(),
        fixperms: $("opt-fixperms").checked,
        snap_strict: state.target === "snap" && $("snap-mode").value === "strict",
        as_folder: true,
        java_bundle: javaBundle()
      }
    });
    state.installed = false;
    state.check = null;
    $("install-status").hidden = true;
    $("install-log-box").hidden = true;
    stopBusy();
    renderResult();
    show("screen-result");
  } catch (e) { showError(e); }
}

/** TAMGA pour Windows : choisir un ou plusieurs paquets Linux à convertir. */
async function chooseLinuxPackages() {
  try {
    const picked = await TAURI.dialog.open({
      multiple: true, directory: false, title: t("home.win_convert"),
      filters: [{ name: t("dialog.packages"), extensions: LINUX_PKG_EXT }, { name: t("dialog.all_files"), extensions: ["*"] }]
    });
    const list = (Array.isArray(picked) ? picked : (picked ? [picked] : [])).map(p => typeof p === "string" ? p : p.path);
    if (list.length) openPaths(list);
  } catch (e) { showError(e); }
}

async function openBuildFolder() {
  try {
    const dir = await TAURI.dialog.open({ directory: true, multiple: false, title: t("home.open_folder") });
    if (dir) openFile(typeof dir === "string" ? dir : dir.path);
  } catch (e) { showError(e); }
}

// ---------------------------------------------------------------- plusieurs paquets
const batch = { files: [], running: false, current: null, outDir: "" };

/** Fichiers choisis ou déposés : un seul → écran du paquet, plusieurs → conversion par lot. */
function openPaths(paths) {
  if (!paths || !paths.length) return;
  // De la musique : le CD audio. Une image de disque : la graver.
  if (!batch.files.length && paths.every(isMusicPath)) {
    openDisc("cda");
    cdaAdd(paths);
    return;
  }
  if (paths.length === 1 && !batch.files.length && /\.(iso|cue|nrg|ccd|toc|mds|cdi|chd|isz|ecm|mdx|daa|gbi|uif|c2d|cif|b5t|b6t|cso|(iso|bin|img|nrg)\.(gz|xz))$/i.test(paths[0])) {
    openDisc("isob");
    discSetIso(paths[0]);
    return;
  }
  // TAMGA pour Windows : des paquets Linux vont à la conversion (comme sous Linux, avec
  // l'avertissement sur ce qui ne se fait que sous Linux) ; sinon un programme à la fois :
  // un .jar, ou un programme Windows (.exe ou dossier).
  if (onWindows() && !(batch.files.length || paths.every(isLinuxPackage))) {
    if (/\.jar$/i.test(paths[0])) openWizard(paths[0]); else openWinWizard(paths[0]);
    return;
  }
  if (paths.length === 1 && !batch.files.length && /\.(iso|cue|nrg|ccd|toc|mds|cdi|chd|isz|ecm|mdx|daa|gbi|uif|c2d|cif|b5t|b6t|cso|(iso|bin|img|nrg)\.(gz|xz))$/i.test(paths[0])) {
    openDisc("isob");
    discSetIso(paths[0]);
    return;
  }
  if (paths.length === 1 && !batch.files.length) {
    // Un programme Java seul : l'assistant « Créer un installateur ».
    // Un programme Windows (.exe) : l'assistant, en mode Windows.
    if (/\.jar$/i.test(paths[0])) openWizard(paths[0]);
    else if (/\.exe$/i.test(paths[0])) openWinWizard(paths[0]);
    else openFile(paths[0]);
    return;
  }
  // Nouvelle série de fichiers sous Linux : d'abord la question simple (installer ou convertir).
  const fresh = !batch.files.length;
  addBatchFiles(paths);
  if (!batch.outDir) batch.outDir = outputDirFor(paths[0]);
  if (fresh) $("screen-batch").classList.toggle("quick-only", batchQuickAvailable());
  fillBatchFormats();
  renderBatch();
  show("screen-batch");
}

function batchQuickAvailable() {
  return !onWindows() && !!state.sys && !!NATIVE_FORMAT[state.sys.family] && !batch.running;
}

/** Plusieurs fichiers : la liste, ce qui va se passer, deux boutons. */
function renderBatchQuick() {
  const n = batch.files.length;
  $("bq-title").textContent = t("bq.title", { n });
  const ul = $("bq-list");
  ul.innerHTML = "";
  batch.files.slice(0, 8).forEach(f => ul.appendChild(el("li", "", baseName(f.path))));
  if (n > 8) ul.appendChild(el("li", "muted", t("bq.more", { n: n - 8 })));
  $("bq-what").textContent = t("bq.what", { h: systemPackageFormat() });
  $("bq-install").disabled = batch.running || !n;
}

/** « Les installer sur cet ordinateur » : comme « Installer plusieurs paquets d'un coup », en un clic. */
async function batchQuickInstall() {
  const paths = batch.files.map(f => f.path);
  if (!paths.length || multi.running) return;
  busy("busy.analyzing", t("bq.title", { n: paths.length }));
  try {
    multi.view = await invoke("multi_gather", { paths });
    multi.done = false;
  } catch (e) { showError(e); return; }
  stopBusy();
  $("multi-status").hidden = true;
  $("multi-log-box").hidden = true;
  if (multi.view && multi.view.target && multi.view.items.length) await runMulti();
  else { renderMulti(); show("screen-multi"); }
}

function addBatchFiles(paths) {
  paths.forEach(p => {
    if (!batch.files.some(f => f.path === p)) batch.files.push({ path: p, status: "waiting", detail: "", result: null });
  });
}

function renderBatch() {
  renderBatchQuick();
  const ul = $("batch-list");
  ul.innerHTML = "";
  batch.files.forEach((f, i) => {
    const li = el("li");
    const name = el("div", "b-name", baseName(f.path));
    name.appendChild(el("span", "b-detail", f.detail || dirName(f.path)));
    const chipCls = { waiting: "skipped", running: "estimated", done: "installed", missing: "estimated", failed: "missing" }[f.status];
    const chip = el("span", "chip " + chipCls, t("batch." + f.status));
    const rm = el("button", "b-remove", "×");
    rm.type = "button";
    rm.title = t("batch.remove");
    rm.disabled = batch.running;
    rm.addEventListener("click", () => { batch.files.splice(i, 1); renderBatch(); if (!batch.files.length) goHome(); });
    li.append(name, chip, rm);
    ul.appendChild(li);
  });
  $("batch-count").textContent = "(" + batch.files.length + ")";
  $("batch-out").value = batch.outDir;
  $("batch-go").disabled = batch.running || !batch.files.length;
  // Plusieurs paquets : on peut aussi les installer tous ensemble (si ce système sait installer).
  $("batch-install").hidden = batch.running || batch.files.length < 2 || !(state.installable || []).length || onWindows();
  $("batch-add").disabled = batch.running;
  const done = batch.files.filter(f => f.status === "done" || f.status === "missing").length;
  const fail = batch.files.filter(f => f.status === "failed").length;
  $("batch-summary").textContent = (done || fail) ? t("batch.summary", { ok: done, fail }) : "";
  $("batch-open-out").hidden = !(done && !batch.running);
}

function fillBatchFormats() {
  const sel = $("batch-format");
  if (sel.options.length) return;
  TARGETS.forEach(tg => { const o = el("option", "", tg.ext + " — " + t(tg.desc)); o.value = tg.id; sel.appendChild(o); });
  const fam = state.sys && state.sys.family;
  sel.value = { debian: "deb", fedora: "rpm", suse: "rpm", arch: "arch" }[fam] || "deb";
  fillBatchTarget();
}

function fillBatchTarget() {
  const tgt = $("batch-format").value;
  fillDistros($("batch-distro"), tgt);
  fillCompression($("batch-compression-row"), $("batch-compression"), tgt);
  $("batch-snapmode-row").hidden = tgt !== "snap";
}

async function runBatch() {
  if (batch.running || !batch.files.length) return;
  batch.running = true;
  const format = $("batch-format").value;
  const options = {
    format,
    distro: $("batch-distro").value,
    meta: {},
    deps: null,
    include_scripts: false,
    usrmerge: $("batch-opt-usrmerge").checked,
    online: $("batch-opt-online").checked,
    output: batch.outDir,
    compression: COMPRESSIONS[format] ? $("batch-compression").value : null,
    bundle: $("batch-opt-bundle").checked,
    fixperms: $("batch-opt-fixperms").checked,
    as_folder: false,
    java_bundle: $("batch-opt-java").checked,
    snap_strict: format === "snap" && $("batch-snap-mode").value === "strict"
  };
  batch.files.forEach(f => { if (f.status !== "done") { f.status = "waiting"; f.detail = ""; } });
  if (typeof Sons !== "undefined") Sons.play("start");
  renderBatch();
  for (const f of batch.files) {
    if (f.status === "done") continue;
    f.status = "running";
    batch.current = f;
    renderBatch();
    try {
      const r = await invoke("convert_file", { path: f.path, options, bump: $("batch-opt-bump").checked, allowInstaller: settings.installers === "always" });
      if (r.error) {
        f.status = "failed";
        f.detail = errText(r.error);
      } else {
        f.result = r.result;
        f.status = r.missing ? "missing" : "done";
        f.detail = baseName(r.result.path) + " · " + fmtSize(r.result.size) + (r.result.bundled && r.result.bundled.length ? " · " + t("batch.bundled", { n: r.result.bundled.length }) : "");
        if ($("batch-opt-check").checked) {
          renderBatch();
          try {
            const c = await invoke("check_package", { path: r.result.path, format });
            f.detail += " · " + checkSummary(c).text;
          } catch (e) { /* vérification impossible : on continue */ }
        }
      }
    } catch (e) {
      f.status = "failed";
      f.detail = errText(e);
    }
    renderBatch();
  }
  batch.running = false;
  batch.current = null;
  renderBatch();
  endSound(batch.files.filter(f => f.status === "failed").length, batch.files.filter(f => f.status === "missing").length, batch.files.length);
}

/** Son de fin d'une série (conversions, installateurs) : tout bon, une partie, ou rien. */
function endSound(failed, partial, total) {
  if (typeof Sons === "undefined" || !total) return;
  Sons.play(failed === total ? "error" : failed || partial ? "warning" : "success");
}


// ---------------------------------------------------------------- installateurs d'autres éditeurs
/** Demande l'accord avant de lancer un installateur install4j. Retourne true si accepté. */
function askInstallerConsent(path, kind) {
  return new Promise(resolve => {
    const d = $("installer-dialog");
    $("installer-file").textContent = baseName(path);
    $("installer-explain").textContent = t("install4j.explain", { kind: kind || "install4j" });
    $("installer-remember").checked = false;
    let answered = false;
    const done = ok => {
      if (answered) return;
      answered = true;
      if (ok && $("installer-remember").checked) settings.installers = "always";
      d.close();
      resolve(ok);
    };
    $("btn-installer-yes").onclick = () => done(true);
    $("btn-installer-no").onclick = () => done(false);
    d.onclose = () => done(false);
    d.showModal();
  });
}

// ---------------------------------------------------------------- assistant « Créer un installateur »
const wizard = { path: "", info: null, iconPath: "", iconAuto: false, idEdited: false, running: false, outDir: "", items: [], license: "", winAvailable: null,
  // « jar » : programme Java ; « win » : programme Windows (.exe ou dossier).
  mode: "jar", exePath: "", folderInfo: null, useFolder: false };
// Fichiers que l'assistant sait créer. Les installateurs Windows arrivent avec TAMGA pour Windows.
const WIZ_TARGETS = [
  { id: "deb", ext: ".deb", desc: "wizard.t_deb" },
  { id: "rpm", ext: ".rpm", desc: "wizard.t_rpm" },
  { id: "rpm-suse", ext: ".rpm", desc: "wizard.t_suse" },
  { id: "arch", ext: ".pkg.tar.zst", desc: "wizard.t_arch" },
  { id: "sh", ext: ".sh", desc: "wizard.t_sh" },
  { id: "win-setup", ext: "setup.exe", desc: "wizard.t_win_setup", win: true },
  { id: "win-portable", ext: "portable.exe", desc: "wizard.t_win_portable", win: true }
];
const WIN_LANGS = ["fr", "en", "tr", "es", "it", "pt", "ar"];
const WIN_LANG_NAMES = { fr: "Français", en: "English", tr: "Türkçe", es: "Español", it: "Italiano", pt: "Português", ar: "العربية" };
const CATEGORIES = ["Utility", "Office", "Graphics", "AudioVideo", "Development", "Education", "Game", "Network", "Science", "System"];

/** Nom technique tiré du nom affiché (comme le fait TAMGA) : minuscules, chiffres, tirets. */
function techName(title) {
  return title.normalize("NFD").replace(/[̀-ͯ]/g, "").toLowerCase()
    .replace(/[^a-z0-9+.]+/g, "-").replace(/^[-.+]+|[-.+]+$/g, "").replace(/-+/g, "-");
}

async function openWizardPicker() {
  try {
    const picked = await TAURI.dialog.open({ multiple: false, directory: false, filters: [{ name: "Java (.jar)", extensions: ["jar"] }] });
    if (picked) openWizard(typeof picked === "string" ? picked : picked.path);
  } catch (e) { showError(e); }
}

async function checkWinAvailable() {
  if (wizard.winAvailable === null) {
    try { wizard.winAvailable = await invoke("win_available"); } catch (e) { wizard.winAvailable = false; }
    $("wiz-targets").innerHTML = "";
  }
}

async function openWinFolderPicker() {
  try {
    const picked = await TAURI.dialog.open({ multiple: false, directory: true, title: t("home.winfolder") });
    if (picked) openWinWizard(typeof picked === "string" ? picked : picked.path);
  } catch (e) { showError(e); }
}

async function openWinProgramPicker() {
  try {
    const picked = await TAURI.dialog.open({ multiple: false, directory: false, title: t("home.winprog"), filters: [{ name: "Windows (.exe)", extensions: ["exe"] }] });
    if (picked) openWinWizard(typeof picked === "string" ? picked : picked.path);
  } catch (e) { showError(e); }
}

/** Assistant pour un programme Windows : un .exe (avec ou sans son dossier) ou un dossier. */
async function openWinWizard(path, mainExe) {
  busy("busy.analyzing", baseName(path));
  try {
    await checkWinAvailable();
    let info;
    try { info = await invoke("win_program_info", { path, mainExe: mainExe || null }); }
    catch (e) { if (!mainExe) throw e; info = await invoke("win_program_info", { path, mainExe: null }); }
    let folderInfo = null;
    if (!info.is_dir) {
      try { folderInfo = await invoke("win_program_info", { path: dirName(path), mainExe: baseName(path) }); } catch (e) { folderInfo = null; }
    }
    stopBusy();
    wizard.mode = "win";
    wizardQuickReset();
    wizard.path = path;
    wizard.exePath = path;
    wizard.info = info;
    wizard.folderInfo = folderInfo;
    // Un programme accompagné de bibliothèques (.dll) a besoin de tout son dossier.
    wizard.useFolder = !!(folderInfo && folderInfo.dll_count > 0);
    wizard.iconPath = "";
    wizard.iconAuto = false;
    wizard.idEdited = false;
    wizard.items = [];
    if (!wizard.outDir) wizard.outDir = outputDirFor(path);
    $("wiz-file").textContent = baseName(path);
    $("wiz-title").value = info.title;
    $("wiz-id").value = info.id;
    $("wiz-version").value = info.version;
    $("wiz-publisher").value = info.publisher || "";
    $("wiz-url").value = "";
    $("wiz-targets").innerHTML = "";
    renderWizard();
    show("screen-wizard");
  } catch (e) { showError(e); }
}

/** Programme Windows : ce qui sera mis dans l'installateur (dossier ou .exe seul). */
function winSource() {
  const info = wizard.useFolder && wizard.folderInfo ? wizard.folderInfo : wizard.info;
  if (wizard.useFolder && wizard.folderInfo) return { path: dirName(wizard.exePath), mainExe: baseName(wizard.exePath), info };
  if (wizard.info && wizard.info.is_dir) return { path: wizard.path, mainExe: $("wiz-exe").value || null, info };
  return { path: wizard.path, mainExe: null, info };
}

async function openWizard(path) {
  busy("busy.analyzing", baseName(path));
  try {
    await checkWinAvailable();
    const info = await invoke("jar_info", { path });
    stopBusy();
    if (wizard.mode !== "jar") $("wiz-targets").innerHTML = "";
    wizard.mode = "jar";
    wizardQuickReset();
    wizard.path = path;
    wizard.info = info;
    wizard.iconPath = "";
    wizard.iconAuto = false;
    wizard.idEdited = false;
    wizard.items = [];
    if (!wizard.outDir) wizard.outDir = outputDirFor(path);
    $("wiz-file").textContent = baseName(path);
    $("wiz-title").value = info.title;
    $("wiz-id").value = info.id;
    $("wiz-version").value = info.version;
    $("wiz-publisher").value = info.vendor || "";
    $("wiz-summary").value = "";
    $("wiz-description").value = "";
    $("wiz-url").value = "";
    fillCategories();
    $("wiz-category").value = "Utility";
    $("wiz-java-include").checked = true;
    wizard.machine = null;
    renderWizard();
    show("screen-wizard");
  } catch (e) { showError(e); }
}

function fillCategories() {
  const sel = $("wiz-category");
  const keep = sel.value;
  sel.innerHTML = "";
  CATEGORIES.forEach(c => { const o = el("option", "", t("category." + c)); o.value = c; sel.appendChild(o); });
  if (keep) sel.value = keep;
}

function renderWizard() {
  const info = wizard.info;
  if (!info) return;
  const win = wizard.mode === "win";
  // Seulement des installateurs Windows : programme Windows, ou TAMGA lancé sous Windows.
  const winOnly = win || onWindows();
  const src = win ? winSource() : null;
  const shown = win ? src.info : info;
  $("wiz-intro").hidden = !win;
  $("wiz-icon").src = info.icon || "assets/logo.png";
  $("wiz-icon-2").src = info.icon || "assets/logo.png";
  // Ce que TAMGA a compris du programme, en mots simples.
  const chips = $("wiz-chips");
  chips.innerHTML = "";
  const notes = $("wiz-notes");
  notes.innerHTML = "";
  if (win) {
    chips.appendChild(el("span", "chip installed", t(shown.console ? "winprog.kind_cli" : "winprog.kind_gui")));
    chips.appendChild(el("span", "chip estimated", t(shown.file_count === 1 ? "winprog.files_one" : "winprog.files", { n: shown.file_count, size: fmtSize(shown.total_size) })));
    if (shown.version) chips.appendChild(el("span", "chip skipped", t("edit.version") + " " + shown.version));
    // Programme principal (dossier avec plusieurs .exe).
    const exeRow = $("wiz-exe-row");
    exeRow.hidden = !(info.is_dir && info.exes.length > 1);
    if (!exeRow.hidden && $("wiz-exe").options.length !== info.exes.length) {
      $("wiz-exe").innerHTML = "";
      info.exes.forEach(x => { const o = el("option", "", x); o.value = x; $("wiz-exe").appendChild(o); });
      if (info.main_exe) $("wiz-exe").value = info.main_exe;
    }
    const fr = $("wiz-folder-row");
    fr.hidden = !wizard.folderInfo;
    if (wizard.folderInfo) {
      $("wiz-folder").checked = wizard.useFolder;
      $("wiz-folder-label").textContent = t("winprog.folder", { name: baseName(dirName(wizard.exePath)), n: wizard.folderInfo.file_count });
    }
  } else {
    $("wiz-exe-row").hidden = true;
    $("wiz-folder-row").hidden = true;
    chips.appendChild(el("span", "chip installed", t(info.gui ? "wizard.kind_gui" : "wizard.kind_cli")));
    chips.appendChild(el("span", "chip estimated", t("wizard.needs_java", { n: info.min_version })));
    if (info.version) chips.appendChild(el("span", "chip skipped", t("edit.version") + " " + info.version));
    if (info.class_path && info.class_path.length) notes.appendChild(el("div", "note", t("warn.jar_classpath")));
    if (!info.gui && !winOnly) notes.appendChild(el("div", "note", t("wizard.cli_note", { id: $("wiz-id").value || info.id })));
    if (winOnly) notes.appendChild(el("div", "note", t("wizard.win_java_note")));
  }
  notes.hidden = !notes.children.length;
  // Champs et étapes propres aux programmes Java / à Linux.
  document.querySelectorAll("#screen-wizard .linux-only").forEach(e => { e.hidden = winOnly; });
  $("wiz-java-card").hidden = winOnly;
  $("wiz-step-files").textContent = winOnly ? "3" : "4";
  $("wiz-advanced").hidden = winOnly;
  // Icône : d'où elle vient.
  let hint;
  if (wizard.iconPath) hint = t("wizard.icon_chosen", { file: baseName(wizard.iconPath) });
  else if (info.icon_generated) hint = t(win ? "winprog.icon_generated" : "wizard.icon_generated");
  else if (info.icon) hint = t(win ? "winprog.icon_found" : "wizard.icon_found");
  else hint = t("wizard.icon_none");
  $("wiz-icon-hint").textContent = hint;
  $("wiz-icon-auto").hidden = !wizard.iconPath && info.icon_generated;
  // Programme en ligne de commande : pas d'entrée dans le menu, donc pas d'icône (Linux).
  $("wiz-icon-field").hidden = !winOnly && !info.gui;
  $("wiz-java-system-hint").textContent = t("wizard.java_system_hint", { n: info.min_version });
  renderWizardMachine();
  // Fichiers à créer.
  const box = $("wiz-targets");
  if (!box.children.length || box.dataset.lang !== currentLang || box.dataset.mode !== wizard.mode) {
    const checked = new Set(Array.from(box.querySelectorAll("input:checked")).map(i => i.value));
    const fam = state.sys && state.sys.family;
    const mine = { debian: "deb", fedora: "rpm", suse: "rpm-suse", arch: "arch" }[fam] || "deb";
    box.innerHTML = "";
    box.dataset.lang = currentLang;
    const firstTime = box.dataset.mode !== wizard.mode;
    box.dataset.mode = wizard.mode;
    WIZ_TARGETS.filter(tg => !winOnly || tg.win).forEach(tg => {
      // Installateurs Windows : seulement si cette version de TAMGA contient leur lanceur.
      const off = tg.win && wizard.winAvailable === false;
      const lab = el("label", "check wiz-target" + (off ? " soon" : ""));
      const inp = el("input");
      inp.type = "checkbox";
      inp.value = tg.id;
      inp.disabled = off;
      inp.checked = !off && (winOnly ? (firstTime || checked.has(tg.id)) : (checked.size && !firstTime ? checked.has(tg.id) : tg.id === mine));
      inp.addEventListener("change", () => { syncWinOptions(); syncWizardGo(); });
      const txt = el("span");
      txt.appendChild(el("span", "mono", tg.ext));
      txt.appendChild(el("small", "", t(tg.desc) + (off ? " — " + t("wizard.win_unavailable") : "")));
      lab.append(inp, txt);
      box.appendChild(lab);
    });
  }
  $("wiz-out").value = wizard.outDir;
  // Langues des installateurs Windows (toutes cochées au départ).
  const langs = $("wiz-langs");
  if (!langs.children.length) {
    WIN_LANGS.forEach(l => {
      const lab = el("label");
      const inp = el("input");
      inp.type = "checkbox";
      inp.value = l;
      inp.checked = true;
      inp.addEventListener("change", syncWizardGo);
      lab.append(inp, el("span", "", WIN_LANG_NAMES[l]));
      langs.appendChild(lab);
    });
  }
  $("wiz-license").value = wizard.license ? baseName(wizard.license) : t("wizard.win_license_none");
  $("wiz-license-clear").hidden = !wizard.license;
  syncWinOptions();
  renderWizardResults();
  syncWizardGo();
  renderWizardQuick();
}

/* --- Version simple de l'assistant : ce qui sera créé, « L'installer sur cet ordinateur » (programme
   Java sous Linux), « Créer l'installateur », et « Choisir les détails… » qui montre tout. ---------- */
function wizardQuickOn() { return $("screen-wizard").classList.contains("quick-only"); }

function wizardQuickReset() {
  $("screen-wizard").classList.add("quick-only");
  $("wq-status").hidden = true;
  $("wq-open-out").hidden = true;
  $("wq-nojava").hidden = true;
  $("wq-launch").hidden = true;
  wizard.quickInstalling = false;
  wizard.progress = "";
}

/** Paquet de cet ordinateur dans l'assistant (« deb », « rpm », « rpm-suse », « arch »), sinon null. */
function wizardNativeTarget() {
  const fam = state.sys && state.sys.family;
  return { debian: "deb", fedora: "rpm", suse: "rpm-suse", arch: "arch" }[fam] || null;
}

function renderWizardQuick() {
  const info = wizard.info;
  if (!info) return;
  const win = wizard.mode === "win";
  const winOnly = win || onWindows();
  $("wq-icon").src = info.icon || "assets/logo.png";
  $("wq-name").textContent = $("wiz-title").value.trim() || info.title || baseName(wizard.path);
  $("wq-version").textContent = "";
  $("wq-chips").innerHTML = $("wiz-chips").innerHTML;
  const targets = wizardTargets();
  const ul = $("wq-list");
  ul.innerHTML = "";
  targets.forEach(id => {
    const tg = WIZ_TARGETS.find(x => x.id === id);
    if (!tg) return;
    const li = el("li");
    li.append(el("span", "mono", tg.ext), document.createTextNode(" — " + t(tg.desc)));
    ul.appendChild(li);
  });
  if (!targets.length) ul.appendChild(el("li", "", t("wq.none")));
  const java = win ? "" : winOnly ? t("wizard.win_java_note") : t($("wiz-java-include").checked ? "wq.java_included" : "wq.java_system", { n: info.min_version });
  $("wq-java").textContent = java;
  $("wq-java").hidden = !java;
  $("wq-where").textContent = t("wq.where", { d: wizard.outDir });
  $("wq-install").hidden = winOnly || !wizardNativeTarget() || !NATIVE_FORMAT[state.sys.family];
  $("wq-install").disabled = wizard.running || !$("wiz-title").value.trim();
  $("wq-create").textContent = t(targets.length > 1 ? "wizard.go" : "wq.create_one");
  $("wq-create").className = "btn" + ($("wq-install").hidden ? " primary" : "");
  $("wq-create").disabled = $("wiz-go").disabled;
  $("wq-more").disabled = wizard.running;
}

/** Ce qui se passe pendant et après « Créer l'installateur », en mots simples. */
function renderWizardQuickStatus() {
  if (wizard.quickInstalling || !wizardQuickOn()) return;
  const st = $("wq-status");
  if (!wizard.items.length) { st.hidden = true; $("wq-open-out").hidden = true; return; }
  const ext = id => (WIZ_TARGETS.find(x => x.id === id) || { ext: id }).ext;
  const running = wizard.items.filter(it => it.running);
  const done = wizard.items.filter(it => it.result);
  const bad = wizard.items.filter(it => it.error);
  const lines = [];
  if (running.length) {
    lines.push(t("wq.creating", { f: running.map(it => ext(it.target)).join(", ") }));
    if (wizard.progress) lines.push(wizard.progress);
  }
  done.forEach(it => lines.push(t("wq.created", { f: baseName(it.result.path), s: fmtSize(it.result.size) })));
  bad.forEach(it => lines.push("✗ " + ext(it.target) + " : " + errText(it.error)));
  st.textContent = lines.join("\n");
  st.style.whiteSpace = "pre-wrap";
  st.className = "install-status" + (running.length ? "" : bad.length ? " bad" : " ok");
  st.hidden = false;
  $("wq-open-out").hidden = wizard.running || !done.length;
  // Java n'a pas pu être téléchargé : proposer celui de l'ordinateur, en un clic.
  $("wq-nojava").hidden = !bad.some(it => String(it.error).startsWith("err.jre_unavailable")) || !$("wiz-java-include").checked;
  renderWizardQuick();
}

function showWizardExpert() {
  $("screen-wizard").classList.remove("quick-only");
  renderWizardResults();
  const c = document.querySelector("#screen-wizard .wiz-expert");
  if (c) c.scrollIntoView({ behavior: "smooth", block: "start" });
}

/** Programme Java sous Linux : TAMGA en fait le paquet de cet ordinateur (Java inclus) et l'installe —
 *  un seul mot de passe. Le paquet est gardé dans le dossier de destination. */
async function wizardQuickInstall() {
  if (wizard.running || wizard.mode !== "jar") return;
  const target = wizardNativeTarget();
  const format = NATIVE_FORMAT[state.sys && state.sys.family];
  if (!target || !format) return;
  const title = $("wiz-title").value.trim() || wizard.info.title;
  const cmd = $("wiz-id").value.trim() || wizard.info.id;
  $("busy-log").textContent = "";
  $("busy-log").hidden = false;
  busy("quick.busy", title);
  const ol = $("busy-steps");
  ol.innerHTML = "";
  ["quick.step_package", "quick.step_install"].forEach((k, i) => { const li = el("li", i ? "" : "now", t(k)); ol.appendChild(li); });
  ol.hidden = false;
  wizard.running = true;
  wizard.quickInstalling = true;
  wizard.items = [];
  let ok = false, msg = "", file = "", noJava = false;
  try {
    const items = await invoke("build_installers", { path: wizard.path, choices: wizardChoices(), javaBundle: $("wiz-java-include").checked, targets: [target], outDir: wizard.outDir });
    const made = (items || []).find(x => x.result);
    if (!made) throw ((items || [])[0] || {}).error || "err.generic";
    file = made.result.path;
    ol.children[0].className = "done";
    ol.children[1].className = "now";
    $("busy-file").textContent = "";
    const r = await invoke("install_package", { path: file, format });
    ok = r.code === 0;
    msg = ok ? t("quick.done", { n: title, p: cmd }) + " " + t("quick.kept", { f: file }) : t("install.failed");
  } catch (e) { msg = errText(e); noJava = String(e).startsWith("err.jre_unavailable"); }
  wizard.running = false;
  wizard.quickInstalling = false;
  const log = $("busy-log").textContent.trim().split("\n").slice(-20).join("\n");
  stopBusy();
  $("busy-log").hidden = true;
  show("screen-wizard");
  const st = $("wq-status");
  st.textContent = msg + (!ok && log ? "\n\n" + log : "");
  st.className = "install-status " + (ok ? "ok" : "bad");
  st.style.whiteSpace = "pre-wrap";
  st.hidden = false;
  wizard.lastFile = file;
  $("wq-open-out").hidden = !file;
  $("wq-nojava").hidden = !noJava;
  // Programme à fenêtres installé : son entrée du menu porte le nom de sa commande.
  $("wq-launch").dataset.desktop = ok && wizard.info.gui ? "/usr/share/applications/" + cmd + ".desktop" : "";
  $("wq-launch").dataset.name = title;
  $("wq-launch").hidden = !$("wq-launch").dataset.desktop;
  renderWizardQuick();
  if (typeof Sons !== "undefined") Sons.play(ok ? "success" : "error");
}

/** Options Windows visibles seulement si un installateur Windows est coché. */
function syncWinOptions() {
  const t = wizardTargets();
  const win = t.includes("win-setup") || t.includes("win-portable");
  $("wiz-win").hidden = !t.includes("win-setup");
  $("wiz-win-java").hidden = !win;
}

function winLanguages() {
  const all = Array.from($("wiz-langs").querySelectorAll("input"));
  const on = all.filter(i => i.checked).map(i => i.value);
  return on.length === all.length ? [] : on;
}

function wizardTargets() {
  return Array.from($("wiz-targets").querySelectorAll("input:checked")).map(i => i.value);
}

function syncWizardGo() {
  const noLang = wizardTargets().includes("win-setup") && !$("wiz-langs").querySelector("input:checked");
  $("wiz-go").disabled = wizard.running || !wizardTargets().length || !$("wiz-title").value.trim() || noLang;
  $("wq-create").disabled = $("wiz-go").disabled;
  $("wq-install").disabled = wizard.running || !$("wiz-title").value.trim();
  $("wq-more").disabled = wizard.running;
}

function renderWizardResults() {
  const ul = $("wiz-results");
  ul.innerHTML = "";
  wizard.items.forEach(it => {
    const tg = WIZ_TARGETS.find(x => x.id === it.target) || { ext: it.target, desc: "" };
    const li = el("li");
    const name = el("div", "b-name", tg.ext + " — " + t(tg.desc));
    let chip;
    if (it.running) {
      chip = el("span", "chip estimated", t("wizard.creating"));
      name.appendChild(el("span", "b-detail", t("wizard.building")));
    } else if (it.error) {
      chip = el("span", "chip missing", t("batch.failed"));
      name.appendChild(el("span", "b-detail", errText(it.error)));
    } else {
      chip = el("span", "chip installed", t("wizard.created"));
      const r = it.result;
      name.appendChild(el("span", "b-detail", baseName(r.path) + " · " + fmtSize(r.size)));
    }
    li.append(name, chip);
    ul.appendChild(li);
  });
  ul.hidden = !wizard.items.length;
  $("wiz-open-out").hidden = wizard.running || !wizard.items.some(it => it.result);
  renderWizardQuickStatus();
}

async function wizardIcon(choose) {
  try {
    let path = "";
    if (choose) {
      const picked = await TAURI.dialog.open({
        multiple: false, directory: false,
        filters: [{ name: t("wizard.icon_filter"), extensions: ["png", "jpg", "jpeg", "bmp", "gif", "webp", "ico"] }]
      });
      if (!picked) return;
      path = typeof picked === "string" ? picked : picked.path;
    }
    const url = await invoke("icon_preview", { path: path || null, title: $("wiz-title").value.trim() || wizard.info.title });
    wizard.iconPath = path;
    wizard.iconAuto = !path;
    wizard.info.icon = url;
    wizard.info.icon_generated = !path;
    renderWizard();
  } catch (e) { toast(errText(e), "warning"); }
}

/** Ce que l'utilisateur a rempli dans l'assistant (vide = ce que TAMGA a trouvé). */
function wizardChoices() {
  const v = id => $(id).value.trim();
  const desc = v("wiz-description");
  return {
    id: v("wiz-id") || null,
    title: v("wiz-title") || null,
    version: v("wiz-version") || null,
    publisher: v("wiz-publisher") || null,
    summary: v("wiz-summary") || null,
    description: desc || null,
    url: v("wiz-url") || null,
    category: $("wiz-category").value,
    icon_path: wizard.iconPath || null,
    icon_auto: wizard.iconAuto,
    win_languages: winLanguages(),
    license_path: wizard.license || null,
    machine: wizard.machine && $("wiz-java-include").checked ? wizard.machine.opt.arch : null
  };
}

async function runWizard() {
  if (wizard.running) return;
  const targets = wizardTargets();
  if (!targets.length) return;
  const choices = wizardChoices();
  wizard.running = true;
  wizard.progress = "";
  if (typeof Sons !== "undefined") Sons.play("start");
  wizard.items = targets.map(target => ({ target, running: true }));
  renderWizardResults();
  syncWizardGo();
  try {
    if (wizard.mode === "win") {
      const src = winSource();
      await invoke("build_win_program", { path: src.path, mainExe: src.mainExe, choices, targets, outDir: wizard.outDir });
    } else {
      await invoke("build_installers", {
        path: wizard.path,
        choices,
        javaBundle: $("wiz-java-include").checked,
        targets,
        outDir: wizard.outDir
      });
    }
  } catch (e) {
    wizard.items.forEach(it => { if (it.running) { it.running = false; it.error = String(e); } });
  }
  wizard.items.forEach(it => { if (it.running) { it.running = false; it.error = it.error || "err.generic"; } });
  wizard.running = false;
  renderWizardResults();
  syncWizardGo();
  endSound(wizard.items.filter(it => it.error).length, 0, wizard.items.length);
}

function onWizardItem(item) {
  const it = wizard.items.find(x => x.target === item.target);
  if (!it) return;
  it.running = false;
  it.result = item.result;
  it.error = item.error;
  renderWizardResults();
}

/* --- Graver et copier : image ISO d'un dossier (puis CD, DVD, Blu-ray, clés USB) ------------ */
const disc = { iso: null, out: "", running: false, lastFile: "" };

function openDisc(panel) {
  document.querySelectorAll("#screen-disc .disc-panel").forEach(p => { p.hidden = p.id !== "disc-" + panel; });
  if (panel === "burn" || panel === "isob" || panel === "era" || panel === "cda" || panel === "dvdv") discBurnOpen(panel);
  if (panel === "copy") discCopyOpen();
  if (panel === "conv") discConvOpen();
  if (panel === "usb") usbOpen();
  if (panel === "cover" && typeof coverOpen === "function") coverOpen();
  if (panel === "iso" && !disc.running) {
    disc.iso = null;
    $("disc-iso-info").hidden = true;
    $("disc-iso-status").hidden = true;
    $("disc-iso-open").hidden = true;
  }
  show("screen-disc");
}

/* ------------------------------------------------------------------ une image sur une clé USB */

const usb = { image: null, sticks: [], stickId: null, running: false };
const USB_FILTERS = [{ name: "ISO, IMG", extensions: ["iso", "img"] }];

function usbOpen() {
  if (!usb.running) usbRefresh();
  renderUsb();
}

async function usbPick() {
  if (usb.running) return;
  try {
    const f = await TAURI.dialog.open({ multiple: false, title: t("usb.pick"), filters: USB_FILTERS });
    if (f) await usbSetImage(typeof f === "string" ? f : f.path);
  } catch (e) { console.error(e); }
}

async function usbSetImage(path) {
  $("usb-status").hidden = true;
  try {
    usb.image = await invoke("usb_image_info", { path });
  } catch (e) {
    usb.image = null;
    discStatus("usb-status", errText(e), false);
  }
  renderUsb();
}

async function usbRefresh() {
  if (usb.running) return;
  usb.sticks = await invoke("usb_sticks").catch(() => []);
  if (!usb.sticks.find(s => s.id === usb.stickId)) {
    usb.stickId = usb.sticks.length ? usb.sticks[0].id : null;
    $("usb-erase").checked = false;
  }
  renderUsb();
}

function usbStickLine(s) {
  const vols = s.volumes && s.volumes.length ? " — " + t("usb.contains", { v: s.volumes.join(", ") }) : "";
  return s.name + " — " + fmtDisc(s.size) + vols;
}

/** La place qu'il faut : l'image, ou ses fichiers et le système de fichiers FAT32 (comme usb.rs). */
function usbNeeded(img) {
  return img.way === "files" ? img.bytes + img.bytes / 50 + 64 * 1024 * 1024 : img.bytes;
}

/** Ce qui empêche de mettre l'image sur la clé (clé de traduction), ou rien. */
function usbProblem(img, s) {
  if (!img) return "";
  if (img.kind === "data") return "err.usb_not_boot";
  if (s && usbNeeded(img) > s.size) return "err.usb_too_small";
  return "";
}

function renderUsb() {
  const img = usb.image;
  const s = usb.sticks.find(x => x.id === usb.stickId) || null;
  $("usb-info").hidden = !img;
  if (img) {
    $("usb-name").textContent = img.name;
    const kind = t({ boot: "usb.kind_boot", windows: "usb.kind_windows", efi: "usb.kind_efi" }[img.kind] || "usb.kind_data");
    $("usb-stats").textContent = [kind, img.label ? "« " + img.label + " »" : "", fmtDiscSize(img.bytes)].filter(Boolean).join(" — ");
  }
  const sel = $("usb-stick");
  $("usb-stick-row").hidden = usb.sticks.length < 2;
  if (usb.sticks.length >= 2) {
    sel.innerHTML = "";
    usb.sticks.forEach(x => { const o = el("option", "", usbStickLine(x)); o.value = x.id; sel.appendChild(o); });
    sel.value = usb.stickId;
  }
  $("usb-stick-one").textContent = usb.sticks.length === 1 ? t("usb.stick") + " : " + usbStickLine(usb.sticks[0]) : usb.sticks.length ? "" : t("usb.none_ui");
  // Remplissage : l'image sur la clé.
  const box = $("usb-fill");
  box.hidden = !(img && s && img.kind !== "data");
  if (!box.hidden) {
    const need = usbNeeded(img);
    const pct = need * 100 / s.size;
    const over = need > s.size;
    box.className = "disc-fill " + (over ? "over" : pct > 90 ? "warn" : "ok");
    $("usb-fill-used").style.width = Math.min(100, Math.max(1, pct)).toFixed(1) + "%";
    $("usb-fill-bar").setAttribute("aria-valuenow", String(Math.round(Math.min(100, pct))));
    $("usb-fill-text").textContent = over ? t("err.usb_too_small")
      : t("disc.fill_text", { u: fmtDiscSize(need), c: fmtDiscSize(s.size), d: s.name, r: fmtDiscSize(Math.max(0, s.size - need)) });
  }
  const why = usbProblem(img, s);
  const notes = [why ? t(why) : "", s && s.big && !why ? t("warn.usb_big") : "", img && img.way === "files" && !why ? t("usb.uefi_note") : ""].filter(Boolean);
  $("usb-why").hidden = !notes.length;
  $("usb-why").textContent = notes.join("\n\n");
  const ready = !!(img && s && !why);
  $("usb-erase-row").hidden = !ready;
  $("usb-admin").hidden = !ready;
  $("usb-admin").textContent = t(onWindows() ? "usb.admin_windows" : "usb.admin_linux");
  $("usb-pick").disabled = usb.running;
  $("usb-go").disabled = usb.running || !ready || !$("usb-erase").checked;
}

async function usbGo() {
  const img = usb.image;
  const s = usb.sticks.find(x => x.id === usb.stickId);
  if (!img || !s || usb.running || usbProblem(img, s) || !$("usb-erase").checked) return;
  $("busy-log").textContent = "";
  $("busy-log").hidden = true;
  const files = img.way === "files";
  const missing = files ? await invoke("usb_tools", { path: img.path }).catch(() => []) : [];
  busy("usb.busy", s.name);
  const keys = (missing.length ? ["usb.step_tools"] : []).concat(["usb.step_prepare", files ? "usb.step_copy" : "usb.step_write", "usb.step_verify"]);
  const ol = $("busy-steps");
  ol.innerHTML = "";
  keys.forEach((k, n) => { const li = el("li", n ? "" : "now", t(k)); li.dataset.key = k; ol.appendChild(li); });
  ol.hidden = false;
  const step = k => { let seen = false; [...ol.children].forEach(li => { if (li.dataset.key === k) { li.className = "now"; seen = true; } else li.className = seen ? "" : "done"; }); };
  usb.running = true;
  let un = null;
  if (TAURI && TAURI.event) un = await TAURI.event.listen("usb-write", ev => {
    const p = ev.payload || {};
    step({ prepare: "usb.step_prepare", write: files ? "usb.step_copy" : "usb.step_write", verify: "usb.step_verify" }[p.stage] || "usb.step_prepare");
    $("busy-file").textContent = s.name + (p.stage === "prepare" ? "" : " — " + p.pct + " %");
  });
  let ok = false, msg = "";
  try {
    if (missing.length) {
      $("busy-log").hidden = false;
      await invoke("usb_tools_install", { path: img.path });
      $("busy-log").hidden = true;
      step("usb.step_prepare");
    }
    await invoke("usb_write", { id: s.id, path: img.path });
    ok = true;
    msg = t("usb.done") + (onWindows() ? "\n\n" + t("usb.windows_note") : "");
  } catch (e) { msg = errText(e); }
  if (un) un();
  usb.running = false;
  stopBusy();
  $("usb-erase").checked = false;
  openDisc("usb");
  discStatus("usb-status", msg, ok);
  if (typeof Sons !== "undefined") Sons.play(ok ? "success" : "error");
}

async function discPickIsoFolder() {
  const d = await TAURI.dialog.open({ directory: true, multiple: false, title: t("disc.pick_title") });
  if (!d) return;
  try {
    disc.iso = await invoke("disc_folder_info", { path: typeof d === "string" ? d : d.path });
  } catch (e) {
    disc.iso = null;
    $("disc-iso-info").hidden = true;
    discStatus("disc-iso-status", errText(e), false);
    return;
  }
  disc.out = disc.iso.out;
  $("disc-iso-label").value = disc.iso.label;
  $("disc-iso-status").hidden = true;
  $("disc-iso-open").hidden = true;
  renderDiscIso();
}

function renderDiscIso() {
  const i = disc.iso;
  if (!i) return;
  $("disc-iso-info").hidden = false;
  $("disc-iso-name").textContent = i.name;
  $("disc-iso-stats").textContent = i.path + " — " + t("progfolder.stats", { n: i.files, size: fmtSize(i.bytes) });
  $("disc-iso-fits").textContent = t("disc.fits_" + (i.fits || "none"));
  $("disc-iso-where").textContent = t("disc.where", { f: disc.out });
  $("disc-iso-go").disabled = disc.running;
}

function discStatus(id, text, ok) {
  const st = $(id);
  st.textContent = text;
  st.className = "install-status " + (ok ? "ok" : "bad");
  st.hidden = !text;
}

async function discIsoWhere() {
  if (!disc.iso) return;
  try {
    const f = await TAURI.dialog.save({ title: t("disc.iso_go"), defaultPath: disc.out, filters: [{ name: "ISO", extensions: ["iso"] }] });
    if (!f) return;
    disc.out = /\.iso$/i.test(f) ? f : f + ".iso";
    renderDiscIso();
  } catch (e) { console.error(e); }
}

/** Installe l'outil de gravure s'il manque (Linux, un mot de passe), en montrant l'étape. */
async function discEnsureTools(ol) {
  const missing = await invoke("disc_tools");
  if (!missing.length) return;
  ol.children[0].className = "now";
  await invoke("disc_tools_install");
}

async function discMakeIso() {
  const i = disc.iso;
  if (!i || disc.running) return;
  const missing = await invoke("disc_tools").catch(() => []);
  $("busy-log").textContent = "";
  $("busy-log").hidden = false;
  busy("disc.busy_iso", i.name);
  const ol = $("busy-steps");
  ol.innerHTML = "";
  (missing.length ? ["disc.step_tools", "disc.step_iso"] : ["disc.step_iso"]).forEach((k, n) => ol.appendChild(el("li", n ? "" : "now", t(k))));
  ol.hidden = false;
  disc.running = true;
  let un = null;
  if (TAURI && TAURI.event) un = await TAURI.event.listen("disc-progress", ev => { $("busy-file").textContent = i.name + " — " + ev.payload + " %"; });
  let ok = false, msg = "";
  try {
    if (missing.length) {
      await discEnsureTools(ol);
      ol.children[0].className = "done";
      ol.children[1].className = "now";
    }
    const r = await invoke("disc_make_iso", { dir: i.path, out: disc.out, label: $("disc-iso-label").value.trim() || i.label });
    ok = true;
    disc.lastFile = r.path;
    msg = t("disc.iso_done", { f: baseName(r.path), s: fmtSize(r.size) }) + " " + t("disc.fits_" + (r.fits || "none"));
  } catch (e) { msg = errText(e); }
  if (un) un();
  disc.running = false;
  const log = $("busy-log").textContent.trim().split("\n").slice(-15).join("\n");
  stopBusy();
  $("busy-log").hidden = true;
  openDisc("iso");
  // Même dossier gardé : on peut en refaire une image (sous un nouveau nom) sans le rechoisir.
  if (ok) {
    disc.iso = await invoke("disc_folder_info", { path: i.path }).catch(() => i);
    disc.out = disc.iso.out;
  }
  renderDiscIso();
  discStatus("disc-iso-status", msg + (!ok && log ? "\n\n" + log : ""), ok);
  $("disc-iso-open").hidden = !ok;
  if (typeof Sons !== "undefined") Sons.play(ok ? "success" : "error");
}

/* --- Graver des fichiers : graveur choisi tout seul, disque lu, effacement accepté --------------- */
const DISC_DRIVE_KEY = "tamga-disc-drive";
disc.burnItems = [];   // chemins choisis
disc.burnInfo = null;  // tailles (disc_items)
disc.drives = [];
disc.driveId = "";
disc.probes = {};      // disque lu précisément, par graveur (clé : id + type + vierge)
disc.timer = null;

/* Écrans qui gravent sur un disque : la partie « graveur » est la même pour tous. */
const DISC_PANELS = {
  burn: { prefix: "disc-burn", allow: ["append", "erase"], bytes: () => disc.burnInfo ? disc.burnInfo.bytes : 0, ready: () => !!(disc.burnInfo && disc.burnInfo.items.length), empty: "err.disc_nothing" },
  // CD audio : sur un CD vierge, ou un CD-RW effacé ; la place se compte en minutes.
  cda: { prefix: "disc-cda", allow: ["erase"], audio: true, bytes: () => cdaSectors() * 2048, ready: () => cda.songs.length > 0, empty: "err.audio_nothing" },
  // DVD vidéo : sur un DVD vierge, ou réinscriptible effacé ; la taille est celle que TAMGA a calculée.
  dvdv: { prefix: "disc-dvdv", allow: ["erase"], dvd: true, bytes: () => (dvdv.est ? dvdv.est.bytes : 0), ready: () => dvdv.videos.length > 0 && !!dvdv.est && (!onWindows() || fileKind()), empty: "err.dvd_nothing",
    tools: () => (fileKind() ? "vfile_tools" : dvdKind() === "dvd" ? "dvd_tools" : "vcd_tools"), toolsArgs: () => (fileKind() ? { kind: dvdKind(), burn: true } : {}) },
  // Une image se grave sur un disque vierge, ou réinscriptible effacé (pas d'ajout).
  isob: { prefix: "disc-isob", allow: ["erase"], bytes: () => disc.isoFile ? disc.isoFile.bytes : 0, ready: () => !!disc.isoFile, empty: "err.disc_no_iso" },
  // Effacer : un disque réinscriptible qui n'est pas vide ; l'accord est toujours demandé.
  era: {
    prefix: "disc-era", bytes: () => 0, ready: () => true, empty: null,
    problem: (m, ok) => !m ? "err.disc_no_media" : !m.erasable ? "err.disc_not_rw" : m.blank ? "err.disc_already_blank" : ok ? null : "err.disc_erase_confirm",
    confirm: m => !!m && m.erasable && !m.blank,
  },
};
disc.panel = "burn";
disc.isoFile = null;
disc.way = {};  // façon de graver choisie, par écran : « new », « append » ou « erase »

function discBurnOpen(panel) {
  disc.panel = panel || "burn";
  const P = DISC_PANELS[disc.panel];
  if (!disc.running) {
    $(P.prefix + "-status").hidden = true;
    $(P.prefix + "-erase").checked = false;
  }
  renderDiscPanel();
  discRefreshDrives();
  clearInterval(disc.timer);
  // Disque mis ou retiré : la liste suit toute seule (toutes les 4 secondes, tant que l'écran est ouvert).
  disc.timer = setInterval(() => {
    if ($("screen-disc").hidden || $(P.prefix).hidden) { clearInterval(disc.timer); disc.timer = null; return; }
    if (!disc.running) discRefreshDrives();
  }, 4000);
}

function renderDiscPanel() {
  if (disc.panel === "dvdv") renderDvd();
  else if (disc.panel === "cda") renderCda();
  else if (disc.panel === "isob") renderDiscIsob();
  else if (disc.panel === "era") renderDiscDrive("era");
  else renderDiscBurn();
}

/** Même règle que dans TAMGA (disc::burn_problem) : pourquoi on ne peut pas graver maintenant.
 *  `way` : « new » (disque vierge), « append » (ajout à un disque resté ouvert), « erase » (effacé d'abord). */
function discProblem(m, bytes, way) {
  if (way === true) way = "erase";
  if (!way) way = "new";
  if (!m) return "err.disc_no_media";
  if (!m.writable) return /ROM$/.test(m.kind) ? "err.disc_rom" : "err.disc_full";
  let room;
  if (m.blank) room = m.free || m.capacity;
  else if (way === "append" && m.appendable) room = m.free;
  else if (way === "erase" && m.erasable) room = m.capacity || m.free;
  else return m.appendable ? "err.disc_appendable" : m.erasable ? "err.disc_not_blank" : "err.disc_full";
  if (room && bytes + bytes / 50 + 2 * 1024 * 1024 > room) return "err.disc_too_big";
  return null;
}

/** Façons possibles sur un disque qui n'est pas vierge (ajouter, effacer), parmi celles de l'écran. */
function discWays(m, allow) {
  if (!m || m.blank || !m.writable) return [];
  return ["append", "erase"].filter(w => allow.includes(w) && (w === "append" ? m.appendable : m.erasable));
}

/** Le disque d'un graveur : lu précisément s'il l'a été, sinon ce que le système en dit. */
function discMedia(d) {
  if (!d || !d.media) return null;
  const p = disc.probes[d.id + "|" + d.media.kind + "|" + d.media.blank];
  return p || d.media;
}

function discMediaText(d) {
  if (!d.burner) return t("disc.reader");
  const m = discMedia(d);
  if (!m) return t("disc.media_none");
  if (m.blank) return t("disc.media_blank", { k: m.kind }) + (m.free ? " — " + t("disc.media_free", { s: fmtDiscSize(m.free) }) : "");
  if (m.appendable && !m.erasable) return t("disc.media_open", { k: m.kind }) + (m.free ? " — " + t("disc.media_free", { s: fmtDiscSize(m.free) }) : "");
  if (m.writable) return t("disc.media_rw", { k: m.kind });
  return /ROM$/.test(m.kind) ? t("disc.media_rom", { k: m.kind }) : t("disc.media_done", { k: m.kind });
}

async function discRefreshDrives() {
  let list = [];
  try { list = await invoke("disc_drives"); } catch (e) { console.error(e); }
  disc.drives = list || [];
  const P = DISC_PANELS[disc.panel];
  const bytes = P.bytes();
  const usable = (d, e) => P.problem ? !P.problem(discMedia(d), e) : discWays(discMedia(d), P.allow).concat(["new"]).some(w => (e || w === "new") && !discProblem(discMedia(d), bytes, w));
  const burners = disc.drives.filter(d => d.burner);
  if (!burners.some(d => d.id === disc.driveId)) {
    const pref = storageGet(DISC_DRIVE_KEY);
    const pick = burners.find(d => usable(d, false))
      || burners.find(d => usable(d, true))
      || burners.find(d => d.id === pref) || burners[0];
    disc.driveId = pick ? pick.id : "";
  }
  // Place libre exacte du disque choisi (lue une fois par disque).
  const cur = burners.find(d => d.id === disc.driveId);
  if (cur && cur.media) {
    const key = cur.id + "|" + cur.media.kind + "|" + cur.media.blank;
    if (!(key in disc.probes)) {
      disc.probes[key] = null;
      invoke("disc_probe", { id: cur.id }).then(m => { if (m) { disc.probes[key] = m; renderDiscPanel(); } }).catch(() => {});
    }
  }
  renderDiscPanel();
}

/** Taille utile des disques, du plus petit au plus grand (comme dans core/src/disc.rs). */
const DISC_SIZES = [["cd", 360000 * 2048], ["dvd", 2295104 * 2048], ["dvd_dl", 4173824 * 2048], ["bd", 12219392 * 2048], ["bd_dl", 24438784 * 2048], ["bd_xl", 48878592 * 2048]];

/** Barre de remplissage : ce qui sera gravé, sur la place du disque mis (ou, sans disque, du plus petit
 *  disque qui suffit). Vert : ça tient ; orange : plus de 90 % ; rouge : trop plein. */
function renderDiscFill(panel, m, way) {
  const P = DISC_PANELS[panel];
  const box = $(P.prefix + "-fill");
  if (!box) return;
  const bytes = P.bytes();
  if (!P.ready() || !bytes) { box.hidden = true; return; }
  if (P.audio) return renderCdaFill(box, m);
  // Une image gravée secteur par secteur prend sa taille exacte ; des fichiers, un peu plus (le système
  // de fichiers du disque).
  const raw = panel === "isob" && (discRaw(disc.isoFile) || (disc.isoFile && disc.isoFile.format === "iso"));
  const need = raw ? bytes : bytes + bytes / 50 + 2 * 1024 * 1024;
  let room = 0, name = "";
  if (m && m.writable) {
    if (m.blank) room = m.free || m.capacity;
    else if (way === "append" && m.appendable) room = m.free;
    else if (m.erasable) room = m.capacity || m.free;
    if (room) name = m.kind;
  }
  let guess = false;
  if (!room) {
    const sizes = panel === "isob" && discRaw(disc.isoFile) ? DISC_SIZES.slice(0, 1) : DISC_SIZES;
    const f = sizes.find(([, c]) => need <= c) || sizes[sizes.length - 1];
    room = f[1];
    name = t("disc.size_" + f[0]);
    guess = true;
  }
  const pct = need * 100 / room;
  const over = need > room;
  box.hidden = false;
  box.className = "disc-fill " + (over ? "over" : pct > 90 ? "warn" : "ok");
  $(P.prefix + "-fill-used").style.width = Math.min(100, Math.max(1, pct)).toFixed(1) + "%";
  $(P.prefix + "-fill-bar").setAttribute("aria-valuenow", String(Math.round(Math.min(100, pct))));
  // Comme sur la boîte : un CD « 700 Mo » se compte en 1024, un DVD « 4,7 Go » en 1000.
  const fmt = room < 1e9 ? fmtSize : fmtDisc;
  const v = { u: fmt(need), c: fmt(room), d: name, r: fmt(Math.max(0, room - need)), x: fmt(Math.max(0, need - room)), p: Math.round(pct) };
  $(P.prefix + "-fill-text").textContent = t(over ? (guess ? "disc.fill_over_none" : "disc.fill_over") : guess ? "disc.fill_guess" : "disc.fill_text", v);
}

/** Graveur (un seul : une ligne ; plusieurs : une liste ; aucun : la phrase), accord d'effacement,
 *  raison qui empêche de graver, bouton. */
function renderDiscDrive(panel) {
  const P = DISC_PANELS[panel];
  const px = P.prefix;
  const burners = disc.drives.filter(d => d.burner);
  const sel = $(px + "-drive");
  $(px + "-drive-row").hidden = disc.drives.length < 2;
  if (disc.drives.length >= 2) {
    const keep = sel.value;
    sel.innerHTML = "";
    disc.drives.forEach(d => {
      const o = el("option", "", d.name + (d.place ? " (" + d.place + ")" : "") + " — " + discMediaText(d));
      o.value = d.id;
      o.disabled = !d.burner;
      sel.appendChild(o);
    });
    sel.value = disc.driveId || keep;
  }
  const cur = burners.find(d => d.id === disc.driveId);
  $(px + "-drive-one").textContent = !disc.drives.length ? t("err.disc_no_drive")
    : disc.drives.length === 1 ? t("disc.drive") + " : " + disc.drives[0].name + " — " + discMediaText(disc.drives[0]) : "";
  const bytes = P.bytes();
  const erase = $(px + "-erase").checked;
  const m = cur ? discMedia(cur) : null;
  // Disque déjà gravé : ajouter (resté ouvert) et/ou effacer (réinscriptible).
  const ways = P.problem ? [] : discWays(m, P.allow);
  const both = ways.length === 2;
  if ($(px + "-ways")) $(px + "-ways").hidden = !both;
  if ($(px + "-append-note")) $(px + "-append-note").hidden = !(ways.length === 1 && ways[0] === "append");
  let way = "new";
  if (both) way = (document.querySelector("input[name='" + px + "-way']:checked") || {}).value || "append";
  else if (ways[0] === "append") way = "append";
  else if (ways[0] === "erase" && erase) way = "erase";
  disc.way[panel] = way;
  const problem = (e) => P.problem ? P.problem(m, e) : discProblem(m, bytes, e ? (both ? way : "erase") : way);
  let why = !disc.drives.length ? null : !cur ? "err.disc_no_drive" : problem(erase);
  // Une image ne s'ajoute pas à un disque resté ouvert : il faut un disque vierge.
  if (panel === "isob" && why === "err.disc_appendable") why = "err.disc_iso_blank";
  if (panel === "cda" && why === "err.disc_appendable") why = "err.audio_blank";
  if (panel === "dvdv" && why === "err.disc_appendable") why = "err.dvd_blank";
  if (panel === "dvdv" && dvdKind() === "dvd" && cur && m && m.family === "cd" && (m.blank || m.writable)) why = "err.dvd_needs_dvd";
  if (panel === "dvdv" && ["vcd", "svcd", "cvd"].includes(dvdKind()) && cur && m && m.family !== "cd" && (m.blank || m.writable)) why = "err.vcd_needs_cd";
  if (panel === "dvdv" && !why && dvdv.videos.length && !dvdv.est && dvdv.estErr) why = String(dvdv.estErr).split(":")[0];
  if (panel === "cda" && cur && m && m.family !== "cd" && (m.blank || m.writable)) why = "err.audio_needs_cd";
  const img = panel === "isob" ? disc.isoFile : null;
  if (img && img.sessions > 1) why = "err.discimg_sessions";
  else if (img && onWindows() && discRaw(img) && !img.windows) why = "err.discimg_windows_raw";
  else if (img && discRaw(img) && m && m.family !== "cd" && cur) why = "err.discimg_needs_cd";
  // Image qui ne peut pas aller sur ce disque, ou pas du tout ici : pas d'accord d'effacement à demander.
  const blocked = ["err.discimg_needs_cd", "err.discimg_sessions", "err.discimg_windows_raw"].includes(why);
  const needErase = !!cur && !blocked && (P.confirm ? P.confirm(m) : (!both && ways[0] === "erase"));
  const warn = P.confirm ? "err.disc_erase_confirm" : "err.disc_not_blank";
  $(px + "-erase-row").hidden = !needErase;
  if (!P.ready()) why = why && why !== warn ? why : P.empty;
  if (why === warn) why = null;
  $(px + "-why").hidden = !why && !needErase;
  $(px + "-why").textContent = why ? t(why) : needErase ? t(warn) : "";
  if (needErase && !erase) why = warn;
  $(px + "-go").disabled = disc.running || !cur || !!why || !P.ready();
  renderDiscOpts(panel, cur, m, needErase || way === "erase");
  renderDiscFill(panel, m, way);
  if (why === "err.disc_too_big" && $(px + "-fill") && !$(px + "-fill").hidden) $(px + "-why").hidden = true;
}

function renderDiscBurn() {
  const ul = $("disc-burn-list");
  ul.innerHTML = "";
  const info = disc.burnInfo;
  (info ? info.items : []).forEach((it, i) => {
    const li = el("li");
    const name = el("div", "b-name", it.name);
    name.appendChild(el("span", "b-detail", it.path + " — " + fmtDiscSize(it.bytes)));
    const rm = el("button", "b-remove", "×");
    rm.type = "button";
    rm.addEventListener("click", () => { disc.burnItems.splice(i, 1); discUpdateItems(); });
    li.append(name, rm);
    ul.appendChild(li);
  });
  ul.hidden = !ul.children.length;
  $("disc-burn-total").hidden = !info || !info.items.length;
  if (info && info.items.length) $("disc-burn-total").textContent = t("disc.total", { n: info.items.length, s: fmtDiscSize(info.bytes) });
  renderDiscDrive("burn");
}

/** L'image se grave secteur par secteur, sur un CD (musique, Vidéo CD…) ? */
function discRaw(f) {
  return !!f && f.raw && !(onWindows() && f.iso);
}

/** « Image Nero — 1 piste de données — 12 pistes de musique (47 min 12 s) — 650 Mo — tient sur un CD ». */
function discImageText(f) {
  const parts = [];
  if (f.format !== "iso") parts.push(t("disc.img_" + f.format));
  if (f.format !== "iso" || f.audio) {
    if (f.data) parts.push(t(f.data > 1 ? "disc.img_data_n" : "disc.img_data_1", { n: f.data }));
    if (f.audio) parts.push(t(f.audio > 1 ? "disc.img_audio_n" : "disc.img_audio_1", { n: f.audio, m: Math.floor(f.seconds / 60), s: String(f.seconds % 60).padStart(2, "0") }));
  }
  parts.push(fmtDiscSize(f.bytes));
  parts.push(discRaw(f) ? t("disc.img_on_cd") : t("disc.fits_" + (f.fits || "none")));
  return parts.join(" — ");
}

function renderDiscIsob() {
  const f = disc.isoFile;
  $("disc-isob-info").hidden = !f;
  if (f) {
    $("disc-isob-name").textContent = f.name + (f.label ? " — « " + f.label + " »" : "");
    $("disc-isob-stats").textContent = discImageText(f);
  }
  const raw = discRaw(f);
  $("disc-isob-raw-note").hidden = !raw;
  $("disc-isob-close-row").hidden = raw;
  renderDiscDrive("isob");
}

async function discUpdateItems() {
  disc.burnInfo = disc.burnItems.length ? await invoke("disc_items", { paths: disc.burnItems }) : null;
  if (disc.burnInfo && !$("disc-burn-label").dataset.edited) $("disc-burn-label").value = disc.burnInfo.label;
  if (!disc.burnInfo) { $("disc-burn-label").value = ""; delete $("disc-burn-label").dataset.edited; }
  renderDiscBurn();
}

async function discAddBurnItems(folder) {
  const f = await TAURI.dialog.open(folder ? { directory: true, multiple: true } : { multiple: true });
  if (!f) return;
  (Array.isArray(f) ? f : [f]).map(x => typeof x === "string" ? x : x.path).forEach(p => { if (!disc.burnItems.includes(p)) disc.burnItems.push(p); });
  discUpdateItems();
}

/** Images de disque que TAMGA lit (.iso et celles des autres programmes). */
const DISC_IMAGE_FILTERS = [{ name: "ISO, CUE/BIN, NRG, CCD, TOC, MDS, CDI, CHD, ISZ, ECM, MDX, DAA, GBI, UIF, C2D, CIF, B6T, CSO, GZ, XZ", extensions: ["iso", "cue", "bin", "nrg", "ccd", "img", "toc", "mds", "mdf", "cdi", "chd", "isz", "ecm", "mdx", "daa", "gbi", "uif", "c2d", "cif", "b5t", "b6t", "cso", "gz", "xz"] }, { name: "*", extensions: ["*"] }];

/** Image lue (ce qu'elle contient) ; image protégée : le champ du mot de passe apparaît. */
async function discReadImage(prefix, path, password) {
  $(prefix + "-status").hidden = true;
  try {
    const info = await invoke("disc_image_info", { path, password: password || null });
    info.password = password || null;
    $(prefix + "-pw-row").hidden = true;
    $(prefix + "-pw").value = "";
    return info;
  } catch (e) {
    const key = String(e && e.message ? e.message : e).split(/[\s:]/)[0];
    const pw = key === "err.discimg_password" || key === "err.discimg_bad_password";
    $(prefix + "-pw-row").hidden = !pw;
    $(prefix + "-pw-row").dataset.path = pw ? path : "";
    if (pw) setTimeout(() => $(prefix + "-pw").focus(), 50);
    discStatus(prefix + "-status", errText(e), false);
    return null;
  }
}

/** Image à graver : choisie, ou glissée sur TAMGA. */
async function discSetIso(path, password) {
  disc.isoFile = await discReadImage("disc-isob", path, password);
  renderDiscIsob();
}

async function discPickIso() {
  const f = await TAURI.dialog.open({ multiple: false, title: t("disc.isob_pick"), filters: DISC_IMAGE_FILTERS });
  if (f) await discSetIso(typeof f === "string" ? f : f.path);
}

/* --- Options de gravure (comme dans Nero) : vitesse, essai, vérification, plusieurs disques ---------- */
disc.speeds = {};  // vitesses acceptées et essai possible, par graveur et disque (clé : id + type + vierge)
const DISC_VERIFY_KEY = "tamga-disc-verify";

/** Vitesses du graveur avec le disque mis (lues une fois par disque), essai possible ou non. */
function renderDiscOpts(panel, cur, m, willErase) {
  const px = DISC_PANELS[panel].prefix;
  const sel = $(px + "-speed");
  if (!sel) return;
  const key = cur && m ? cur.id + "|" + m.kind + "|" + m.blank : "";
  const info = key ? disc.speeds[key] : null;
  if (key && !(key in disc.speeds)) {
    disc.speeds[key] = null;
    invoke("disc_speeds", { id: cur.id }).then(v => { disc.speeds[key] = v || { speeds: [] }; renderDiscPanel(); }).catch(() => { disc.speeds[key] = { speeds: [] }; });
  }
  const keep = sel.value;
  const list = info && info.speeds ? info.speeds : [];
  const wanted = [""].concat(list.map(v => String(v.kbps)));
  if ([...sel.options].map(o => o.value).join(",") !== wanted.join(",")) {
    sel.innerHTML = "";
    const o = el("option", "", t("disc.speed_max"));
    o.value = "";
    sel.appendChild(o);
    list.slice().reverse().forEach(v => {
      const x = el("option", "", t("disc.speed_x", { x: (Math.round(v.x * 10) / 10).toLocaleString(), k: v.kbps.toLocaleString() }));
      x.value = String(v.kbps);
      sel.appendChild(x);
    });
    sel.value = wanted.includes(keep) ? keep : "";
  }
  // Essai : seulement sous Linux, avec un CD-R/RW ou un DVD-R/RW ; jamais sur un disque à effacer.
  const why = onWindows() ? "err.disc_sim_windows" : info && info.sim ? info.sim : willErase ? "err.disc_sim_blank" : null;
  $(px + "-sim").disabled = !!why;
  if (why) $(px + "-sim").checked = false;
  $(px + "-sim-hint").textContent = why ? t(why) : t("disc.sim_hint");
  const ver = $(px + "-verify");
  if (ver && !ver.dataset.ready) {
    ver.dataset.ready = "1";
    ver.checked = storageGet(DISC_VERIFY_KEY) !== "0";
  }
  const parts = [sel.value ? sel.options[sel.selectedIndex].textContent : t("disc.speed_max_short")];
  if ($(px + "-sim").checked) parts.push(t("disc.sum_sim"));
  if (ver && ver.checked) parts.push(t("disc.sum_verify"));
  const n = discCopies(px);
  if (n > 1) parts.push(t("disc.sum_copies", { n }));
  $(px + "-opts-sum").textContent = "(" + parts.join(", ") + ")";
}

function discCopies(px) {
  const n = parseInt(($(px + "-copies") || {}).value, 10);
  return Number.isFinite(n) ? Math.min(99, Math.max(1, n)) : 1;
}

/** Options choisies sur l'écran (rien sur l'écran « effacer »). */
function discOptsFor(panel) {
  const px = DISC_PANELS[panel].prefix;
  if (!$(px + "-speed")) return { speed: null, simulate: false, verify: false, copies: 1 };
  const k = parseInt($(px + "-speed").value, 10);
  const ver = $(px + "-verify");
  return { speed: Number.isFinite(k) && k > 0 ? k : null, simulate: $(px + "-sim").checked && !$(px + "-sim").disabled, verify: !!(ver && ver.checked), copies: discCopies(px) };
}

/** « 3 min », « 40 s ». */
function fmtLeft(sec) {
  return sec >= 90 ? t("disc.left_min", { n: Math.round(sec / 60) }) : t("disc.left_s", { n: Math.max(1, Math.round(sec / 5) * 5) });
}

/** Plusieurs disques : attend un disque vierge dans le graveur (TAMGA le voit tout seul). */
function discWaitNext(id, n, total, bytes) {
  return new Promise(resolve => {
    const d = $("disc-next");
    $("disc-next-title").textContent = t("disc.next_title", { n, total });
    $("disc-next-text").textContent = t("disc.next_text", { n: n - 1, total });
    let done = false, timer = null;
    const end = ok => {
      if (done) return;
      done = true;
      clearInterval(timer);
      if (d.open) d.close();
      resolve(ok);
    };
    timer = setInterval(async () => {
      let list = [];
      try { list = await invoke("disc_drives"); } catch (e) { return; }
      const cur = (list || []).find(x => x.id === id);
      const m = cur && cur.media;
      if (m && m.blank && !discProblem(m, bytes, "new")) end(true);
    }, 3000);
    $("disc-next-stop").onclick = () => end(false);
    d.onclose = () => end(false);
    if (typeof Sons !== "undefined") Sons.play("success");
    d.showModal();
  });
}

/** Gravure (fichiers ou image), avec les étapes : outil (Linux), préparation, essai, effacement, gravure,
 *  fermeture, vérification ; un disque après l'autre s'il en faut plusieurs. */
async function discRun(panel, command, args) {
  const P = DISC_PANELS[panel];
  const cur = disc.drives.find(d => d.id === disc.driveId);
  if (!cur || disc.running || !P.ready()) return;
  const way = disc.way[panel] || "new";
  const erase = way === "erase";
  const m = discMedia(cur);
  const img = panel === "isob" ? disc.isoFile : null;
  const raw = discRaw(img);
  const opts = discOptsFor(panel);
  if (panel !== "era" && !P.audio) storageSet(DISC_VERIFY_KEY, opts.verify ? "1" : "0");
  const toolsCmd = P.tools ? P.tools() : P.audio ? "audio_tools" : "disc_tools";
  const toolsArgs = P.toolsArgs ? P.toolsArgs() : { raw };
  let missing = await invoke(toolsCmd, toolsArgs).catch(() => []);
  const agreed = await codecsAgreed(missing);
  if (!agreed) return;
  if (agreed === "skip") missing = missing.filter(x => !["rpmfusion", "packman", "optional"].includes(x));
  $("busy-log").textContent = "";
  $("busy-log").hidden = false;
  busy("disc.busy_burn", cur.name);
  const ol = $("busy-steps");
  const live = $("busy-live");
  live.hidden = true;
  $("busy-gauge1-name").textContent = t(onWindows() ? "disc.buf_windows" : "disc.buf_fifo");
  // Étapes d'un disque (le premier : outils aussi).
  const vk = args.plan && args.plan.kind;
  const isFile = FILE_KINDS.includes(vk);
  const convKey = isFile ? "vfile.step_convert" : vk ? "vcd.step_convert" : "dvd.step_convert";
  const prepKey = P.audio ? "cda.step_convert" : P.dvd ? convKey : "disc.step_prepare";
  const prepares = P.audio || P.dvd || (img && img.format !== "iso");
  const steps = (first, willErase) => {
    const prepare = P.dvd ? (isFile ? [convKey] : [convKey].concat(args.plan && args.plan.menu ? ["dvd.step_menu"] : [], vk ? [] : ["dvd.step_author"], ["dvd.step_image"])) : prepares ? [prepKey] : [];
    const keys = panel === "era" ? (first && missing.length ? ["disc.step_tools"] : []).concat(["disc.step_erase"])
      : (first && missing.length ? ["disc.step_tools"] : []).concat(prepare, opts.simulate ? ["disc.step_sim"] : [], willErase ? ["disc.step_erase"] : [], ["disc.step_write", "disc.step_close"], opts.verify ? ["disc.step_verify"] : []);
    ol.innerHTML = "";
    keys.forEach((k, n) => { const li = el("li", n ? "" : "now", t(k)); li.dataset.key = k; ol.appendChild(li); });
    ol.hidden = false;
  };
  const step = k => { let seen = false; [...ol.children].forEach(li => { if (li.dataset.key === k) { li.className = "now"; seen = true; } else li.className = seen ? "" : "done"; }); };
  let phase = "write", copy = 1, w0 = null, lastPct = 0, lastStage = "";
  const head = () => cur.name + (opts.copies > 1 ? " — " + t("disc.copy_of", { n: copy, total: opts.copies }) : "");
  const gauge = (n, v) => {
    const row = n === 1 ? $("busy-gauge1").closest(".busy-gauge") : $("busy-gauge2-row");
    row.hidden = v === null;
    if (v === null) return;
    $("busy-gauge" + n).style.width = Math.max(1, v) + "%";
    $("busy-gauge" + n + "-pct").textContent = v + " %";
    row.classList.toggle("low", v < 30 && lastPct > 2 && lastPct < 98);
  };
  disc.running = true;
  let un = null;
  if (TAURI && TAURI.event) un = await TAURI.event.listen("disc-burn", ev => {
    const p = ev.payload || {};
    const stage = String(p.stage || "");
    if (stage.startsWith("live ")) {
      const [, f, b, x] = stage.split(" ");
      const num = v => v === "-" || v === undefined ? null : Number(v);
      live.hidden = false;
      gauge(1, num(f));
      gauge(2, num(b));
      const left = w0 && lastPct - w0.p >= 2 && lastPct < 100 ? (Date.now() - w0.t) / 1000 / (lastPct - w0.p) * (100 - lastPct) : null;
      const parts = [];
      if (num(x)) parts.push(t("disc.live_speed", { x: num(x).toLocaleString(undefined, { maximumFractionDigits: 1 }) }));
      if (left !== null) parts.push(t("disc.left", { t: fmtLeft(left) }));
      $("busy-speed").textContent = parts.join(" — ");
      return;
    }
    if (stage === "reload") { $("busy-file").textContent = head() + " — " + t("disc.reload"); return; }
    let key = { prepare: prepKey, convert: convKey, menu: "dvd.step_menu", author: "dvd.step_author", image: "dvd.step_image", erase: "disc.step_erase", write: "disc.step_write", close: "disc.step_close", verify: "disc.step_verify" }[stage] || "disc.step_write";
    if (phase === "sim" && (stage === "write" || stage === "close")) key = "disc.step_sim";
    if (phase === "write" && stage === "prepare" && opts.simulate) key = "disc.step_write";
    step(key);
    if (stage !== lastStage) { w0 = null; lastStage = stage; }
    lastPct = p.pct;
    if ((stage === "write" || stage === "verify") && p.pct > 0 && !w0) w0 = { t: Date.now(), p: p.pct };
    if (stage === "close" || stage === "verify") live.hidden = stage === "verify" ? true : live.hidden;
    $("busy-file").textContent = head() + (stage === "close" ? "" : " — " + p.pct + " %");
  });
  let ok = false, msg = "", made = 0;
  try {
    if (missing.length) { step("disc.step_tools"); await invoke(toolsCmd + "_install", toolsArgs); }
    for (copy = 1; copy <= opts.copies; copy++) {
      if (copy > 1) {
        if (!await discWaitNext(cur.id, copy, opts.copies, P.bytes())) break;
        disc.probes = {};
      }
      const media = copy === 1 ? m : null;
      const willErase = copy === 1 && (panel === "era" || erase) && media && !media.blank;
      steps(copy === 1, willErase);
      const base = Object.assign({ id: cur.id, erase: copy === 1 && erase, way: copy === 1 ? way : "new", close: $(P.prefix + "-close") ? $(P.prefix + "-close").checked : true }, args);
      live.hidden = true;
      if (opts.simulate) {
        // Essai d'abord : tout se passe comme une gravure, le laser reste éteint.
        phase = "sim";
        step(prepares ? prepKey : "disc.step_sim");
        await invoke(command, Object.assign({}, base, { options: { speed: opts.speed, simulate: true, verify: false } }));
      }
      phase = "write";
      w0 = null;
      lastStage = "";
      step(prepares && !opts.simulate ? prepKey : willErase || panel === "era" ? "disc.step_erase" : "disc.step_write");
      const extra = panel === "era" ? {} : { options: { speed: opts.speed, simulate: false, verify: opts.verify } };
      await invoke(command, Object.assign({}, base, extra));
      made++;
    }
    ok = made > 0;
    msg = t(panel === "era" ? "disc.erase_done" : opts.copies > 1 ? (opts.verify ? "disc.copies_verified" : "disc.copies_done") : opts.verify ? "disc.burn_verified" : "disc.burn_done", { n: made });
    storageSet(DISC_DRIVE_KEY, cur.id);
  } catch (e) {
    msg = (made ? t("disc.copies_done", { n: made }) + "\n\n" : "") + errText(e);
  }
  if (un) un();
  if (P.audio) invoke("audio_forget").catch(() => {});
  if (P.dvd) invoke(fileKind() ? "vfile_forget" : dvdKind() === "dvd" ? "dvd_forget" : "vcd_forget").catch(() => {});
  disc.running = false;
  live.hidden = true;
  const log = $("busy-log").textContent.trim().split("\n").slice(-15).join("\n");
  stopBusy();
  $("busy-log").hidden = true;
  disc.probes = {};
  disc.speeds = {};
  openDisc(panel);
  discStatus(P.prefix + "-status", msg + (!ok && log ? "\n\n" + log : ""), ok);
  if (typeof Sons !== "undefined") Sons.play(ok ? "success" : "error");
}

/* --- CD audio : morceaux de musique (ou son de vidéos) convertis et gravés d'un coup ---------------- */
const cda = { songs: [], reading: false };
const CDA_MUSIC = ["mp3", "flac", "wav", "wave", "ogg", "oga", "opus", "m4a", "aac", "alac", "wma", "aif", "aiff", "aifc", "ape", "wv", "mka", "mp2", "mpc", "ac3", "dts", "tta", "caf", "au", "m4b", "m4p"];
const CDA_VIDEO = ["mp4", "m4v", "mkv", "webm", "avi", "mov", "wmv", "flv", "mpg", "mpeg", "vob", "ts", "m2ts", "mts", "3gp", "ogv", "divx", "asf"];

function isMusicPath(p) { return CDA_MUSIC.includes(String(p).split(".").pop().toLowerCase()); }

/** Place du CD (secteurs de 1/75 s) : 2 s avant le premier morceau, 4 s au moins par morceau, pauses. */
function cdaSectors() {
  if (!cda.songs.length) return 0;
  const pause = parseInt($("cda-pause").value || "2", 10) || 0;
  return 150 + cda.songs.reduce((a, s) => a + Math.max(300, Math.ceil(s.seconds * 75)), 0) + (cda.songs.length - 1) * pause * 75;
}

/** « 47 min 05 s » (secteurs). */
function fmtCdaTime(sectors) {
  const s = Math.round(sectors / 75);
  return t("cda.min", { m: Math.floor(s / 60), s: String(s % 60).padStart(2, "0") });
}

async function cdaAdd(paths) {
  if (!paths || !paths.length || disc.running) return;
  cda.reading = true;
  $("cda-reading").hidden = false;
  let r = null;
  try { r = await invoke("audio_songs", { paths }); } catch (e) { console.error(e); }
  cda.reading = false;
  $("cda-reading").hidden = true;
  const bad = [];
  if (r) {
    (r.songs || []).forEach(s => {
      if (cda.songs.some(x => x.path === s.path)) return;
      if (cda.songs.length >= 99) { bad.push(baseName(s.path) + " — " + t("err.audio_too_many")); return; }
      cda.songs.push({ path: s.path, name: s.name, title: s.title || s.name, artist: s.artist || "", album: s.album || "", seconds: s.seconds, video: !!s.video });
      // Titre et artiste du CD : ceux de l'album, s'ils sont notés dans les fichiers.
      if (!$("cda-title").value && s.album) $("cda-title").value = s.album;
      if (!$("cda-artist").value && s.artist) $("cda-artist").value = s.artist;
    });
    (r.bad || []).forEach(b => bad.push(baseName(b.path) + " — " + errText(b.error)));
  }
  $("cda-bad").hidden = !bad.length;
  $("cda-bad").textContent = bad.length ? t("cda.bad") + "\n" + bad.join("\n") : "";
  renderDiscPanel();
}

async function cdaPick(folder) {
  const f = await TAURI.dialog.open(folder ? { directory: true, multiple: true } : { multiple: true, filters: [{ name: t("cda.music"), extensions: CDA_MUSIC.concat(CDA_VIDEO) }, { name: "*", extensions: ["*"] }] });
  if (!f) return;
  cdaAdd((Array.isArray(f) ? f : [f]).map(x => typeof x === "string" ? x : x.path));
}

function cdaMove(i, d) {
  const j = i + d;
  if (j < 0 || j >= cda.songs.length) return;
  [cda.songs[i], cda.songs[j]] = [cda.songs[j], cda.songs[i]];
  renderCda();
}

function renderCda() {
  const pause = $("cda-pause");
  if (pause.dataset.lang !== currentLang) {
    const keep = pause.value || "2";
    pause.dataset.lang = currentLang;
    pause.innerHTML = "";
    for (let n = 0; n <= 10; n++) {
      const o = el("option", "", t(n === 0 ? "cda.pause_0" : n === 2 ? "cda.pause_2" : "cda.pause_n", { n }));
      o.value = String(n);
      pause.appendChild(o);
    }
    pause.value = keep;
  }
  const ol = $("cda-list");
  // Les titres se gardent pendant qu'on tape : la liste n'est refaite que si elle a changé.
  const sig = cda.songs.map(s => s.path).join("\n") + "|" + currentLang + "|" + disc.running;
  if (ol.dataset.sig !== sig) {
    ol.dataset.sig = sig;
    ol.innerHTML = "";
    cda.songs.forEach((s, i) => {
      const li = el("li");
      li.appendChild(el("span", "cda-num", String(i + 1)));
      const title = el("input");
      title.value = s.title;
      title.placeholder = s.name;
      title.maxLength = 80;
      title.setAttribute("aria-label", t("cda.song_title"));
      title.addEventListener("input", () => { s.title = title.value; });
      const artist = el("input");
      artist.value = s.artist;
      artist.placeholder = t("cda.artist");
      artist.maxLength = 80;
      artist.setAttribute("aria-label", t("cda.artist"));
      artist.addEventListener("input", () => { s.artist = artist.value; });
      const time = el("span", "cda-time", fmtCdaTime(Math.ceil(s.seconds * 75)).replace(" min ", ":").replace(" s", ""));
      const btns = el("span", "cda-btns");
      [["↑", "cda.up", () => cdaMove(i, -1), i === 0], ["↓", "cda.down", () => cdaMove(i, 1), i === cda.songs.length - 1], ["×", "cda.remove", () => { cda.songs.splice(i, 1); renderCda(); }, false]].forEach(([txt, key, fn, off]) => {
        const b = el("button", "", txt);
        b.type = "button";
        b.title = t(key);
        b.setAttribute("aria-label", t(key));
        b.disabled = off || disc.running;
        b.addEventListener("click", fn);
        btns.appendChild(b);
      });
      li.append(title, artist, time, btns);
      const file = el("span", "cda-file", baseName(s.path) + (s.video ? " — " + t("cda.video") : ""));
      li.appendChild(file);
      ol.appendChild(li);
    });
  }
  ol.hidden = !cda.songs.length;
  const total = cda.songs.reduce((a, s) => a + Math.ceil(s.seconds * 75), 0);
  $("cda-total").hidden = !cda.songs.length;
  $("cda-total").textContent = t("cda.total", { n: cda.songs.length, t: fmtCdaTime(total) });
  // CD-TEXT : seulement sous Linux (Windows ne sait pas l'écrire).
  const win = onWindows();
  $("cda-cdtext").disabled = win;
  if (win) $("cda-cdtext").checked = false;
  $("cda-cdtext-hint").textContent = t(win ? "cda.cdtext_windows" : "cda.cdtext_hint");
  $("cda-names").hidden = !$("cda-cdtext").checked;
  renderDiscDrive("cda");
}

/** Barre de remplissage du CD audio, en minutes (sans disque : un CD de 80 minutes). */
function renderCdaFill(box, m) {
  const need = cdaSectors();
  let room = 0, name = "";
  if (m && m.writable && m.family === "cd") {
    room = Math.floor((m.blank ? (m.free || m.capacity) : (m.capacity || m.free) || 0) / 2048);
    name = m.kind;
  }
  const guess = !room;
  if (guess) room = 360000;
  const pct = need * 100 / room;
  const over = need > room;
  box.hidden = false;
  box.className = "disc-fill " + (over ? "over" : pct > 90 ? "warn" : "ok");
  $("disc-cda-fill-used").style.width = Math.min(100, Math.max(1, pct)).toFixed(1) + "%";
  $("disc-cda-fill-bar").setAttribute("aria-valuenow", String(Math.round(Math.min(100, pct))));
  const v = { u: fmtCdaTime(need), c: fmtCdaTime(room), d: name, r: fmtCdaTime(Math.max(0, room - need)), x: fmtCdaTime(Math.max(0, need - room)) };
  $("disc-cda-fill-text").textContent = t(over ? (guess ? "cda.fill_over_none" : "cda.fill_over") : guess ? "cda.fill_guess" : "cda.fill_text", v);
}

function cdaPlan() {
  return {
    songs: cda.songs.map(s => ({ path: s.path, title: (s.title || "").trim(), artist: (s.artist || "").trim() })),
    pause: parseInt($("cda-pause").value || "2", 10) || 0,
    title: $("cda-title").value.trim(),
    artist: $("cda-artist").value.trim(),
    cdtext: $("cda-cdtext").checked && !$("cda-cdtext").disabled,
  };
}

function cdaBurn() {
  return discRun("cda", "audio_burn", { plan: cdaPlan() });
}

/* --- DVD vidéo : n'importe quelles vidéos en DVD de salon (PAL ou NTSC, chapitres) --------------------- */
const dvdv = { videos: [], est: null, estErr: null, estSig: "", seq: 0 };

async function dvdAdd(paths) {
  if (!paths || !paths.length || disc.running) return;
  // ffmpeg lit les vidéos : TAMGA l'installe d'abord s'il manque.
  if (!(await invoke("video_has_ffmpeg").catch(() => true))) {
    busy("vfile.busy_ffmpeg", "ffmpeg");
    try { await invoke("video_ffmpeg_install"); } catch (e) { console.error(e); }
    stopBusy();
    openDisc("dvdv");
  }
  $("dvd-reading").hidden = false;
  let r = null;
  try { r = await invoke("dvd_videos", { paths }); } catch (e) { console.error(e); }
  $("dvd-reading").hidden = true;
  const bad = [];
  if (r) {
    (r.videos || []).forEach(v => {
      if (dvdv.videos.some(x => x.path === v.path)) return;
      dvdv.videos.push(Object.assign({}, v));
    });
    (r.bad || []).forEach(b => bad.push(baseName(b.path) + " — " + errText(b.error)));
  }
  if (!$("dvd-title").value && dvdv.videos.length) $("dvd-title").value = dvdv.videos[0].title || dvdv.videos[0].name;
  $("dvd-bad").hidden = !bad.length;
  $("dvd-bad").textContent = bad.length ? t("dvd.bad") + "\n" + bad.join("\n") : "";
  renderDiscPanel();
}

async function dvdPick(folder) {
  const exts = ["mp4", "m4v", "mkv", "webm", "avi", "mov", "wmv", "flv", "mpg", "mpeg", "vob", "ts", "m2ts", "mts", "3gp", "ogv", "divx", "asf", "mxf", "dv"];
  const f = await TAURI.dialog.open(folder ? { directory: true, multiple: true } : { multiple: true, filters: [{ name: t("dvd.videos"), extensions: exts }, { name: "*", extensions: ["*"] }] });
  if (!f) return;
  dvdAdd((Array.isArray(f) ? f : [f]).map(x => typeof x === "string" ? x : x.path));
}

function dvdMove(i, d) {
  const j = i + d;
  if (j < 0 || j >= dvdv.videos.length) return;
  [dvdv.videos[i], dvdv.videos[j]] = [dvdv.videos[j], dvdv.videos[i]];
  renderDvd();
}

/** Sorte de disque vidéo choisie : dvd, vcd, svcd, cvd, ou fichiers vidéo (divx, mkv, hevc, mp4). */
function dvdKind() {
  return ($("dvd-kind") && $("dvd-kind").value) || "dvd";
}

const FILE_KINDS = ["divx", "mkv", "hevc", "mp4"];

/** Fichiers vidéo sur un disque de données (DivX, MKV, MP4) ? */
function fileKind() {
  return FILE_KINDS.includes(dvdKind());
}

/** Place du disque mis, quel qu'il soit (octets), ou rien (TAMGA compte alors un DVD de 4,7 Go). */
function anyCapacity() {
  const cur = disc.drives.find(d => d.id === disc.driveId);
  const m = cur ? discMedia(cur) : null;
  if (!m || !m.writable) return null;
  return (m.blank ? (m.free || m.capacity) : (m.capacity || m.free)) || null;
}

/** RPM Fusion (Fedora) ou Packman (openSUSE) : demandé une fois ; ensuite TAMGA le fait tout seul. */
function codecsAgreed(missing) {
  const src = (missing || []).find(x => x === "rpmfusion" || x === "packman");
  if (!src || storageGet("tamga-codecs-ok") === "1") return Promise.resolve(true);
  return new Promise(resolve => {
    const d = $("codecs-ask");
    $("codecs-ask-text").textContent = t("vfile.codecs_" + src);
    let done = false;
    // Refusé : si ce format se fait aussi sans (OpenH264), on continue sans rien installer.
    const optional = (missing || []).includes("optional");
    const end = ok => { if (done) return; done = true; if (d.open) d.close(); if (ok) storageSet("tamga-codecs-ok", "1"); resolve(ok ? true : optional ? "skip" : false); };
    $("codecs-ask-yes").onclick = () => end(true);
    $("codecs-ask-no").onclick = () => end(false);
    d.onclose = () => end(false);
    d.showModal();
  });
}

/** Secteurs du CD mis (CD vidéo), ou rien (TAMGA compte alors un CD de 80 minutes). */
function vcdSectors() {
  const cur = disc.drives.find(d => d.id === disc.driveId);
  const m = cur ? discMedia(cur) : null;
  if (!m || m.family !== "cd" || !m.writable) return null;
  const b = (m.blank ? (m.free || m.capacity) : (m.capacity || m.free)) || 0;
  return b ? Math.floor(b / 2048) : null;
}

/** Place du DVD mis (octets), ou rien (TAMGA compte alors un DVD de 4,7 Go). */
function dvdCapacity() {
  const cur = disc.drives.find(d => d.id === disc.driveId);
  const m = cur ? discMedia(cur) : null;
  if (!m || m.family !== "dvd" || !m.writable) return null;
  return (m.blank ? (m.free || m.capacity) : (m.capacity || m.free)) || null;
}

/** Ce que TAMGA choisira (taille d'image, qualité), recalculé quand les vidéos ou les réglages changent. */
function dvdEstimate() {
  const kind = dvdKind();
  const file = FILE_KINDS.includes(kind);
  const tracks = kind === "dvd" && typeof audioCount === "function" ? [audioCount(), subCount()] : [1, 0];
  const sig = JSON.stringify([kind, dvdv.videos.map(v => v.path), $("dvd-norm").value, $("dvd-fill").checked, file ? anyCapacity() : kind === "dvd" ? dvdCapacity() : vcdSectors(), tracks]);
  if (sig === dvdv.estSig) return;
  dvdv.estSig = sig;
  if (!dvdv.videos.length) { dvdv.est = null; dvdv.estErr = null; return; }
  const seq = ++dvdv.seq;
  const seconds = dvdv.videos.map(v => v.seconds);
  const ask = file
    ? invoke("vfile_estimate", { kind, videos: dvdv.videos, fill: $("dvd-fill").checked, capacity: anyCapacity() })
    : kind === "dvd"
    ? invoke("dvd_estimate", { seconds, dars: dvdv.videos.map(v => v.dar), norm: $("dvd-norm").value, fill: $("dvd-fill").checked, capacity: dvdCapacity(), audios: tracks[0], subs: tracks[1] })
    : invoke("vcd_estimate", { kind, seconds, norm: $("dvd-norm").value, fill: kind !== "vcd" && $("dvd-fill").checked, sectors: vcdSectors() });
  ask
    .then(e => { if (seq === dvdv.seq) { dvdv.est = e; dvdv.estErr = null; renderDvd(); } })
    .catch(e => { if (seq === dvdv.seq) { dvdv.est = null; dvdv.estErr = e; renderDvd(); } });
}

function dvdQualityText(e) {
  const k = e.video_kbps;
  const q = k >= 7000 ? "dvd.q_excellent" : k >= 5000 ? "dvd.q_very_good" : k >= 3500 ? "dvd.q_good" : k >= 2000 ? "dvd.q_ok" : "dvd.q_low";
  return t("dvd.quality", { q: t(q), w: e.width, h: e.height, r: e.wide ? "16:9" : "4:3", k: Number(k).toLocaleString(currentLang) }) + (e.at_max ? " " + t("dvd.at_max") : "");
}

function vcdQualityText(e, kind) {
  const k = e.video_kbps;
  const q = kind === "vcd" ? "vcd.q_vcd" : k >= 2300 ? "dvd.q_very_good" : k >= 1700 ? "dvd.q_good" : k >= 1100 ? "dvd.q_ok" : "dvd.q_low";
  return t("dvd.quality", { q: t(q), w: e.width, h: e.height, r: "4:3", k: Number(k).toLocaleString(currentLang) }) + (e.at_max ? " " + t("vcd.at_max") : "");
}

function vfileQualityText(e, kind) {
  const k = e.kbps;
  const q = (kind === "divx" ? [3000, 1800, 1100, 600] : kind === "hevc" ? [6000, 3000, 1500, 600] : [9000, 5000, 2500, 1000]).findIndex(x => k >= x);
  const qk = ["dvd.q_excellent", "dvd.q_very_good", "dvd.q_good", "dvd.q_ok"][q] || "dvd.q_low";
  return t("vfile.quality", { q: t(qk), w: e.width, h: e.height, k: Number(k).toLocaleString(currentLang) }) + (e.at_max ? " " + t("vfile.at_max") : "");
}

function renderDvd() {
  const win = onWindows();
  const file = fileKind();
  $("dvd-windows").hidden = !win || file;
  $("dvd-windows").textContent = t(dvdKind() === "dvd" ? "err.dvd_windows" : "err.vcd_windows");
  const ol = $("dvd-list");
  const sig = dvdv.videos.map(v => v.path + ":" + (v.subs || []).length).join("\n") + "|" + currentLang + "|" + disc.running + "|" + dvdKind();
  if (ol.dataset.sig !== sig) {
    ol.dataset.sig = sig;
    ol.innerHTML = "";
    dvdv.videos.forEach((v, i) => {
      const li = el("li");
      li.appendChild(el("span", "cda-num", String(i + 1)));
      li.appendChild(el("span", "dvd-name", v.title || v.name));
      li.appendChild(el("span", "cda-time dvd-size", v.width + "×" + v.height + (v.dar > 1.55 ? " · 16:9" : v.dar < 1 ? " · ↕" : " · 4:3")));
      li.appendChild(el("span", "cda-time", fmtCdaTime(Math.ceil(v.seconds * 75)).replace(" min ", ":").replace(" s", "")));
      const btns = el("span", "cda-btns");
      [["↑", "cda.up", () => dvdMove(i, -1), i === 0], ["↓", "cda.down", () => dvdMove(i, 1), i === dvdv.videos.length - 1], ["×", "cda.remove", () => { dvdv.videos.splice(i, 1); renderDvd(); }, false]].forEach(([txt, key, fn, off]) => {
        const b = el("button", "", txt);
        b.type = "button";
        b.title = t(key);
        b.setAttribute("aria-label", t(key));
        b.disabled = off || disc.running;
        b.addEventListener("click", fn);
        btns.appendChild(b);
      });
      li.appendChild(btns);
      li.appendChild(el("span", "cda-file", baseName(v.path) + (v.audio ? "" : " — " + t("dvd.no_sound"))));
      // DVD : langues de la vidéo, et ses sous-titres (un fichier peut être ajouté).
      if (dvdKind() === "dvd" && typeof langsOfVideo === "function") {
        const info = el("span", "cda-file dvd-langs-line", langsOfVideo(v));
        const add = el("button", "link-btn small", t("dvdl.add_short"));
        add.type = "button";
        add.disabled = disc.running;
        add.addEventListener("click", () => langsAddSub(i));
        info.appendChild(add);
        li.appendChild(info);
      }
      ol.appendChild(li);
    });
  }
  ol.hidden = !dvdv.videos.length;
  const total = dvdv.videos.reduce((a, v) => a + v.seconds, 0);
  $("dvd-total").hidden = !dvdv.videos.length;
  $("dvd-total").textContent = t("dvd.total", { n: dvdv.videos.length, t: fmtCdaTime(Math.ceil(total * 75)) });
  // VCD, SVCD, CVD : pas de chapitres ni de menu ; le VCD a une qualité fixe.
  const kind = dvdKind();
  const cd = kind !== "dvd";
  $("dvd-chapters-row").hidden = cd;
  $("dvd-menu-box").hidden = cd;
  $("dvd-norm-row").hidden = file;
  $("vfile-note").hidden = !file;
  $("vcd-fill-note").hidden = kind !== "vcd";
  // VCD : la case est éteinte (qualité fixe) ; on retrouve le choix d'avant en changeant de sorte.
  const fill = $("dvd-fill");
  if (kind === "vcd" && !fill.disabled) { dvdv.fillWas = fill.checked; fill.checked = false; fill.disabled = true; }
  else if (kind !== "vcd" && fill.disabled) { fill.disabled = false; fill.checked = dvdv.fillWas !== false; }
  fill.closest("label").classList.toggle("off", kind === "vcd");
  $("dvd-iso").textContent = t(file ? "vfile.save" : cd ? "vcd.image" : "dvd.iso");
  $("disc-dvdv-go").textContent = t(file ? "vfile.go" : cd ? "vcd.go_" + kind : "dvd.go");
  dvdEstimate();
  $("dvd-quality").hidden = !dvdv.est;
  if (dvdv.est) $("dvd-quality").textContent = file ? vfileQualityText(dvdv.est, kind) : cd ? vcdQualityText(dvdv.est, kind) : dvdQualityText(dvdv.est);
  $("dvd-iso").disabled = disc.running || (win && !file) || !dvdv.videos.length || !dvdv.est;
  if (typeof renderDvdLangs === "function") renderDvdLangs();
  if (typeof renderDvdMenu === "function") renderDvdMenu();
  renderDiscDrive("dvdv");
  if (win && !file) $("disc-dvdv-go").disabled = true;
}

/** Ce qu'il faut faire, menu compris (ses pages sont dessinées ici, avec les images des vidéos). */
async function dvdPlan() {
  return {
    videos: dvdv.videos.map(v => v.path),
    norm: $("dvd-norm").value,
    fill: $("dvd-fill").checked,
    chapters: parseInt($("dvd-chapters").value, 10) || 0,
    title: $("dvd-title").value.trim(),
    menu: typeof menuForPlan === "function" ? await menuForPlan() : null,
    ...(typeof langsForPlan === "function" ? langsForPlan() : {}),
  };
}

/** Plan d'un VCD, SVCD ou CVD. */
function vcdPlan() {
  return {
    videos: dvdv.videos.map(v => v.path),
    kind: dvdKind(),
    norm: $("dvd-norm").value,
    fill: dvdKind() !== "vcd" && $("dvd-fill").checked,
    title: $("dvd-title").value.trim(),
  };
}

/** Plan des fichiers vidéo (DivX, MKV, MP4). */
function vfilePlan() {
  return { videos: dvdv.videos.map(v => v.path), kind: dvdKind(), fill: $("dvd-fill").checked, title: $("dvd-title").value.trim() };
}

async function dvdBurn() {
  if (disc.running) return;
  if (fileKind()) return discRun("dvdv", "vfile_burn", { plan: vfilePlan() });
  if (dvdKind() !== "dvd") return discRun("dvdv", "vcd_burn", { plan: vcdPlan() });
  return discRun("dvdv", "dvd_burn", { plan: await dvdPlan() });
}

/** Enregistre seulement l'image .iso du DVD (sans graver). */
/** Enregistre seulement les vidéos converties dans un dossier (clé USB, télé, ordinateur). */
async function vfileSave() {
  const f = await TAURI.dialog.open({ directory: true, multiple: false });
  if (!f) return;
  const dir = typeof f === "string" ? f : f.path;
  const kind = dvdKind();
  let missing = await invoke("vfile_tools", { kind, burn: false }).catch(() => []);
  const agreed = await codecsAgreed(missing);
  if (!agreed) return;
  if (agreed === "skip") missing = missing.filter(x => !["rpmfusion", "packman", "optional"].includes(x));
  busy("vfile.busy_save", baseName(dir));
  const ol = $("busy-steps");
  const keys = (missing.length ? ["disc.step_tools"] : []).concat(["vfile.step_convert"]);
  ol.innerHTML = "";
  keys.forEach((k, n) => { const li = el("li", n ? "" : "now", t(k)); li.dataset.key = k; ol.appendChild(li); });
  ol.hidden = false;
  const step = k => { let seen = false; [...ol.children].forEach(li => { if (li.dataset.key === k) { li.className = "now"; seen = true; } else li.className = seen ? "" : "done"; }); };
  disc.running = true;
  let un = null;
  if (TAURI && TAURI.event) un = await TAURI.event.listen("disc-burn", ev => {
    const p = ev.payload || {};
    if (p.stage !== "convert") return;
    step("vfile.step_convert");
    $("busy-file").textContent = baseName(dir) + " — " + p.pct + " %";
  });
  let ok = false, msg = "";
  try {
    if (missing.length) { step("disc.step_tools"); await invoke("vfile_tools_install", { kind, burn: false }); }
    const n = await invoke("vfile_save", { plan: vfilePlan(), dir, capacity: anyCapacity() });
    ok = true;
    msg = t("vfile.save_done", { n, dir });
  } catch (e) {
    msg = errText(e);
  }
  if (un) un();
  disc.running = false;
  stopBusy();
  openDisc("dvdv");
  discStatus("disc-dvdv-status", msg, ok);
  if (typeof Sons !== "undefined") Sons.play(ok ? "success" : "error");
}

async function dvdSaveIso() {
  if (disc.running || !dvdv.videos.length) return;
  if (fileKind()) return vfileSave();
  const cd = dvdKind() !== "dvd";
  const name = ($("dvd-title").value.trim() || (cd ? dvdKind().toUpperCase() : "DVD")).replace(/[\\/:*?"<>|]+/g, " ").slice(0, 60) + (cd ? ".cue" : ".iso");
  const out = await TAURI.dialog.save({ defaultPath: name, filters: cd ? [{ name: "CUE/BIN", extensions: ["cue"] }] : [{ name: "ISO", extensions: ["iso"] }] });
  if (!out) return;
  const missing = await invoke(cd ? "vcd_tools" : "dvd_tools").catch(() => []);
  const plan = cd ? vcdPlan() : await dvdPlan();
  busy("dvd.busy_iso", baseName(out));
  const ol = $("busy-steps");
  const keys = (missing.length ? ["disc.step_tools"] : []).concat([cd ? "vcd.step_convert" : "dvd.step_convert"], plan.menu ? ["dvd.step_menu"] : [], cd ? [] : ["dvd.step_author"], ["dvd.step_image"]);
  ol.innerHTML = "";
  keys.forEach((k, n) => { const li = el("li", n ? "" : "now", t(k)); li.dataset.key = k; ol.appendChild(li); });
  ol.hidden = false;
  const step = k => { let seen = false; [...ol.children].forEach(li => { if (li.dataset.key === k) { li.className = "now"; seen = true; } else li.className = seen ? "" : "done"; }); };
  disc.running = true;
  let un = null;
  if (TAURI && TAURI.event) un = await TAURI.event.listen("disc-burn", ev => {
    const p = ev.payload || {};
    const key = { convert: cd ? "vcd.step_convert" : "dvd.step_convert", menu: "dvd.step_menu", author: "dvd.step_author", image: "dvd.step_image" }[p.stage];
    if (!key) return;
    step(key);
    $("busy-file").textContent = baseName(out) + " — " + p.pct + " %";
  });
  let ok = false, msg = "";
  try {
    if (missing.length) { step("disc.step_tools"); await invoke(cd ? "vcd_tools_install" : "dvd_tools_install"); }
    if (cd) await invoke("vcd_image", { plan, out, sectors: vcdSectors() });
    else await invoke("dvd_iso", { plan, out, capacity: dvdCapacity() });
    ok = true;
    msg = t(cd ? "vcd.image_done" : "dvd.iso_done", { file: cd ? baseName(out).replace(/\.[^.]*$/, "") : baseName(out) });
  } catch (e) {
    msg = errText(e);
  }
  if (un) un();
  disc.running = false;
  stopBusy();
  openDisc("dvdv");
  discStatus("disc-dvdv-status", msg, ok);
  if (typeof Sons !== "undefined") Sons.play(ok ? "success" : "error");
}

function discBurn() {
  return discRun("burn", "disc_burn", { paths: disc.burnItems, label: $("disc-burn-label").value.trim() || (disc.burnInfo && disc.burnInfo.label) || "TAMGA" });
}

function discErase() {
  return discRun("era", "disc_erase", { full: $("disc-era-full").checked });
}

function discIsoBurn() {
  return disc.isoFile ? discRun("isob", "disc_burn_iso", { iso: disc.isoFile.path, password: disc.isoFile.password || null }) : null;
}

/* --- Convertir une image de disque : .iso, ou .bin + .cue s'il y a de la musique ----------------- */
disc.conv = { info: null, out: "", last: "" };

function discConvOpen() {
  if (!disc.running) {
    $("disc-conv-status").hidden = true;
    $("disc-conv-open").hidden = true;
  }
  renderDiscConv();
}

async function discConvSet(path, password) {
  $("disc-conv-open").hidden = true;
  disc.conv.info = await discReadImage("disc-conv", path, password);
  if (disc.conv.info) disc.conv.out = disc.conv.info.out;
  renderDiscConv();
}

async function discConvPick() {
  const f = await TAURI.dialog.open({ multiple: false, title: t("disc.isob_pick"), filters: DISC_IMAGE_FILTERS });
  if (f) await discConvSet(typeof f === "string" ? f : f.path);
}

function renderDiscConv() {
  const i = disc.conv.info;
  $("disc-conv-info").hidden = !i;
  let why = null;
  if (i) {
    $("disc-conv-name").textContent = i.name + (i.label ? " — « " + i.label + " »" : "");
    $("disc-conv-stats").textContent = discImageText(i);
    if (i.format === "iso") why = "err.discimg_already_iso";
    else if (i.sessions > 1) why = "err.discimg_sessions";
    else if (!i.iso && i.format === "cue") why = "err.discimg_already_bincue";
  }
  $("disc-conv-why").hidden = !why;
  $("disc-conv-why").textContent = why ? t(why) : "";
  const ok = !!i && !why;
  $("disc-conv-where-row").hidden = !ok;
  if (ok) $("disc-conv-where").textContent = t(/\.cue$/i.test(disc.conv.out) ? "disc.conv_where_bincue" : "disc.where", { f: disc.conv.out });
  $("disc-conv-go").disabled = disc.running || !ok;
}

async function discConvWhere() {
  if (!disc.conv.info) return;
  const ext = /\.cue$/i.test(disc.conv.out) ? "cue" : "iso";
  try {
    const f = await TAURI.dialog.save({ title: t("disc.conv_go"), defaultPath: disc.conv.out, filters: [{ name: ext.toUpperCase(), extensions: [ext] }] });
    if (!f) return;
    disc.conv.out = new RegExp("\\." + ext + "$", "i").test(f) ? f : f + "." + ext;
    renderDiscConv();
  } catch (e) { console.error(e); }
}

async function discConvert() {
  const i = disc.conv.info;
  if (!i || disc.running) return;
  $("busy-log").textContent = "";
  $("busy-log").hidden = false;
  busy("disc.busy_conv", i.name);
  const ol = $("busy-steps");
  ol.innerHTML = "";
  ol.appendChild(el("li", "now", t("disc.step_conv")));
  ol.hidden = false;
  disc.running = true;
  let un = null;
  if (TAURI && TAURI.event) un = await TAURI.event.listen("disc-progress", ev => { $("busy-file").textContent = i.name + " — " + ev.payload + " %"; });
  let ok = false, msg = "";
  try {
    const r = await invoke("disc_convert", { path: i.path, out: disc.conv.out, password: i.password || null });
    ok = true;
    disc.conv.last = r.out;
    msg = r.bins.length ? t("disc.conv_done_bincue", { f: baseName(r.out), n: r.bins.length, s: fmtSize(r.bytes) }) : t("disc.conv_done", { f: baseName(r.out), s: fmtSize(r.bytes) });
  } catch (e) { msg = errText(e); }
  if (un) un();
  disc.running = false;
  const log = $("busy-log").textContent.trim().split("\n").slice(-15).join("\n");
  stopBusy();
  $("busy-log").hidden = true;
  openDisc("conv");
  discStatus("disc-conv-status", msg + (!ok && log ? "\n\n" + log : ""), ok);
  $("disc-conv-open").hidden = !ok;
  if (typeof Sons !== "undefined") Sons.play(ok ? "success" : "error");
}

/* --- Copier un disque dans une image ISO : n'importe quel lecteur, celui qui a un disque gravé ---- */
disc.copy = { id: "", sig: "", info: null, err: null, out: "", last: "" };

function discCopyOpen() {
  if (!disc.running) {
    $("disc-copy-status").hidden = true;
    $("disc-copy-open").hidden = true;
  }
  disc.copy.sig = "";
  discCopyRefresh();
  clearInterval(disc.timer);
  disc.timer = setInterval(() => {
    if ($("screen-disc").hidden || $("disc-copy").hidden) { clearInterval(disc.timer); disc.timer = null; return; }
    if (!disc.running) discCopyRefresh();
  }, 4000);
}

async function discCopyRefresh() {
  try { disc.drives = await invoke("disc_drives") || []; } catch (e) { disc.drives = []; }
  const withDisc = disc.drives.filter(d => d.media && !d.media.blank);
  if (!disc.drives.some(d => d.id === disc.copy.id)) disc.copy.id = (withDisc[0] || disc.drives[0] || {}).id || "";
  const cur = disc.drives.find(d => d.id === disc.copy.id);
  // Disque mis, changé ou retiré : relu (nom, taille).
  const sig = cur ? cur.id + "|" + (cur.media ? cur.media.kind + cur.media.blank : "") : "";
  if (sig !== disc.copy.sig) {
    disc.copy.sig = sig;
    disc.copy.info = null;
    disc.copy.err = null;
    if (cur && cur.media && !cur.media.blank) {
      try {
        disc.copy.info = await invoke("disc_copy_info", { id: cur.id });
        disc.copy.out = disc.copy.info.out;
      } catch (e) { disc.copy.err = e; }
    }
  }
  renderDiscCopy();
}

function renderDiscCopy() {
  const sel = $("disc-copy-drive");
  $("disc-copy-drive-row").hidden = disc.drives.length < 2;
  if (disc.drives.length >= 2) {
    sel.innerHTML = "";
    disc.drives.forEach(d => {
      const m = d.media;
      const o = el("option", "", d.name + (d.place ? " (" + d.place + ")" : "") + " — " + (!m ? t("disc.media_none") : m.blank ? t("disc.media_blank", { k: m.kind }) : m.kind));
      o.value = d.id;
      sel.appendChild(o);
    });
    sel.value = disc.copy.id;
  }
  const cur = disc.drives.find(d => d.id === disc.copy.id);
  $("disc-copy-drive-one").textContent = !disc.drives.length ? t("err.disc_no_reader")
    : disc.drives.length === 1 ? t("disc.reader_label") + " : " + cur.name + " — " + (cur.media ? cur.media.kind : t("disc.media_none")) : "";
  const i = disc.copy.info;
  $("disc-copy-info").hidden = !i;
  if (i) {
    $("disc-copy-name").textContent = i.label || t("disc.copy_noname");
    $("disc-copy-stats").textContent = fmtSize(i.bytes) + (i.sessions > 1 ? " — " + t("disc.copy_sessions", { n: i.sessions }) : "");
    $("disc-copy-where").textContent = t("disc.where", { f: disc.copy.out });
  }
  $("disc-copy-where-row").hidden = !i;
  let why = null;
  if (!disc.drives.length) why = null;
  else if (!cur || !cur.media) why = "err.disc_copy_no_media";
  else if (cur.media.blank) why = "err.disc_already_blank";
  else if (disc.copy.err) why = disc.copy.err;
  $("disc-copy-why").hidden = !why;
  $("disc-copy-why").textContent = why ? errText(why) : "";
  $("disc-copy-go").disabled = disc.running || !i;
}

async function discCopyWhere() {
  if (!disc.copy.info) return;
  try {
    const f = await TAURI.dialog.save({ title: t("disc.copy_go"), defaultPath: disc.copy.out, filters: [{ name: "ISO", extensions: ["iso"] }] });
    if (!f) return;
    disc.copy.out = /\.iso$/i.test(f) ? f : f + ".iso";
    renderDiscCopy();
  } catch (e) { console.error(e); }
}

async function discCopy() {
  const cur = disc.drives.find(d => d.id === disc.copy.id);
  const i = disc.copy.info;
  if (!cur || !i || disc.running) return;
  const missing = i.sessions > 1 ? await invoke("disc_tools").catch(() => []) : [];
  $("busy-log").textContent = "";
  $("busy-log").hidden = false;
  busy("disc.busy_copy", i.label || cur.name);
  const ol = $("busy-steps");
  ol.innerHTML = "";
  (missing.length ? ["disc.step_tools", "disc.step_copy"] : ["disc.step_copy"]).forEach((k, n) => ol.appendChild(el("li", n ? "" : "now", t(k))));
  ol.hidden = false;
  disc.running = true;
  let un = null;
  if (TAURI && TAURI.event) un = await TAURI.event.listen("disc-progress", ev => { $("busy-file").textContent = (i.label || cur.name) + " — " + ev.payload + " %"; });
  let ok = false, msg = "";
  try {
    if (missing.length) {
      await invoke("disc_tools_install");
      ol.children[0].className = "done";
      ol.children[1].className = "now";
    }
    const r = await invoke("disc_copy", { id: cur.id, out: disc.copy.out });
    ok = true;
    disc.copy.last = r.path;
    msg = t("disc.copy_done", { f: baseName(r.path), s: fmtSize(r.size) });
  } catch (e) { msg = errText(e); }
  if (un) un();
  disc.running = false;
  const log = $("busy-log").textContent.trim().split("\n").slice(-15).join("\n");
  stopBusy();
  $("busy-log").hidden = true;
  openDisc("copy");
  disc.copy.sig = "";
  discStatus("disc-copy-status", msg + (!ok && log ? "\n\n" + log : ""), ok);
  $("disc-copy-open").hidden = !ok;
  if (typeof Sons !== "undefined") Sons.play(ok ? "success" : "error");
}

// ---------------------------------------------------------------- démarrage
function goHome() {
  stopBusy();
  if (!batch.running) { batch.files = []; batch.outDir = ""; }
  show("screen-home");
}

function bind() {
  document.querySelectorAll("[data-action='home']").forEach(b => b.addEventListener("click", goHome));
  document.querySelectorAll("[data-action='quit']").forEach(b => b.addEventListener("click", () => invoke("quit_app").catch(() => window.close())));
  $("brand-home").addEventListener("click", () => { if ($("screen-legal").hidden && $("screen-busy").hidden) goHome(); });
  $("btn-accept").addEventListener("click", () => { storageSet("tamga-legal", LEGAL_VERSION); goHome(); if (!upd.info) initUpdates(); });
  $("btn-deps").addEventListener("click", checkDeps);
  $("btn-deps-back").addEventListener("click", () => show("screen-package"));
  $("btn-convert").addEventListener("click", () => doConvert(false));
  $("btn-convert-install").addEventListener("click", () => doConvert(true));
  $("btn-convert-anyway").addEventListener("click", () => doConvert(false));
  $("btn-install").addEventListener("click", runInstall);
  $("dep-add-btn").addEventListener("click", addDep);
  $("dep-add-input").addEventListener("keydown", e => { if (e.key === "Enter") addDep(); });
  $("btn-copy").addEventListener("click", async () => {
    const txt = $("result-cmd").textContent;
    try { await navigator.clipboard.writeText(txt); toast(t("action.copied")); }
    catch (e) {
      const r = document.createRange(); r.selectNodeContents($("result-cmd"));
      const s = window.getSelection(); s.removeAllRanges(); s.addRange(r);
      document.execCommand("copy"); toast(t("action.copied"));
    }
  });
  $("btn-open-folder").addEventListener("click", () => {
    if (TAURI && TAURI.opener) TAURI.opener.revealItemInDir(state.result.path).catch(err => console.error(err));
  });
  $("btn-other-format").addEventListener("click", () => { state.showExpert = true; renderPackage(); show("screen-package"); });
  $("btn-check").addEventListener("click", runCheck);
  $("btn-make-folder").addEventListener("click", makeFolder);
  $("btn-open-build-folder").addEventListener("click", openBuildFolder);
  $("btn-open-installed").addEventListener("click", openInstalledScreen);
  $("btn-open-wininstalled").addEventListener("click", openInstalledScreen);
  $("btn-open-port").addEventListener("click", openPort);
  $("port-start").addEventListener("click", portStart);
  $("port-finish").addEventListener("click", portFinish);
  $("port-out-pick").addEventListener("click", portPickOut);
  $("port-build").addEventListener("click", portBuild);
  $("btn-open-multi").addEventListener("click", () => openMulti());
  $("btn-open-follow").addEventListener("click", () => openFollow());
  $("follow-add").addEventListener("click", addFollowed);
  $("follow-check").addEventListener("click", checkFollowed);
  $("follow-key-file").addEventListener("click", async () => {
    const f = await TAURI.dialog.open({ multiple: false, title: t("follow.key"), filters: [{ name: t("follow.key"), extensions: ["asc", "gpg", "pub", "key", "pgp"] }] });
    if (f) $("follow-key").value = f;
  });
  $("follow-offer-btn").addEventListener("click", () => openFollow(follow.offer));
  document.querySelectorAll("#set-follow-mode button").forEach(b => b.addEventListener("click", () => setFollowMode(b.dataset.value)));
  $("btn-open-progfolder").addEventListener("click", openProgFolder);
  $("btn-open-winconvert").addEventListener("click", chooseLinuxPackages);
  $("pf-go").addEventListener("click", () => runProgFolder(false));
  $("pfq-install").addEventListener("click", progFolderQuickInstall);
  $("pfq-package").addEventListener("click", () => runProgFolder(true));
  $("pfq-more").addEventListener("click", () => { $("screen-progfolder").classList.remove("quick-only"); });
  $("pfq-main").addEventListener("change", () => { $("pf-main").value = $("pfq-main").value; renderProgFolderQuick(); });
  $("btn-open-capture").addEventListener("click", openCapture);
  $("btn-open-appimages").addEventListener("click", openAppImages);
  $("quick-install").addEventListener("click", () => {
    if (state.analysis && state.analysis.source_kind === "installed") quickMakeInstalled(); else quickInstall();
  });
  $("quick-more").addEventListener("click", showPackageExpert);
  $("quick-launch").addEventListener("click", e => launchInstalled(e.currentTarget.dataset.desktop, e.currentTarget.dataset.name));
  $("wq-launch").addEventListener("click", e => launchInstalled(e.currentTarget.dataset.desktop, e.currentTarget.dataset.name));
  $("follow-code-go").addEventListener("click", addFollowedCode);
  $("btn-guide").addEventListener("click", openGuide);
  $("btn-guide-home").addEventListener("click", openGuide);
  $("ai-check").addEventListener("click", checkAppImages);
  $("ai-all").addEventListener("click", updateAllAppImages);
  $("ai-add-folder").addEventListener("click", addAppImageFolder);
  $("ai-auto-remove").addEventListener("change", () => invoke("appimages_settings", { autoRemoveOld: $("ai-auto-remove").checked }).catch(e => toast(errText(e), "warning")));
  $("cap-dir").addEventListener("click", () => chooseCapture(true));
  $("cap-file").addEventListener("click", () => chooseCapture(false));
  $("cap-go").addEventListener("click", runCapture);
  $("cap-install-go").addEventListener("click", installSource);
  $("cap-read").addEventListener("click", readSource);
  $("cap-input").addEventListener("keydown", e => { if (e.key === "Enter") { e.preventDefault(); readSource(); } });
  ["cap-install", "cap-name"].forEach(id => $(id).addEventListener("input", syncCaptureGo));
  $("multi-folder").addEventListener("click", chooseMultiFolder);
  $("multi-files").addEventListener("click", chooseMultiFiles);
  $("multi-go").addEventListener("click", runMulti);
  $("batch-install").addEventListener("click", () => openMulti(batch.files.map(f => f.path)));
  $("bq-install").addEventListener("click", batchQuickInstall);
  $("bq-convert").addEventListener("click", () => { $("screen-batch").classList.remove("quick-only"); });
  $("btn-installed-back").addEventListener("click", goHome);
  $("installed-search").addEventListener("input", renderInstalled);
  $("installed-apps").addEventListener("change", renderInstalled);
  $("btn-open-wizard").addEventListener("click", openWizardPicker);
  $("btn-open-winprog").addEventListener("click", openWinProgramPicker);
  $("btn-open-winfolder").addEventListener("click", openWinFolderPicker);
  $("wiz-folder").addEventListener("change", () => { wizard.useFolder = $("wiz-folder").checked; renderWizard(); });
  $("wiz-exe").addEventListener("change", async () => {
    // Autre programme principal : son nom, sa version et son icône.
    try {
      const info = await invoke("win_program_info", { path: wizard.path, mainExe: $("wiz-exe").value });
      wizard.info = info;
      $("wiz-title").value = info.title;
      if (!wizard.idEdited) $("wiz-id").value = info.id;
      $("wiz-version").value = info.version;
      $("wiz-publisher").value = info.publisher || "";
      renderWizard();
    } catch (e) { toast(errText(e), "warning"); }
  });
  $("btn-extract-jar").addEventListener("click", extractJar);
  $("btn-java-folder").addEventListener("click", () => {
    if (state.javaResult && TAURI && TAURI.opener) TAURI.opener.revealItemInDir(state.javaResult.path).catch(err => console.error(err));
  });
  $("wiz-title").addEventListener("input", () => {
    if (!wizard.idEdited) $("wiz-id").value = techName($("wiz-title").value);
    syncWizardGo();
  });
  $("wiz-id").addEventListener("input", () => { wizard.idEdited = true; });
  $("wiz-icon-choose").addEventListener("click", () => wizardIcon(true));
  $("wiz-icon-auto").addEventListener("click", () => wizardIcon(false));
  $("wiz-go").addEventListener("click", runWizard);
  $("wq-create").addEventListener("click", runWizard);
  $("wq-install").addEventListener("click", wizardQuickInstall);
  $("wq-more").addEventListener("click", showWizardExpert);
  $("btn-open-disc-iso").addEventListener("click", () => openDisc("iso"));
  $("btn-open-disc-burn").addEventListener("click", () => openDisc("burn"));
  $("disc-burn-add-files").addEventListener("click", () => discAddBurnItems(false));
  $("disc-burn-add-folder").addEventListener("click", () => discAddBurnItems(true));
  Object.values(DISC_PANELS).forEach(P => {
    $(P.prefix + "-refresh").addEventListener("click", () => { disc.probes = {}; discRefreshDrives(); });
    $(P.prefix + "-drive").addEventListener("change", () => { disc.driveId = $(P.prefix + "-drive").value; storageSet(DISC_DRIVE_KEY, disc.driveId); discRefreshDrives(); });
    $(P.prefix + "-erase").addEventListener("change", renderDiscPanel);
    document.querySelectorAll("input[name='" + P.prefix + "-way']").forEach(r => r.addEventListener("change", renderDiscPanel));
  });
  $("disc-burn-go").addEventListener("click", discBurn);
  $("btn-open-disc-cda").addEventListener("click", () => openDisc("cda"));
  $("btn-open-disc-dvdv").addEventListener("click", () => openDisc("dvdv"));
  $("dvd-add-files").addEventListener("click", () => dvdPick(false));
  $("dvd-add-folder").addEventListener("click", () => dvdPick(true));
  ["dvd-norm", "dvd-fill", "dvd-chapters", "dvd-kind"].forEach(id => $(id).addEventListener("change", () => renderDiscPanel()));
  $("disc-dvdv-go").addEventListener("click", dvdBurn);
  $("dvd-iso").addEventListener("click", dvdSaveIso);
  $("cda-add-files").addEventListener("click", () => cdaPick(false));
  $("cda-add-folder").addEventListener("click", () => cdaPick(true));
  $("cda-pause").addEventListener("change", () => renderDiscPanel());
  $("cda-cdtext").addEventListener("change", () => renderDiscPanel());
  $("disc-cda-go").addEventListener("click", cdaBurn);
  // Morceaux glissés sur l'écran du CD audio.
  if (TAURI && TAURI.webview) TAURI.webview.getCurrentWebview().onDragDropEvent(ev => {
    const p = ev.payload || {};
    if (p.type === "drop" && !$("screen-disc").hidden && !$("disc-cda").hidden) cdaAdd(p.paths || []);
    if (p.type === "drop" && !$("screen-disc").hidden && !$("disc-dvdv").hidden) dvdAdd(p.paths || []);
  }).catch(() => {});
  ["disc-burn", "disc-isob", "disc-cda", "disc-dvdv"].forEach(px => ["speed", "sim", "verify", "copies"].forEach(k => {
    if ($(px + "-" + k)) $(px + "-" + k).addEventListener(k === "copies" ? "input" : "change", () => renderDiscPanel());
  }));
  $("btn-open-disc-isob").addEventListener("click", () => openDisc("isob"));
  $("btn-open-disc-era").addEventListener("click", () => openDisc("era"));
  $("btn-open-disc-copy").addEventListener("click", () => openDisc("copy"));
  $("btn-open-disc-conv").addEventListener("click", () => openDisc("conv"));
  $("btn-open-usb").addEventListener("click", () => openDisc("usb"));
  $("usb-pick").addEventListener("click", usbPick);
  $("usb-refresh").addEventListener("click", usbRefresh);
  $("usb-stick").addEventListener("change", () => { usb.stickId = $("usb-stick").value; $("usb-erase").checked = false; renderUsb(); });
  $("usb-erase").addEventListener("change", renderUsb);
  $("usb-go").addEventListener("click", usbGo);
  $("disc-conv-pick").addEventListener("click", discConvPick);
  // Mot de passe d'une image protégée : « Ouvrir » ou Entrée.
  [["disc-isob", discSetIso], ["disc-conv", discConvSet]].forEach(([px, fn]) => {
    const go = () => { const path = $(px + "-pw-row").dataset.path; if (path && $(px + "-pw").value) fn(path, $(px + "-pw").value); };
    $(px + "-pw-go").addEventListener("click", go);
    $(px + "-pw").addEventListener("keydown", e => { if (e.key === "Enter") go(); });
  });
  $("disc-conv-where-btn").addEventListener("click", discConvWhere);
  $("disc-conv-go").addEventListener("click", discConvert);
  $("disc-conv-open").addEventListener("click", () => { if (disc.conv.last && TAURI && TAURI.opener) TAURI.opener.revealItemInDir(disc.conv.last).catch(err => console.error(err)); });
  $("disc-copy-drive").addEventListener("change", () => { disc.copy.id = $("disc-copy-drive").value; disc.copy.sig = ""; discCopyRefresh(); });
  $("disc-copy-refresh").addEventListener("click", () => { disc.copy.sig = ""; discCopyRefresh(); });
  $("disc-copy-where-btn").addEventListener("click", discCopyWhere);
  $("disc-copy-go").addEventListener("click", discCopy);
  $("disc-copy-open").addEventListener("click", () => { if (disc.copy.last && TAURI && TAURI.opener) TAURI.opener.revealItemInDir(disc.copy.last).catch(err => console.error(err)); });
  $("disc-era-go").addEventListener("click", discErase);
  $("disc-isob-pick").addEventListener("click", discPickIso);
  $("disc-isob-go").addEventListener("click", discIsoBurn);
  $("disc-burn-label").addEventListener("input", () => { $("disc-burn-label").dataset.edited = "1"; });
  $("disc-burn-label").addEventListener("change", () => { $("disc-burn-label").value = ($("disc-burn-label").value || "").toUpperCase().replace(/[^A-Z0-9_]+/g, "_").replace(/^_+|_+$/g, "").slice(0, 32); });
  $("disc-iso-pick").addEventListener("click", discPickIsoFolder);
  $("disc-iso-where-btn").addEventListener("click", discIsoWhere);
  $("disc-iso-go").addEventListener("click", discMakeIso);
  $("disc-iso-label").addEventListener("change", () => { $("disc-iso-label").value = ($("disc-iso-label").value || "").toUpperCase().replace(/[^A-Z0-9_]+/g, "_").replace(/^_+|_+$/g, "").slice(0, 32); });
  $("disc-iso-open").addEventListener("click", () => { if (disc.lastFile && TAURI && TAURI.opener) TAURI.opener.revealItemInDir(disc.lastFile).catch(err => console.error(err)); });
  $("wq-nojava").addEventListener("click", () => {
    $("wiz-java-system").checked = true;
    $("wq-nojava").hidden = true;
    $("wq-status").hidden = true;
    wizard.items = [];
    renderWizard();
  });
  $("wq-open-out").addEventListener("click", () => {
    const it = wizard.items.find(x => x.result);
    const f = it ? it.result.path : wizard.lastFile;
    if (f && TAURI && TAURI.opener) TAURI.opener.revealItemInDir(f).catch(err => console.error(err));
  });
  $("wiz-license-btn").addEventListener("click", async () => {
    try {
      const f = await TAURI.dialog.open({ multiple: false, directory: false, filters: [{ name: "Texte", extensions: ["txt", "md", "rtf", "text", "licence", "license"] }, { name: "*", extensions: ["*"] }] });
      if (f) { wizard.license = typeof f === "string" ? f : f.path; renderWizard(); }
    } catch (e) { console.error(e); }
  });
  $("wiz-license-clear").addEventListener("click", () => { wizard.license = ""; renderWizard(); });
  // Mode avancé : l'écran de conversion habituel (tous les formats, toutes les options).
  $("wiz-advanced").addEventListener("click", () => { if (!wizard.running && wizard.path) openFile(wizard.path, false); });
  $("wiz-out-btn").addEventListener("click", async () => {
    try {
      const dir = await TAURI.dialog.open({ directory: true, multiple: false, defaultPath: wizard.outDir || undefined });
      if (dir) { wizard.outDir = typeof dir === "string" ? dir : dir.path; $("wiz-out").value = wizard.outDir; }
    } catch (e) { console.error(e); }
  });
  $("wiz-open-out").addEventListener("click", () => {
    const it = wizard.items.find(x => x.result);
    if (it && TAURI && TAURI.opener) TAURI.opener.revealItemInDir(it.result.path).catch(err => console.error(err));
  });
  $("set-installers").addEventListener("change", () => { settings.installers = $("set-installers").value; });
  $("opt-bump").addEventListener("change", () => {
    // La révision augmentée se voit (et se corrige) dans « Modifier les informations ».
    if ($("opt-bump").checked) {
      state.releaseBeforeBump = $("edit-release").value;
      $("edit-release").value = bumpRelease(state.releaseBeforeBump);
    } else if (state.releaseBeforeBump !== null) {
      $("edit-release").value = state.releaseBeforeBump;
    }
  });
  $("batch-format").addEventListener("change", fillBatchTarget);
  $("batch-go").addEventListener("click", runBatch);
  $("batch-open-out").addEventListener("click", () => {
    const f = batch.files.find(x => x.result);
    if (f && TAURI && TAURI.opener) TAURI.opener.revealItemInDir(f.result.path).catch(err => console.error(err));
  });
  $("batch-add").addEventListener("click", async () => {
    try {
      const picked = await TAURI.dialog.open({ multiple: true, directory: false });
      const list = (Array.isArray(picked) ? picked : (picked ? [picked] : [])).map(p => typeof p === "string" ? p : p.path);
      if (list.length) { addBatchFiles(list); renderBatch(); }
    } catch (e) { console.error(e); }
  });
  $("batch-out-btn").addEventListener("click", async () => {
    try {
      const dir = await TAURI.dialog.open({ directory: true, multiple: false, defaultPath: batch.outDir || undefined });
      if (dir) { batch.outDir = typeof dir === "string" ? dir : dir.path; renderBatch(); }
    } catch (e) { console.error(e); }
  });
  const syncBatchBundle = () => { $("batch-opt-bundle").disabled = !$("batch-opt-online").checked; };
  $("batch-opt-online").addEventListener("change", syncBatchBundle);
  syncBatchBundle();
  // Fournir les bibliothèques manquantes demande la recherche en ligne.
  const syncBundle = () => { $("opt-bundle").disabled = !$("opt-online").checked; };
  $("opt-online").addEventListener("change", syncBundle);
  syncBundle();
  $("btn-settings").addEventListener("click", openSettings);
  // Ctrl+, (⌘+, sur Mac) : Paramètres, comme dans la plupart des applications.
  document.addEventListener("keydown", e => {
    if ((e.ctrlKey || e.metaKey) && !e.altKey && e.key === ",") {
      e.preventDefault();
      const other = document.querySelector("dialog[open]:not(#settings)");
      if (!other && !$("settings").open) openSettings();
    }
  });
  $("btn-settings-close").addEventListener("click", () => $("settings").close());
  document.querySelectorAll("#settings-nav button").forEach(b => b.addEventListener("click", () => {
    markSettingsSection(b.dataset.sec);
    $(b.dataset.sec).scrollIntoView({ block: "start", behavior: "smooth" });
  }));
  $("settings-body").addEventListener("scroll", () => { clearTimeout(state.spyTimer); state.spyTimer = setTimeout(settingsScrollSpy, 60); });
  document.querySelectorAll("#set-theme button").forEach(b => b.addEventListener("click", () => { settings.theme = b.dataset.value; applyTheme(); }));
  if (themeQuery) themeQuery.addEventListener("change", () => { if (settings.theme === "system") applyTheme(); });
  $("set-zoom").addEventListener("change", () => { settings.zoom = parseFloat($("set-zoom").value) || 1; applyZoom(); });
  document.querySelectorAll("input[name='set-outdir']").forEach(r => r.addEventListener("change", () => {
    if (r.value === "fixed" && !settings.outdir) { chooseOutdir(); return; }
    settings.outdirMode = r.value;
    renderOutdir();
  }));
  $("btn-set-outdir").addEventListener("click", chooseOutdir);
  $("btn-set-file").addEventListener("click", async () => {
    const path = $("set-file-path").textContent;
    if (path && TAURI && TAURI.opener) {
      try { await TAURI.opener.revealItemInDir(path); } catch (e) { settingsMsg(errText(e), true); }
    }
  });
  $("btn-set-reset").addEventListener("click", resetSettings);
  $("set-verbose").addEventListener("change", async () => {
    settings.verbose = $("set-verbose").checked;
    settingsMsg("");
    await applyVerbose(settings.verbose);
  });
  $("set-terminal").addEventListener("change", () => {
    settings.terminal = $("set-terminal").value;
    $("set-custom-row").hidden = settings.terminal !== "custom";
    settingsMsg("");
  });
  $("set-custom").addEventListener("input", () => { settings.custom = $("set-custom").value.trim(); });
  $("edit-arch").addEventListener("change", () => {
    // Architecture changée à la main : la machine choisie ne correspond plus.
    if (state.machine && state.machine.opt.arch !== $("edit-arch").value) state.machine = null;
    archWarn();
    renderMachineChoice();
  });
  $("btn-machine").addEventListener("click", chooseMachine);
  $("btn-wiz-machine").addEventListener("click", chooseWizardMachine);
  $("btn-machines-close").addEventListener("click", () => $("machines").close());
  $("machines-search").addEventListener("input", () => { machinePicker.open = null; renderMachinePicker(); });
  document.querySelectorAll("input[name='wiz-java']").forEach(r => r.addEventListener("change", renderWizardMachine));
  $("btn-open-terminal").addEventListener("click", () => {
    // Journal dans TAMGA : la fenêtre des paramètres se ferme pour le laisser voir.
    if (journalInTamga()) { $("settings").close(); showJournal(); return; }
    openTerminal(false);
  });
  $("btn-journal-close").addEventListener("click", hideJournal);
  $("btn-journal-size").addEventListener("click", toggleJournalSize);
  $("btn-journal-copy").addEventListener("click", async () => {
    try { await navigator.clipboard.writeText($("journal-text").textContent); toast(t("journal.copied")); }
    catch (e) { toast(errText(e), "warning"); }
  });
  // Mots en runes (rubrique Runes des Paramètres) : chaque changement est enregistré aussitôt.
  $("runes-input").addEventListener("input", renderRuneDialog);
  const addTyped = () => {
    if ($("btn-runes-add").disabled) return;
    addRuneWords($("runes-input").value);
    $("runes-input").value = "";
    runesChanged();
    $("runes-input").focus();
  };
  $("runes-input").addEventListener("keydown", e => {
    if (e.key !== "Enter") return;
    e.preventDefault();
    if ($("runes-input").value.trim()) addTyped();
  });
  $("btn-runes-add").addEventListener("click", addTyped);
  $("btn-runes-reset").addEventListener("click", () => { runeDraft.words = runeDefaults(); runesChanged(); });
  $("btn-runes-preview").addEventListener("click", previewRunes);
  $("set-rune-anim").addEventListener("change", () => { settings.runeAnimation = $("set-rune-anim").checked; });
  // Sons : activés ou non, volume (un son d'essai au volume choisi), écoute de tous les sons.
  $("set-sounds").addEventListener("change", () => { Sons.enabled = $("set-sounds").checked; });
  $("set-sound-volume").addEventListener("input", () => { $("set-sound-volume-val").textContent = pct($("set-sound-volume").value); });
  $("set-sound-volume").addEventListener("change", () => { Sons.volume = parseInt($("set-sound-volume").value, 10); Sons.play("notify"); });
  $("btn-sound-test").addEventListener("click", () => Sons.demo());
  $("set-update-check").addEventListener("change", () => { settings.updateCheck = $("set-update-check").checked; scheduleUpdateChecks(); });
  $("set-update-auto").addEventListener("change", () => { settings.updateAuto = $("set-update-auto").checked; });
  $("btn-update-now").addEventListener("click", () => runUpdateCheck(false));
  $("btn-update-install").addEventListener("click", () => installUpdate());
  $("btn-update-restart").addEventListener("click", () => invoke("update_restart").catch(e => updateBar("error", { error: updErrText(e) })));
  $("btn-update-page").addEventListener("click", () => openPage(upd.check ? upd.check.page : UPDATE_PAGE));
  $("btn-update-later").addEventListener("click", () => { upd.dismissed = upd.check ? upd.check.latest.build : 0; $("update-bar").hidden = true; });
  $("btn-about").addEventListener("click", () => { $("cache-msg").textContent = ""; $("about").showModal(); });
  $("btn-about-close").addEventListener("click", () => $("about").close());
  $("btn-legal").addEventListener("click", () => { $("about").close(); show("screen-legal"); });
  $("btn-cache").addEventListener("click", async () => {
    try { await invoke("clear_cache"); $("cache-msg").textContent = t("about.cache_done"); }
    catch (e) { $("cache-msg").textContent = String(e); }
  });
  // Textes générés en JS : à refaire au changement de langue.
  onLangChange(() => {
    if (state.sys) {
      renderSysBadge();
    }
    if (!$("screen-guide").hidden) renderGuide();
    if (!$("journal-panel").hidden) {
      journalEmptyText();
      $("btn-journal-size").textContent = t($("journal-panel").classList.contains("big") ? "journal.smaller" : "journal.bigger");
    }
    if (!$("screen-busy").hidden && $("busy-title").dataset.key) $("busy-title").textContent = t($("busy-title").dataset.key);
    const stage = document.querySelector(".rune-stage");
    if (stage) stage.title = runeTitle();
    if ($("settings").open) renderRuneDialog();
    if ($("settings").open) { fillTerminals(); renderOutdir(); }
    if (settings.journal) $("set-journal").textContent = t("settings.journal", { path: settings.journal });
    if (state.analysis && !$("screen-package").hidden) {
      const keepTarget = state.target;
      renderPackage();
      selectTarget(keepTarget);
      if (state.javaResultFor === state.analysis.path) renderJavaResult();
    }
    if (!$("screen-deps").hidden) renderDeps();
    if (wizard.info && !$("screen-wizard").hidden) { fillCategories(); renderWizard(); }
    if (progfolder.info && !$("screen-progfolder").hidden) renderProgFolderQuick();
    if (disc.iso && !$("screen-disc").hidden) renderDiscIso();
    if (!$("screen-disc").hidden && (!$("disc-burn").hidden || !$("disc-isob").hidden || !$("disc-era").hidden || !$("disc-cda").hidden || !$("disc-dvdv").hidden)) renderDiscPanel();
    if (!$("screen-disc").hidden && !$("disc-cover").hidden && typeof coverOpen === "function") coverOpen();
    if (!$("screen-disc").hidden && !$("disc-copy").hidden) renderDiscCopy();
    if (!$("screen-disc").hidden && !$("disc-conv").hidden) renderDiscConv();
    if ($("batch-format").options.length) {
      const keep = [$("batch-format").value, $("batch-distro").value];
      $("batch-format").innerHTML = "";
      fillBatchFormats();
      $("batch-format").value = keep[0];
      fillBatchTarget();
      $("batch-distro").value = keep[1];
      renderBatch();
    }
    if (!$("screen-result").hidden && state.result) renderResult();
  });
}

async function start() {
  await loadPrefs();
  applyTheme();
  applyZoom();
  await initI18n();
  buildRunes();
  // Mode verbeux gardé de la dernière fois : on rouvre le terminal du journal.
  if (TAURI && settings.verbose) applyVerbose(true);
  bind();
  initDropzone(openPaths);
  await loadSystem();
  try { state.installable = await invoke("installable_formats"); } catch (e) { state.installable = []; }
  if (TAURI && TAURI.event) TAURI.event.listen("install-log", ev => appendInstallLog(String(ev.payload))).catch(() => {});
  if (TAURI && TAURI.event) TAURI.event.listen("wizard-item", ev => onWizardItem(ev.payload || {})).catch(() => {});
  // Recherche des bibliothèques manquantes : ce qui se passe, sous le titre d'attente.
  if (TAURI && TAURI.event) TAURI.event.listen("follow-step", ev => {
    const p = ev.payload || {};
    if ($("screen-busy").hidden) return;
    const label = { "follow.download": "follow.step_download", "follow.progress": "follow.step_download", "follow.install": "follow.step_install" }[p.key] || p.key;
    $("busy-file").textContent = t(label) + " " + (p.key === "follow.install" ? "" : (p.detail || ""));
  }).catch(() => {});
  if (TAURI && TAURI.event) TAURI.event.listen("bundle-progress", ev => {
    const p = ev.payload || {};
    if (!$("screen-busy").hidden) $("busy-file").textContent = t(p.key) + " " + (p.detail || "");
    if (batch.running && batch.current) { batch.current.detail = t(p.key) + " " + (p.detail || ""); renderBatch(); }
    if (wizard.running) {
      wizard.progress = t(p.key) + " " + (p.detail || "");
      renderWizardQuickStatus();
      const it = wizard.items.find(x => x.running);
      const li = it && $("wiz-results").children[wizard.items.indexOf(it)];
      const d = li && li.querySelector(".b-detail");
      if (d) d.textContent = t(p.key) + " " + (p.detail || "");
    }
  }).catch(() => {});
  if (storageGet("tamga-legal") === LEGAL_VERSION) { show("screen-home"); initUpdates(); }
  else {
    show("screen-legal");
    // Entrée = « J'ai lu et j'accepte ».
    $("btn-accept").focus();
  }
}

start();
