/* TAMGA — menu du DVD vidéo (comme les DVD du commerce) : page d'accueil avec le titre, « Lire tout »,
 * les vidéos (avec leur image) et les chapitres (avec leur image), fond en couleurs ou image, musique de fond
 * qui tourne en boucle. Les pages sont dessinées ici (4:3) ; TAMGA en fait ensuite le menu du DVD (ffmpeg,
 * spumux, dvdauthor). Les marques des boutons sont dessinées à part : c'est ce que le lecteur de DVD allume
 * sur le bouton choisi avec la télécommande. */
"use strict";

const MENU_W = 768, MENU_H = 576;
const MENU_PER_PAGE = 6;

const dvdMenu = {
  on: true,
  theme: "nuit", mode: "gradient", c1: "#0f2027", c2: "#2c5364", angle: "135", bgImage: null,
  text: "#ffffff", mark: "#ffd23f", font: "sans",
  chapters: true,
  langs: true,
  music: null,
  thumbs: {},
  page: 0,
};

/** Les chapitres du titre (comme TAMGA les met) : [vidéo, seconde]. */
function menuChapters() {
  const every = parseInt($("dvd-chapters").value, 10) || 0;
  const list = [];
  dvdv.videos.forEach((v, i) => {
    list.push([i, 0]);
    if (every > 0) for (let t = every * 60; t < v.seconds - 30; t += every * 60) list.push([i, t]);
  });
  return list;
}

function menuTime(s) {
  s = Math.round(s);
  const h = Math.floor(s / 3600), m = Math.floor(s / 60) % 60, x = s % 60;
  return (h ? h + ":" + String(m).padStart(2, "0") : m) + ":" + String(x).padStart(2, "0");
}

/** Les pages du menu et leurs boutons (sans dessin) : [{ kind, title, items: [{ label, sub, action, thumb }] }]. */
function menuPlan() {
  const pages = [];
  const videos = dvdv.videos;
  const chap = dvdMenu.chapters ? menuChapters() : [];
  const main = { kind: "main", items: [] };
  pages.push(main);
  main.items.push({ label: t(videos.length > 1 ? "dvdm.play_all" : "dvdm.play"), action: "all" });
  const pagesOf = (list, kind, title) => {
    const first = pages.length;
    for (let i = 0; i < list.length; i += MENU_PER_PAGE) pages.push({ kind, title, grid: list.slice(i, i + MENU_PER_PAGE), first });
    return first;
  };
  if (videos.length > 1) {
    const at = pagesOf(videos.map((v, i) => ({ label: v.title || v.name, sub: menuTime(v.seconds), action: "video:" + i, thumb: [v.path, Math.min(v.seconds * 0.15, 30)] })), "videos", t("dvdm.videos"));
    main.items.push({ label: t("dvdm.videos"), action: "page:" + at });
  }
  if (chap.length > 1) {
    const at = pagesOf(chap.map(([vi, s], n) => {
      const v = videos[vi];
      return { label: (videos.length > 1 ? (v.title || v.name) + " — " : t("dvdm.chapter", { n: n + 1 }) + " — ") + menuTime(s), action: "chapter:" + (n + 1), thumb: [v.path, Math.min(s + 3, Math.max(0, v.seconds - 1))] };
    }), "chapters", t("dvdm.chapters"));
    main.items.push({ label: t("dvdm.chapters"), action: "page:" + at });
  }
  // Page des langues : le son et les sous-titres, choisis à la télécommande.
  const na = typeof audioCount === "function" ? audioCount() : 1, ns = typeof subCount === "function" ? subCount() : 0;
  if (dvdMenu.langs && (na > 1 || ns > 0)) {
    const audio = na > 1 ? Array.from({ length: na }, (_, k) => ({ label: audioLang(k) ? langName(audioLang(k)) : t("dvdl.sound_n", { n: k + 1 }), action: "audio:" + k })) : [];
    const subs = ns > 0 ? Array.from({ length: ns }, (_, s) => ({ label: subLang(s) ? langName(subLang(s)) : t("dvdl.subs_n", { n: s + 1 }), action: "sub:" + s })).concat([{ label: t("dvdm.no_subs"), action: "sub:off" }]) : [];
    pages.push({ kind: "langs", title: t("dvdm.langs"), audio, subs, items: audio.concat(subs), first: pages.length, nav: [{ label: t("dvdm.back"), action: "page:0" }] });
    main.items.push({ label: t("dvdm.langs"), action: "page:" + (pages.length - 1) });
  }
  // Pages en grille : précédente, suivante, retour au menu.
  pages.forEach((p, idx) => {
    if (!p.grid) return;
    p.items = p.grid.slice();
    p.nav = [];
    const last = pages.filter(q => q.kind === p.kind).length + p.first - 1;
    if (idx > p.first) p.nav.push({ label: "◀ " + t("dvdm.prev"), action: "page:" + (idx - 1) });
    p.nav.push({ label: t("dvdm.back"), action: "page:0" });
    if (idx < last) p.nav.push({ label: t("dvdm.next") + " ▶", action: "page:" + (idx + 1) });
  });
  return pages;
}

function menuFont(size, weight) {
  return `${weight} ${size}px ${COVER_FONTS[dvdMenu.font] || COVER_FONTS.sans}`;
}

function menuFill(ctx) {
  const saved = { mode: cover.mode, c1: cover.c1, c2: cover.c2, angle: cover.angle, bgImage: cover.bgImage, dim: cover.dim };
  Object.assign(cover, { mode: dvdMenu.mode, c1: dvdMenu.c1, c2: dvdMenu.c2, angle: dvdMenu.angle, bgImage: dvdMenu.bgImage, dim: true });
  coverFill(ctx, MENU_W, MENU_H);
  Object.assign(cover, saved);
}

function menuText(ctx, text, x, y, size, maxW, weight, align) {
  if (!text) return;
  let s = size;
  ctx.font = menuFont(s, weight);
  while (s > 8 && ctx.measureText(text).width > maxW) { s *= 0.93; ctx.font = menuFont(s, weight); }
  ctx.textAlign = align || "center";
  ctx.textBaseline = "middle";
  ctx.save();
  ctx.shadowColor = coverLight(dvdMenu.text) ? "rgba(0,0,0,0.6)" : "rgba(255,255,255,0.5)";
  ctx.shadowBlur = s * 0.2;
  ctx.fillStyle = dvdMenu.text;
  ctx.fillText(text, x, y);
  ctx.restore();
}

/** Dessine une page : `bg` (fond, textes, images) et `hl` (marques des boutons). Rend les boutons (fractions). */
function menuDraw(page, bg, hl) {
  menuFill(bg);
  hl.clearRect(0, 0, MENU_W, MENU_H);
  const title = page.kind === "main" ? ($("dvd-title").value.trim() || t("dvdm.my_dvd")) : page.title;
  // Marges de sécurité : les télés coupent un peu les bords.
  const mx = MENU_W * 0.08, my = MENU_H * 0.08;
  menuText(bg, title, MENU_W / 2, my + 40, page.kind === "main" ? 54 : 40, MENU_W - 2 * mx, 700);
  const buttons = [];
  const mark = (x, y, w, h, action) => {
    hl.save();
    hl.strokeStyle = dvdMenu.mark;
    hl.lineWidth = 6;
    hl.strokeRect(x + 4, y + 4, w - 8, h - 8);
    hl.restore();
    buttons.push({ x: x / MENU_W, y: y / MENU_H, w: w / MENU_W, h: h / MENU_H, action });
  };
  if (page.kind === "langs") {
    // Deux colonnes : « Son » et « Sous-titres » (une seule colonne au milieu s'il n'y en a qu'une).
    const cols = [[t("dvdm.sound"), page.audio], [t("dvdm.subtitles"), page.subs]].filter(c => c[1].length);
    const bw = cols.length > 1 ? 280 : 360, bh = 42, gap = 10;
    const colX = cols.length > 1 ? [MENU_W / 2 - bw - 20, MENU_W / 2 + 20] : [(MENU_W - bw) / 2];
    const top = my + 132;
    cols.forEach(([head, list], c) => {
      menuText(bg, head, colX[c] + bw / 2, top - 26, 26, bw, 700);
      list.forEach((it, i) => {
        const x = colX[c], y = top + i * (bh + gap);
        bg.save();
        bg.fillStyle = "rgba(0,0,0,0.28)";
        bg.fillRect(x, y, bw, bh);
        bg.restore();
        menuText(bg, it.label, x + bw / 2, y + bh / 2, 24, bw - 20, 600);
        mark(x, y, bw, bh, it.action);
      });
    });
    const nw = 190, nh = 48, x = (MENU_W - nw) / 2, y = MENU_H - my - nh;
    bg.save();
    bg.fillStyle = "rgba(0,0,0,0.28)";
    bg.fillRect(x, y, nw, nh);
    bg.restore();
    menuText(bg, page.nav[0].label, x + nw / 2, y + nh / 2, 24, nw - 16, 600);
    mark(x, y, nw, nh, page.nav[0].action);
  } else if (page.kind === "main") {
    const n = page.items.length;
    const bw = 380, bh = 64, gap = 26;
    const top = MENU_H * 0.52 - (n * bh + (n - 1) * gap) / 2;
    page.items.forEach((it, i) => {
      const x = (MENU_W - bw) / 2, y = top + i * (bh + gap);
      bg.save();
      bg.fillStyle = "rgba(0,0,0,0.28)";
      bg.fillRect(x, y, bw, bh);
      bg.restore();
      menuText(bg, it.label, MENU_W / 2, y + bh / 2, 32, bw - 30, 600);
      mark(x, y, bw, bh, it.action);
    });
  } else {
    const cols = 3, cw = (MENU_W - 2 * mx) / cols, ch = 168;
    const top = my + 92;
    page.items.forEach((it, i) => {
      const c = i % cols, r = Math.floor(i / cols);
      const x = mx + c * cw + 8, y = top + r * (ch + 14), w = cw - 16;
      const th = (w - 12) * 9 / 16;
      const im = dvdMenu.thumbs[it.thumb.join("@")];
      bg.fillStyle = "rgba(0,0,0,0.35)";
      bg.fillRect(x + 6, y + 6, w - 12, th);
      if (im) {
        const r2 = Math.min((w - 12) / im.width, th / im.height);
        const dw = im.width * r2, dh = im.height * r2;
        bg.drawImage(im, x + 6 + (w - 12 - dw) / 2, y + 6 + (th - dh) / 2, dw, dh);
      }
      menuText(bg, it.label, x + w / 2, y + th + 24, 19, w - 8, 500);
      mark(x, y, w, ch - 6, it.action);
    });
    const nb = page.nav.length, nw = 190, nh = 48, gap = 18;
    const left = (MENU_W - (nb * nw + (nb - 1) * gap)) / 2;
    const y = MENU_H - my - nh;
    page.nav.forEach((it, i) => {
      const x = left + i * (nw + gap);
      bg.save();
      bg.fillStyle = "rgba(0,0,0,0.28)";
      bg.fillRect(x, y, nw, nh);
      bg.restore();
      menuText(bg, it.label, x + nw / 2, y + nh / 2, 24, nw - 16, 600);
      mark(x, y, nw, nh, it.action);
    });
  }
  return buttons;
}

/** Les petites images des vidéos et des chapitres (lues une fois). */
async function menuThumbs(pages) {
  const want = [];
  pages.forEach(p => (p.items || []).forEach(it => { if (it.thumb && !(it.thumb.join("@") in dvdMenu.thumbs)) want.push(it.thumb); }));
  for (const [path, at] of want) {
    const key = path + "@" + at;
    dvdMenu.thumbs[key] = null;
    try {
      const url = await invoke("dvd_thumb", { path, at, width: 256 });
      await new Promise(res => { const im = new Image(); im.onload = () => { dvdMenu.thumbs[key] = im; res(); }; im.onerror = res; im.src = url; });
    } catch (e) { /* vidéo sans image à ce moment : case vide */ }
  }
}

/** Aperçu de la page choisie (avec la marque du premier bouton, comme le lecteur la montrera). */
async function menuPreview() {
  const box = $("dvd-menu-opts");
  if (!box || box.hidden || $("disc-dvdv").hidden) return;
  const pages = menuPlan();
  dvdMenu.page = Math.min(dvdMenu.page, pages.length - 1);
  const tabs = $("dvd-menu-pages");
  if (tabs.childElementCount !== pages.length || tabs.dataset.lang !== currentLang) {
    tabs.innerHTML = "";
    tabs.dataset.lang = currentLang;
    pages.forEach((p, i) => {
      const b = el("button", "", p.kind === "main" ? t("dvdm.page_main") : p.kind === "langs" ? p.title : (p.title + " " + (i - p.first + 1)));
      b.type = "button";
      b.addEventListener("click", () => { dvdMenu.page = i; menuPreview(); });
      tabs.appendChild(b);
    });
  }
  [...tabs.children].forEach((b, i) => b.classList.toggle("active", i === dvdMenu.page));
  const cv = $("dvd-menu-canvas");
  cv.width = MENU_W;
  cv.height = MENU_H;
  const hl = document.createElement("canvas");
  hl.width = MENU_W;
  hl.height = MENU_H;
  const ctx = cv.getContext("2d");
  const buttons = menuDraw(pages[dvdMenu.page], ctx, hl.getContext("2d"));
  // Seule la marque du premier bouton est montrée (bouton choisi au départ).
  if (buttons.length) {
    const b = buttons[0];
    ctx.drawImage(hl, b.x * MENU_W, b.y * MENU_H, b.w * MENU_W, b.h * MENU_H, b.x * MENU_W, b.y * MENU_H, b.w * MENU_W, b.h * MENU_H);
  }
  // Les images manquantes arrivent : nouvel aperçu.
  const missing = pages.some(p => (p.items || []).some(it => it.thumb && !(it.thumb.join("@") in dvdMenu.thumbs)));
  if (missing) menuThumbs(pages).then(() => menuPreview());
}

/** Le menu à mettre dans le plan du DVD (pages dessinées en PNG), ou null sans menu. */
async function menuForPlan() {
  if (!dvdMenu.on || !dvdv.videos.length) return null;
  const pages = menuPlan();
  await menuThumbs(pages);
  const out = [];
  pages.forEach(p => {
    const a = document.createElement("canvas"), b = document.createElement("canvas");
    a.width = b.width = MENU_W;
    a.height = b.height = MENU_H;
    const buttons = menuDraw(p, a.getContext("2d"), b.getContext("2d"));
    out.push({ image: a.toDataURL("image/png"), highlight: b.toDataURL("image/png"), buttons });
  });
  return { music: dvdMenu.music ? dvdMenu.music.path : null, pages: out };
}

function renderDvdMenu() {
  if (!$("dvd-menu-on")) return;
  if ($("dvd-menu-theme").dataset.lang !== currentLang) {
    menuMenus();
    $("dvd-menu-theme").dataset.lang = currentLang;
  }
  $("dvd-menu-on").checked = dvdMenu.on;
  $("dvd-menu-opts").hidden = !dvdMenu.on;
  $("dvd-menu-c2-row").hidden = dvdMenu.mode !== "gradient";
  $("dvd-menu-bgimg").hidden = dvdMenu.mode !== "image";
  $("dvd-menu-music-name").textContent = dvdMenu.music ? dvdMenu.music.name : t("dvdm.no_music");
  $("dvd-menu-music-remove").hidden = !dvdMenu.music;
  menuPreview();
}

function menuMenus() {
  const fill = (id, items, value) => {
    const sel = $(id);
    sel.innerHTML = "";
    items.forEach(([v, key]) => { const o = el("option", "", t(key)); o.value = v; sel.appendChild(o); });
    sel.value = value;
  };
  fill("dvd-menu-theme", [["", "cover.theme_pick"]].concat(COVER_THEMES.map(th => [th.id, "cover.theme_" + th.id])), "");
  fill("dvd-menu-bg", [["solid", "cover.bg_solid"], ["gradient", "cover.bg_gradient"], ["image", "cover.bg_image"]], dvdMenu.mode);
  fill("dvd-menu-font", Object.keys(COVER_FONTS).map(f => [f, "cover.font_" + f]), dvdMenu.font);
  $("dvd-menu-c1").value = dvdMenu.c1;
  $("dvd-menu-c2").value = dvdMenu.c2;
  $("dvd-menu-text").value = dvdMenu.text;
  $("dvd-menu-mark").value = dvdMenu.mark;
}

async function menuPickBg() {
  const f = await TAURI.dialog.open({ multiple: false, filters: [{ name: t("cover.images"), extensions: ["jpg", "jpeg", "png", "webp", "gif", "bmp", "tif", "tiff"] }] });
  if (!f) return;
  try {
    const url = await invoke("cover_image", { path: typeof f === "string" ? f : f.path });
    const im = new Image();
    im.onload = () => { dvdMenu.bgImage = im; dvdMenu.mode = "image"; $("dvd-menu-bg").value = "image"; renderDvdMenu(); };
    im.src = url;
  } catch (e) { discStatus("disc-dvdv-status", errText(e), false); }
}

async function menuPickMusic() {
  const f = await TAURI.dialog.open({ multiple: false, filters: [{ name: t("cda.music"), extensions: CDA_MUSIC.filter(e => e !== "m4p") }] });
  if (!f) return;
  const path = typeof f === "string" ? f : f.path;
  dvdMenu.music = { path, name: baseName(path) };
  renderDvdMenu();
}

function initDvdMenu() {
  if (!$("dvd-menu-on")) return;
  menuMenus();
  $("dvd-menu-on").addEventListener("change", e => { dvdMenu.on = e.target.checked; renderDvdMenu(); });
  $("dvd-menu-theme").addEventListener("change", e => {
    const th = COVER_THEMES.find(x => x.id === e.target.value);
    if (!th) return;
    Object.assign(dvdMenu, { c1: th.c1, c2: th.c2, angle: th.angle, text: th.text, mark: th.accent });
    if (dvdMenu.mode !== "image") dvdMenu.mode = th.mode;
    menuMenus();
    renderDvdMenu();
  });
  $("dvd-menu-bg").addEventListener("change", e => { dvdMenu.mode = e.target.value; if (dvdMenu.mode === "image" && !dvdMenu.bgImage) menuPickBg(); renderDvdMenu(); });
  [["dvd-menu-c1", "c1"], ["dvd-menu-c2", "c2"], ["dvd-menu-text", "text"], ["dvd-menu-mark", "mark"]].forEach(([id, k]) => $(id).addEventListener("input", e => { dvdMenu[k] = e.target.value; menuPreview(); }));
  $("dvd-menu-font").addEventListener("change", e => { dvdMenu.font = e.target.value; menuPreview(); });
  $("dvd-menu-chapters").addEventListener("change", e => { dvdMenu.chapters = e.target.checked; dvdMenu.page = 0; menuPreview(); });
  $("dvd-menu-langs").addEventListener("change", e => { dvdMenu.langs = e.target.checked; dvdMenu.page = 0; menuPreview(); });
  $("dvd-menu-bgimg").addEventListener("click", menuPickBg);
  $("dvd-menu-music").addEventListener("click", menuPickMusic);
  $("dvd-menu-music-remove").addEventListener("click", () => { dvdMenu.music = null; renderDvdMenu(); });
  $("dvd-title").addEventListener("input", () => menuPreview());
}

initDvdMenu();
