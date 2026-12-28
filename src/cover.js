/* TAMGA — pochettes en couleurs (comme Nero CoverDesigner) : livret et arrière du boîtier de CD (avec
 * les tranches), étiquette ronde du disque, jaquettes de boîtier DVD et Blu-ray. Fond uni, dégradé ou
 * image, thèmes tout prêts, textes et photo que l'on fait glisser sur l'aperçu, liste des morceaux remplie
 * toute seule. Enregistré en PDF à la vraie taille (traits de coupe) ou, pour l'étiquette, en image PNG
 * (logiciel d'une imprimante de disques). */
"use strict";

const COVER_PARTS = {
  front: { w: 120, h: 120, key: "cover.part_front" },
  back: { w: 150, h: 118, spines: [6.5, 143.5], key: "cover.part_back" },
  label: { w: 117, h: 117, round: true, hole: 41, key: "cover.part_label" },
  dvd: { w: 273, h: 183, folds: [129.5, 143.5], key: "cover.part_dvd" },
  bluray: { w: 269, h: 148, folds: [128.5, 140.5], key: "cover.part_bluray" },
};

const COVER_THEMES = [
  { id: "nuit", mode: "gradient", c1: "#0f2027", c2: "#2c5364", angle: "135", text: "#ffffff", accent: "#8fe3ff" },
  { id: "turquoise", mode: "gradient", c1: "#00434a", c2: "#00b3a7", angle: "160", text: "#ffffff", accent: "#ffe08a" },
  { id: "soleil", mode: "gradient", c1: "#ff7e5f", c2: "#6a3093", angle: "180", text: "#fffaf0", accent: "#ffd86b" },
  { id: "foret", mode: "gradient", c1: "#134e2a", c2: "#71b280", angle: "170", text: "#f4fff4", accent: "#e8ffb0" },
  { id: "ocean", mode: "gradient", c1: "#1a2a6c", c2: "#4ca1af", angle: "radial", text: "#ffffff", accent: "#c8f7ff" },
  { id: "papier", mode: "gradient", c1: "#f6efe1", c2: "#e3d5b8", angle: "180", text: "#3b2f22", accent: "#9b4d1e" },
  { id: "rock", mode: "gradient", c1: "#0b0b0b", c2: "#6b0f0f", angle: "200", text: "#ffffff", accent: "#ff4d4d" },
  { id: "pastel", mode: "gradient", c1: "#fbc2eb", c2: "#a6c1ee", angle: "135", text: "#2b2b45", accent: "#5b3d8f" },
  { id: "or", mode: "gradient", c1: "#111111", c2: "#3a3018", angle: "180", text: "#f3d27a", accent: "#fff2c4" },
  { id: "blanc", mode: "solid", c1: "#ffffff", c2: "#ffffff", angle: "180", text: "#111111", accent: "#555555" },
];

const COVER_FONTS = {
  sans: '"TAMGA Sans", "Noto Sans", "DejaVu Sans", Arial, sans-serif',
  serif: 'Georgia, "DejaVu Serif", "Liberation Serif", "Times New Roman", serif',
  mono: '"DejaVu Sans Mono", "Liberation Mono", "Courier New", monospace',
  hand: '"Comic Sans MS", "Segoe Print", "URW Chancery L", cursive',
  bold: 'Impact, "Arial Black", "DejaVu Sans", sans-serif',
};

/* Où vont les choses (fractions de la zone : devant, dos, tranche…) ; s : taille (1 = normale). */
const COVER_LAYOUT = {
  front: { title: { x: 0.5, y: 0.80, s: 1 }, artist: { x: 0.5, y: 0.90, s: 1 }, photo: { x: 0.5, y: 0.40, s: 1 } },
  back: { title: { x: 0.5, y: 0.09, s: 1 }, artist: { x: 0.5, y: 0.16, s: 1 }, info: { x: 0.5, y: 0.94, s: 1 } },
  label: { title: { x: 0.5, y: 0.22, s: 1 }, artist: { x: 0.5, y: 0.78, s: 1 }, photo: { x: 0.5, y: 0.5, s: 1 } },
  dvd: { title: { x: 0.5, y: 0.78, s: 1 }, artist: { x: 0.5, y: 0.87, s: 1 }, photo: { x: 0.5, y: 0.40, s: 1 }, info: { x: 0.5, y: 0.94, s: 1 } },
  bluray: { title: { x: 0.5, y: 0.78, s: 1 }, artist: { x: 0.5, y: 0.87, s: 1 }, photo: { x: 0.5, y: 0.40, s: 1 }, info: { x: 0.5, y: 0.94, s: 1 } },
};

/* Pochettes importées : ce que c'est se reconnaît à la forme (largeur ÷ hauteur) ; les panneaux de la
 * source (en fractions de sa largeur) vont sur les panneaux de même rôle de chaque partie refaite. */
const COVER_SOURCES = {
  square: { a: 1, panels: { front: [0, 1] } },
  label: { a: 1, panels: { front: [0, 1] } },
  booklet: { a: 2, panels: { back: [0, 0.5], front: [0.5, 1] } },
  cdback: { a: 150 / 118, panels: { spineL: [0, 6.5 / 150], back: [6.5 / 150, 143.5 / 150], spineR: [143.5 / 150, 1] } },
  dvd: { a: 273 / 183, panels: { back: [0, 129.5 / 273], spine: [129.5 / 273, 143.5 / 273], front: [143.5 / 273, 1] } },
  dvdfront: { a: 129.5 / 183, panels: { front: [0, 1] } },
  bluray: { a: 269 / 148, panels: { back: [0, 128.5 / 269], spine: [128.5 / 269, 140.5 / 269], front: [140.5 / 269, 1] } },
  blurayfront: { a: 128.5 / 148, panels: { front: [0, 1] } },
  photo: { panels: { front: [0, 1] } },
};

/* Panneaux de chaque partie refaite (mm depuis la gauche). « main » : le rôle de la zone du titre. */
const COVER_TARGETS = {
  front: { main: "front", panels: { front: [0, 120] } },
  back: { main: "back", panels: { spineL: [0, 6.5], back: [6.5, 143.5], spineR: [143.5, 150] } },
  label: { main: "front", panels: { front: [0, 117] } },
  dvd: { main: "front", panels: { back: [0, 129.5], spine: [129.5, 143.5], front: [143.5, 273] } },
  bluray: { main: "front", panels: { back: [0, 128.5], spine: [128.5, 140.5], front: [140.5, 269] } },
};

/** Ce qu'est l'image importée, d'après sa forme (et ses coins pour un carré : un rond = étiquette). */
function coverDetect(im) {
  const a = im.width / im.height;
  let best = "photo", diff = Math.log(1.12);
  Object.entries(COVER_SOURCES).forEach(([k, v]) => {
    if (!v.a || k === "label") return;
    const d = Math.abs(Math.log(a / v.a));
    if (d < diff) { diff = d; best = k; }
  });
  if (best === "square") {
    try {
      const c = document.createElement("canvas");
      c.width = c.height = 64;
      const x = c.getContext("2d");
      x.drawImage(im, 0, 0, 64, 64);
      const px = (i, j) => x.getImageData(i, j, 1, 1).data;
      const corners = [px(1, 1), px(62, 1), px(1, 62), px(62, 62)];
      const empty = corners.every(p => p[3] < 30) || corners.every(p => p[0] > 235 && p[1] > 235 && p[2] > 235);
      const ring = px(32, 6);
      if (empty && !(ring[0] > 235 && ring[1] > 235 && ring[2] > 235) && ring[3] > 200) best = "label";
    } catch (e) { /* image sans lecture de points : carré */ }
  }
  return best;
}

/** Dessine la partie `sx..` de l'image dans le rectangle (x, y, w, h), en remplissant (le surplus est coupé). */
function coverDrawRegion(ctx, im, sx, sy, sw, sh, x, y, w, h, mode, rotate) {
  ctx.save();
  ctx.beginPath();
  ctx.rect(x, y, w, h);
  ctx.clip();
  if (rotate) {
    ctx.translate(x + w / 2, y + h / 2);
    ctx.rotate(Math.PI);
    ctx.translate(-(x + w / 2), -(y + h / 2));
  }
  if (mode === "stretch") {
    ctx.drawImage(im, sx, sy, sw, sh, x, y, w, h);
  } else {
    const r = mode === "fit" ? Math.min(w / sw, h / sh) : Math.max(w / sw, h / sh);
    const dw = sw * r, dh = sh * r;
    ctx.drawImage(im, sx, sy, sw, sh, x + (w - dw) / 2, y + (h - dh) / 2, dw, dh);
  }
  ctx.restore();
}

/** La pochette importée refaite pour cette partie. Rend les rôles couverts (front, back, spine…). */
function coverImported(ctx, part, k, W, H) {
  const covered = new Set();
  const imp = cover.imp;
  if (!imp) return covered;
  const im = imp.img;
  const T = COVER_TARGETS[part];
  if (cover.fit !== "auto") {
    coverDrawRegion(ctx, im, 0, 0, im.width, im.height, 0, 0, W, H, cover.fit, false);
    Object.keys(T.panels).forEach(r => covered.add(r));
    return covered;
  }
  const S = COVER_SOURCES[cover.impKind === "auto" ? imp.kind : cover.impKind] || COVER_SOURCES.photo;
  const pick = role => {
    const p = S.panels;
    if (role === "front") return p.front ? [p.front, false] : p.back ? [p.back, false] : null;
    if (role === "back") return p.back ? [p.back, false] : null;
    if (role === "spine" || role === "spineR") return p.spine ? [p.spine, false] : p.spineR ? [p.spineR, false] : null;
    if (role === "spineL") return p.spineL ? [p.spineL, false] : p.spine ? [p.spine, true] : null;
    return null;
  };
  Object.entries(T.panels).forEach(([role, [a, b]]) => {
    const src = pick(role);
    if (!src) return;
    const [[f0, f1], rot] = src;
    coverDrawRegion(ctx, im, f0 * im.width, 0, (f1 - f0) * im.width, im.height, a * k, 0, (b - a) * k, H, "fill", rot);
    covered.add(role);
  });
  return covered;
}

const cover = {
  part: "front",
  theme: "nuit",
  mode: "gradient", c1: "#0f2027", c2: "#2c5364", angle: "135",
  bgImage: null, dim: true,
  text: "#ffffff", accent: "#8fe3ff", font: "sans",
  title: "", artist: "", info: "", tracks: "",
  photo: null,
  lay: JSON.parse(JSON.stringify(COVER_LAYOUT)),
  boxes: [], drag: null, scale: 1,
  pick: { front: true, back: true, label: true, dvd: false, bluray: false },
  pdf: null,
  // Pochette importée : { img, kind (reconnue), name } ; façon de l'adapter ; textes de TAMGA par-dessus.
  imp: null, impKind: "auto", fit: "auto", overlay: false,
};

/* --- dessin ------------------------------------------------------------------------------------- */

/** Couleur claire ? (pour l'ombre du texte) */
function coverLight(hex) {
  const n = parseInt(String(hex).replace("#", ""), 16);
  const r = (n >> 16) & 255, g = (n >> 8) & 255, b = n & 255;
  return (0.299 * r + 0.587 * g + 0.114 * b) / 255 > 0.6;
}

/** Les zones d'une partie (mm) : « main » pour le titre et la photo, « list » pour les morceaux,
 *  « spines » pour les tranches. */
function coverZones(part) {
  const P = COVER_PARTS[part];
  if (part === "back") return { main: { x: 6.5, y: 0, w: 137, h: P.h }, list: { x: 12, y: P.h * 0.22, w: 126, h: P.h * 0.64 }, spines: [{ x: 0, w: 6.5 }, { x: 143.5, w: 6.5 }], back: { x: 6.5, y: 0, w: 137, h: P.h } };
  if (part === "dvd" || part === "bluray") {
    const [a, b] = P.folds;
    return { main: { x: b, y: 0, w: P.w - b, h: P.h }, back: { x: 0, y: 0, w: a, h: P.h }, list: { x: 8, y: P.h * 0.2, w: a - 16, h: P.h * 0.62 }, spines: [{ x: a, w: b - a }] };
  }
  return { main: { x: 0, y: 0, w: P.w, h: P.h } };
}

function coverFill(ctx, W, H) {
  if (cover.mode === "image" && cover.bgImage) {
    const im = cover.bgImage;
    const r = Math.max(W / im.width, H / im.height);
    const w = im.width * r, h = im.height * r;
    ctx.drawImage(im, (W - w) / 2, (H - h) / 2, w, h);
    if (cover.dim) { ctx.fillStyle = "rgba(0,0,0,0.28)"; ctx.fillRect(0, 0, W, H); }
    return;
  }
  if (cover.mode === "gradient") {
    let g;
    if (cover.angle === "radial") {
      g = ctx.createRadialGradient(W / 2, H / 2, 0, W / 2, H / 2, Math.hypot(W, H) / 2);
    } else {
      const a = (parseFloat(cover.angle) - 90) * Math.PI / 180;
      const dx = Math.cos(a), dy = Math.sin(a);
      const half = (Math.abs(W * dx) + Math.abs(H * dy)) / 2;
      g = ctx.createLinearGradient(W / 2 - dx * half, H / 2 - dy * half, W / 2 + dx * half, H / 2 + dy * half);
    }
    g.addColorStop(0, cover.c1);
    g.addColorStop(1, cover.c2);
    ctx.fillStyle = g;
  } else {
    ctx.fillStyle = cover.c1;
  }
  ctx.fillRect(0, 0, W, H);
}

/** Écrit un texte centré en (cx, cy), réduit s'il est trop large. Rend sa boîte. */
function coverText(ctx, text, cx, cy, size, maxW, color, weight) {
  if (!text) return null;
  let s = size;
  ctx.font = `${weight} ${s}px ${COVER_FONTS[cover.font] || COVER_FONTS.sans}`;
  while (s > 4 && ctx.measureText(text).width > maxW) {
    s *= 0.94;
    ctx.font = `${weight} ${s}px ${COVER_FONTS[cover.font] || COVER_FONTS.sans}`;
  }
  ctx.textAlign = "center";
  ctx.textBaseline = "middle";
  ctx.save();
  ctx.shadowColor = coverLight(color) ? "rgba(0,0,0,0.45)" : "rgba(255,255,255,0.35)";
  ctx.shadowBlur = s * 0.18;
  ctx.fillStyle = color;
  ctx.fillText(text, cx, cy);
  ctx.restore();
  const w = Math.min(maxW, ctx.measureText(text).width);
  return { x: cx - w / 2, y: cy - s * 0.6, w, h: s * 1.2 };
}

/** La liste des morceaux, sur une ou deux colonnes, assez petite pour tenir. */
function coverList(ctx, z, k) {
  const lines = cover.tracks.split("\n").map(l => l.trim()).filter(Boolean);
  if (!lines.length) return;
  const cols = lines.length > 14 ? 2 : 1;
  const rows = Math.ceil(lines.length / cols);
  const colW = z.w * k / cols;
  let s = Math.min(z.h * k / rows * 0.78, z.h * k * 0.065);
  const font = sz => `400 ${sz}px ${COVER_FONTS[cover.font] || COVER_FONTS.sans}`;
  ctx.font = font(s);
  const widest = Math.max(...lines.map(l => ctx.measureText(l).width));
  if (widest > colW * 0.95) s *= colW * 0.95 / widest;
  ctx.font = font(s);
  ctx.textAlign = "left";
  ctx.textBaseline = "middle";
  ctx.fillStyle = cover.text;
  const lh = Math.min(s * 1.35, z.h * k / rows);
  const top = z.y * k + (z.h * k - lh * rows) / 2 + lh / 2;
  lines.forEach((l, i) => {
    const c = Math.floor(i / rows), r = i % rows;
    ctx.fillText(l, z.x * k + c * colW + colW * 0.025, top + r * lh);
  });
}

/** Dessine une partie à `k` points par millimètre. `guides` : plis et bords (aperçu seulement). */
function coverDraw(ctx, part, k, guides) {
  const P = COVER_PARTS[part];
  const W = P.w * k, H = P.h * k;
  const lay = cover.lay[part];
  const Z = coverZones(part);
  const boxes = [];
  ctx.save();
  ctx.clearRect(0, 0, W, H);
  if (P.round) {
    ctx.beginPath();
    ctx.arc(W / 2, H / 2, W / 2, 0, Math.PI * 2);
    ctx.clip();
  }
  coverFill(ctx, W, H);
  // Pochette importée, refaite à la taille de cette partie ; les textes de TAMGA seulement là où elle ne
  // couvre pas (ou si la case « par-dessus » est cochée).
  const covered = coverImported(ctx, part, k, W, H);
  const mainRole = COVER_TARGETS[part].main;
  const showMain = !covered.has(mainRole) || cover.overlay;
  const showBack = !covered.has("back") || cover.overlay;
  const showSpines = !(covered.has("spine") || covered.has("spineL")) || cover.overlay;
  // Photo : sur le devant (ou toute l'étiquette ronde).
  if (cover.photo && lay.photo && showMain) {
    const im = cover.photo;
    const z = Z.main;
    let w, h;
    if (part === "label") {
      const r = Math.max(W / im.width, H / im.height) * lay.photo.s;
      w = im.width * r; h = im.height * r;
    } else {
      const side = Math.min(z.w, z.h) * 0.62 * k * lay.photo.s;
      const r = Math.min(side / im.width, side / im.height);
      w = im.width * r; h = im.height * r;
    }
    const cx = (z.x + z.w * lay.photo.x) * k, cy = (z.y + z.h * lay.photo.y) * k;
    ctx.drawImage(im, cx - w / 2, cy - h / 2, w, h);
    boxes.push({ item: "photo", zone: "main", x: cx - w / 2, y: cy - h / 2, w, h });
  }
  const z = Z.main;
  const unit = Math.min(z.w, z.h) * k;
  const maxW = part === "label" ? W * 0.62 : z.w * k * 0.9;
  const tb = showMain ? coverText(ctx, cover.title, (z.x + z.w * lay.title.x) * k, (z.y + z.h * lay.title.y) * k, unit * 0.085 * lay.title.s, maxW, cover.text, 700) : null;
  if (tb) boxes.push(Object.assign({ item: "title", zone: "main" }, tb));
  const ab = showMain ? coverText(ctx, cover.artist, (z.x + z.w * lay.artist.x) * k, (z.y + z.h * lay.artist.y) * k, unit * 0.055 * lay.artist.s, maxW, cover.accent, 500) : null;
  if (ab) boxes.push(Object.assign({ item: "artist", zone: "main" }, ab));
  // Dos : titre (arrière du CD), liste, petit texte.
  if (Z.back && showBack) {
    const b = Z.back;
    const bu = Math.min(b.w, b.h) * k;
    if (part !== "back") {
      coverText(ctx, cover.title, (b.x + b.w / 2) * k, (b.y + b.h * 0.09) * k, bu * 0.075, b.w * k * 0.9, cover.text, 700);
    }
    coverList(ctx, Z.list, k);
    if (lay.info) {
      const ib = coverText(ctx, cover.info, (b.x + b.w * lay.info.x) * k, (b.y + b.h * lay.info.y) * k, bu * 0.04 * lay.info.s, b.w * k * 0.92, cover.accent, 400);
      if (ib) boxes.push(Object.assign({ item: "info", zone: "back" }, ib));
    }
  }
  // Tranches : « Titre — Artiste », de bas en haut à gauche, de haut en bas à droite (comme en magasin).
  (showSpines ? Z.spines || [] : []).forEach((sp, i) => {
    const text = [cover.title, cover.artist].filter(Boolean).join(" — ");
    if (!text) return;
    ctx.save();
    ctx.translate((sp.x + sp.w / 2) * k, H / 2);
    ctx.rotate(i === 0 && part === "back" ? -Math.PI / 2 : Math.PI / 2);
    coverText(ctx, text, 0, 0, sp.w * k * 0.58, H * 0.9, cover.text, 700);
    ctx.restore();
  });
  ctx.restore();
  if (P.round) {
    // Le trou du milieu et le dehors du disque : transparents.
    ctx.save();
    ctx.globalCompositeOperation = "destination-out";
    ctx.beginPath();
    ctx.arc(W / 2, H / 2, P.hole / 2 * k, 0, Math.PI * 2);
    ctx.fill();
    ctx.restore();
  }
  if (guides) {
    ctx.save();
    ctx.strokeStyle = "rgba(255,255,255,0.55)";
    ctx.setLineDash([4, 4]);
    ctx.lineWidth = 1;
    (P.spines || P.folds || []).forEach(f => { ctx.beginPath(); ctx.moveTo(f * k, 0); ctx.lineTo(f * k, H); ctx.stroke(); });
    if (P.round) {
      ctx.beginPath(); ctx.arc(W / 2, H / 2, W / 2 - 0.5, 0, Math.PI * 2); ctx.stroke();
      ctx.beginPath(); ctx.arc(W / 2, H / 2, P.hole / 2 * k, 0, Math.PI * 2); ctx.stroke();
    }
    ctx.restore();
  }
  return boxes;
}

/** Une partie en image à `dpi` points par pouce : JPEG sur fond blanc (PDF) ou PNG transparent. */
function coverRender(part, dpi, type) {
  const P = COVER_PARTS[part];
  const k = dpi / 25.4;
  const c = document.createElement("canvas");
  c.width = Math.round(P.w * k);
  c.height = Math.round(P.h * k);
  const ctx = c.getContext("2d");
  coverDraw(ctx, part, k, false);
  if (type === "image/png") return c.toDataURL("image/png");
  const out = document.createElement("canvas");
  out.width = c.width;
  out.height = c.height;
  const o = out.getContext("2d");
  o.fillStyle = "#ffffff";
  o.fillRect(0, 0, out.width, out.height);
  o.drawImage(c, 0, 0);
  return out.toDataURL("image/jpeg", 0.92);
}

/* --- écran -------------------------------------------------------------------------------------- */

function coverPreview() {
  const cv = $("cover-canvas");
  if (!cv || $("disc-cover").hidden) return;
  const P = COVER_PARTS[cover.part];
  const room = Math.min(cv.parentElement.clientWidth || 600, 720);
  const maxH = 420;
  const k = Math.min(room / P.w, maxH / P.h);
  const dpr = window.devicePixelRatio || 1;
  cv.width = Math.round(P.w * k * dpr);
  cv.height = Math.round(P.h * k * dpr);
  cv.style.width = Math.round(P.w * k) + "px";
  cv.style.height = Math.round(P.h * k) + "px";
  const ctx = cv.getContext("2d");
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  cover.scale = k;
  cover.boxes = coverDraw(ctx, cover.part, k, true);
}

function renderCover() {
  document.querySelectorAll("#cover-parts button").forEach(b => {
    b.classList.toggle("active", b.dataset.part === cover.part);
    b.setAttribute("aria-selected", b.dataset.part === cover.part ? "true" : "false");
  });
  $("cover-c2-row").hidden = cover.mode !== "gradient";
  $("cover-angle-row").hidden = cover.mode !== "gradient";
  $("cover-bgimg-row").hidden = cover.mode !== "image";
  $("cover-c1-name").textContent = t(cover.mode === "gradient" ? "cover.color1" : "cover.color_bg");
  $("cover-photo-remove").hidden = !cover.photo;
  $("cover-import-opts").hidden = !cover.imp;
  $("cover-import-remove").hidden = !cover.imp;
  if (cover.imp) {
    $("cover-import-name").textContent = cover.imp.name;
    $("cover-overlay").checked = cover.overlay;
    $("cover-import-kind").disabled = cover.fit !== "auto";
  }
  const lay = cover.lay[cover.part];
  $("cover-size-title").value = Math.round(lay.title.s * 100);
  $("cover-size-artist").value = Math.round(lay.artist.s * 100);
  $("cover-size-photo-row").hidden = !cover.photo || !lay.photo;
  if (lay.photo) $("cover-size-photo").value = Math.round(lay.photo.s * 100);
  $("cover-fill-cda").hidden = typeof cda === "undefined" || !cda.songs.length;
  $("cover-fill-burn").hidden = typeof disc === "undefined" || !(disc.burnItems || []).length;
  Object.keys(COVER_PARTS).forEach(p => { $("cover-pick-" + p).checked = !!cover.pick[p]; });
  $("cover-pdf").disabled = !Object.values(cover.pick).some(Boolean);
  coverPreview();
}

/** Remplit les menus (thèmes, sens du dégradé, polices) dans la langue choisie. */
function coverMenus() {
  const fill = (id, items) => {
    const sel = $(id);
    const keep = sel.value;
    sel.innerHTML = "";
    items.forEach(([v, key]) => { const o = el("option", "", t(key)); o.value = v; sel.appendChild(o); });
    if (keep) sel.value = keep;
  };
  fill("cover-theme", [["", "cover.theme_pick"]].concat(COVER_THEMES.map(th => [th.id, "cover.theme_" + th.id])));
  fill("cover-bg-mode", [["solid", "cover.bg_solid"], ["gradient", "cover.bg_gradient"], ["image", "cover.bg_image"]]);
  fill("cover-angle", [["180", "cover.dir_down"], ["90", "cover.dir_right"], ["135", "cover.dir_diag"], ["45", "cover.dir_diag_up"], ["radial", "cover.dir_round"]]);
  fill("cover-font", Object.keys(COVER_FONTS).map(f => [f, "cover.font_" + f]));
  fill("cover-import-kind", [["auto", "cover.kind_auto"]].concat(Object.keys(COVER_SOURCES).map(k => [k, "cover.kind_" + k])));
  fill("cover-import-fit", [["auto", "cover.fit_auto"], ["fill", "cover.fit_fill"], ["fit", "cover.fit_fit"], ["stretch", "cover.fit_stretch"]]);
  if (cover.imp) $("cover-import-kind").options[0].textContent = t("cover.kind_auto_is", { k: t("cover.kind_" + cover.imp.kind) });
  $("cover-import-kind").value = cover.impKind;
  $("cover-import-fit").value = cover.fit;
  $("cover-bg-mode").value = cover.mode;
  $("cover-angle").value = cover.angle;
  $("cover-font").value = cover.font;
  $("cover-theme").value = "";
}

function coverApplyTheme(id) {
  const th = COVER_THEMES.find(x => x.id === id);
  if (!th) return;
  Object.assign(cover, { theme: id, c1: th.c1, c2: th.c2, angle: th.angle, text: th.text, accent: th.accent });
  if (cover.mode !== "image" || !cover.bgImage) cover.mode = th.mode;
  coverSyncInputs();
}

function coverSyncInputs() {
  $("cover-c1").value = cover.c1;
  $("cover-c2").value = cover.c2;
  $("cover-text").value = cover.text;
  $("cover-accent").value = cover.accent;
  $("cover-bg-mode").value = cover.mode;
  $("cover-angle").value = cover.angle;
  $("cover-font").value = cover.font;
  $("cover-title").value = cover.title;
  $("cover-artist").value = cover.artist;
  $("cover-tracks").value = cover.tracks;
  $("cover-info").value = cover.info;
  $("cover-dim").checked = cover.dim;
}

/** « 3:45 » */
function coverMinSec(seconds) {
  const s = Math.round(seconds);
  return Math.floor(s / 60) + ":" + String(s % 60).padStart(2, "0");
}

/** La liste des morceaux du CD audio (titre — artiste s'il change, durée). */
function coverFillCda() {
  if (typeof cda === "undefined" || !cda.songs.length) return;
  const cdArtist = ($("cda-artist").value || "").trim();
  cover.tracks = cda.songs.map((s, i) => {
    const who = s.artist && s.artist !== cdArtist ? " — " + s.artist : "";
    return `${i + 1}. ${s.title || s.name}${who}   ${coverMinSec(s.seconds)}`;
  }).join("\n");
  if (!cover.title) cover.title = ($("cda-title").value || "").trim();
  if (!cover.artist) cover.artist = cdArtist;
}

function coverFillBurn() {
  if (typeof disc === "undefined" || !(disc.burnItems || []).length) return;
  cover.tracks = disc.burnItems.map(p => String(p).split(/[\\/]/).pop()).join("\n");
  if (!cover.title) cover.title = ($("disc-burn-label") && $("disc-burn-label").value) || "";
}

/** Ouvre l'écran : les textes du CD audio (ou des fichiers à graver) s'il n'y a encore rien. */
function coverOpen() {
  coverMenus();
  if (!cover.tracks) {
    if (typeof cda !== "undefined" && cda.songs.length) coverFillCda();
    else coverFillBurn();
  }
  coverSyncInputs();
  $("cover-status").hidden = true;
  $("cover-open-pdf").hidden = true;
  requestAnimationFrame(renderCover);
}

async function coverLoadImage(which) {
  const f = await TAURI.dialog.open({ multiple: false, filters: [{ name: t("cover.images"), extensions: ["jpg", "jpeg", "png", "webp", "gif", "bmp"] }] });
  if (!f) return;
  const path = typeof f === "string" ? f : f.path;
  try {
    const url = await invoke("cover_image", { path });
    const im = new Image();
    im.onload = () => {
      if (which === "bg") { cover.bgImage = im; cover.mode = "image"; $("cover-bg-mode").value = "image"; }
      else cover.photo = im;
      renderCover();
    };
    im.src = url;
  } catch (e) {
    coverStatus(errText(e), false);
  }
}

function coverStatus(text, ok) {
  const st = $("cover-status");
  st.hidden = false;
  st.textContent = text;
  st.className = "install-status " + (ok ? "ok" : "err");
}

/** Nom de fichier tiré du titre. */
function coverFileName(ext) {
  const base = (cover.title || t("cover.file")).replace(/[\\/:*?"<>|]+/g, " ").trim().slice(0, 60) || "pochette";
  return base + "." + ext;
}

async function coverSavePdf() {
  const parts = Object.keys(COVER_PARTS).filter(p => cover.pick[p]);
  if (!parts.length) return;
  const out = await TAURI.dialog.save({ defaultPath: coverFileName("pdf"), filters: [{ name: "PDF", extensions: ["pdf"] }] });
  if (!out) return;
  $("cover-pdf").disabled = true;
  coverStatus(t("cover.making"), true);
  await new Promise(r => setTimeout(r, 30));
  try {
    const data = parts.map(p => [p, coverRender(p, 300, "image/jpeg")]);
    await invoke("cover_pdf", { parts: data, out });
    cover.pdf = out;
    coverStatus(t("cover.pdf_done", { file: out.split(/[\\/]/).pop() }), true);
    $("cover-open-pdf").hidden = false;
    if (typeof Sons !== "undefined") Sons.play("success");
  } catch (e) {
    coverStatus(errText(e), false);
  }
  $("cover-pdf").disabled = false;
}

/** Enregistre la partie montrée, dans le format choisi (PNG, JPG, WebP, BMP, TIFF ou PDF à la vraie taille). */
async function coverSavePart() {
  const part = cover.part;
  const base = coverFileName("png").replace(/\.png$/, " — " + t("cover.short_" + part) + ".png");
  const out = await TAURI.dialog.save({
    defaultPath: base,
    filters: [
      { name: "PNG", extensions: ["png"] }, { name: "JPG", extensions: ["jpg", "jpeg"] }, { name: "WebP", extensions: ["webp"] },
      { name: "BMP", extensions: ["bmp"] }, { name: "TIFF", extensions: ["tif", "tiff"] }, { name: "PDF", extensions: ["pdf"] },
    ],
  });
  if (!out) return;
  coverStatus(t("cover.making_part"), true);
  await new Promise(r => setTimeout(r, 30));
  try {
    await invoke("cover_save_part", { kind: part, data: coverRender(part, part === "label" ? 600 : 300, "image/png"), out });
    coverStatus(t("cover.png_done", { file: out.split(/[\\/]/).pop() }), true);
    if (out.toLowerCase().endsWith(".pdf")) { cover.pdf = out; $("cover-open-pdf").hidden = false; }
  } catch (e) {
    coverStatus(errText(e), false);
  }
}

/** Importe une pochette (image, ou première page d'un PDF) ; sous Linux, l'outil qui lit les PDF est
 *  installé s'il manque. */
async function coverImport() {
  const f = await TAURI.dialog.open({ multiple: false, filters: [{ name: t("cover.covers"), extensions: ["jpg", "jpeg", "png", "webp", "bmp", "gif", "tif", "tiff", "ico", "pdf"] }, { name: "*", extensions: ["*"] }] });
  if (!f) return;
  const path = typeof f === "string" ? f : f.path;
  coverStatus(t("cover.importing"), true);
  let url = null;
  try {
    url = await invoke("cover_import", { path });
  } catch (e) {
    if (String(e).startsWith("err.cover_need_pdftoppm")) {
      try {
        coverStatus(t("cover.pdf_tool"), true);
        await invoke("cover_pdf_tool_install");
        url = await invoke("cover_import", { path });
      } catch (e2) { coverStatus(errText(e2), false); return; }
    } else { coverStatus(errText(e), false); return; }
  }
  const im = new Image();
  im.onload = () => {
    cover.imp = { img: im, kind: coverDetect(im), name: path.split(/[\\/]/).pop() };
    cover.impKind = "auto";
    cover.fit = "auto";
    cover.overlay = false;
    $("cover-status").hidden = true;
    coverMenus();
    renderCover();
  };
  im.onerror = () => coverStatus(t("err.cover_image"), false);
  im.src = url;
}

/* Faire glisser le titre, l'artiste, la photo ou le petit texte sur l'aperçu. */
function coverPointer(ev) {
  const cv = $("cover-canvas");
  const r = cv.getBoundingClientRect();
  return { x: ev.clientX - r.left, y: ev.clientY - r.top };
}

function coverDown(ev) {
  const p = coverPointer(ev);
  const hit = cover.boxes.slice().reverse().find(b => p.x >= b.x - 4 && p.x <= b.x + b.w + 4 && p.y >= b.y - 4 && p.y <= b.y + b.h + 4);
  if (!hit) return;
  const lay = cover.lay[cover.part][hit.item];
  cover.drag = { item: hit.item, zone: hit.zone, start: p, from: { x: lay.x, y: lay.y } };
  $("cover-canvas").setPointerCapture(ev.pointerId);
  ev.preventDefault();
}

function coverMove(ev) {
  const cv = $("cover-canvas");
  const p = coverPointer(ev);
  if (!cover.drag) {
    cv.style.cursor = cover.boxes.some(b => p.x >= b.x - 4 && p.x <= b.x + b.w + 4 && p.y >= b.y - 4 && p.y <= b.y + b.h + 4) ? "grab" : "default";
    return;
  }
  const d = cover.drag;
  const z = coverZones(cover.part)[d.zone];
  const lay = cover.lay[cover.part][d.item];
  lay.x = Math.min(1, Math.max(0, d.from.x + (p.x - d.start.x) / (z.w * cover.scale)));
  lay.y = Math.min(1, Math.max(0, d.from.y + (p.y - d.start.y) / (z.h * cover.scale)));
  cv.style.cursor = "grabbing";
  coverPreview();
}

function coverUp() { cover.drag = null; }

function initCover() {
  if (!$("disc-cover")) return;
  $("btn-open-disc-cover").addEventListener("click", () => openDisc("cover"));
  document.querySelectorAll("#cover-parts button").forEach(b => b.addEventListener("click", () => { cover.part = b.dataset.part; renderCover(); }));
  $("cover-theme").addEventListener("change", e => { coverApplyTheme(e.target.value); renderCover(); });
  $("cover-bg-mode").addEventListener("change", e => {
    cover.mode = e.target.value;
    if (cover.mode === "image" && !cover.bgImage) coverLoadImage("bg");
    renderCover();
  });
  [["cover-c1", "c1"], ["cover-c2", "c2"], ["cover-text", "text"], ["cover-accent", "accent"]].forEach(([id, key]) => $(id).addEventListener("input", e => { cover[key] = e.target.value; renderCover(); }));
  $("cover-angle").addEventListener("change", e => { cover.angle = e.target.value; renderCover(); });
  $("cover-font").addEventListener("change", e => { cover.font = e.target.value; renderCover(); });
  $("cover-dim").addEventListener("change", e => { cover.dim = e.target.checked; renderCover(); });
  [["cover-title", "title"], ["cover-artist", "artist"], ["cover-tracks", "tracks"], ["cover-info", "info"]].forEach(([id, key]) => $(id).addEventListener("input", e => { cover[key] = e.target.value; coverPreview(); }));
  [["cover-size-title", "title"], ["cover-size-artist", "artist"], ["cover-size-photo", "photo"]].forEach(([id, item]) => $(id).addEventListener("input", e => {
    const l = cover.lay[cover.part][item];
    if (l) { l.s = e.target.value / 100; coverPreview(); }
  }));
  $("cover-bgimg").addEventListener("click", () => coverLoadImage("bg"));
  $("cover-photo").addEventListener("click", () => coverLoadImage("photo"));
  $("cover-photo-remove").addEventListener("click", () => { cover.photo = null; renderCover(); });
  $("cover-fill-cda").addEventListener("click", () => { coverFillCda(); coverSyncInputs(); renderCover(); });
  $("cover-fill-burn").addEventListener("click", () => { coverFillBurn(); coverSyncInputs(); renderCover(); });
  $("cover-reset").addEventListener("click", () => { cover.lay[cover.part] = JSON.parse(JSON.stringify(COVER_LAYOUT[cover.part])); renderCover(); });
  Object.keys(COVER_PARTS).forEach(p => $("cover-pick-" + p).addEventListener("change", e => { cover.pick[p] = e.target.checked; renderCover(); }));
  $("cover-pdf").addEventListener("click", coverSavePdf);
  $("cover-png").addEventListener("click", coverSavePart);
  $("cover-import").addEventListener("click", coverImport);
  $("cover-import-remove").addEventListener("click", () => { cover.imp = null; coverMenus(); renderCover(); });
  $("cover-import-kind").addEventListener("change", e => { cover.impKind = e.target.value; renderCover(); });
  $("cover-import-fit").addEventListener("change", e => { cover.fit = e.target.value; renderCover(); });
  $("cover-overlay").addEventListener("change", e => { cover.overlay = e.target.checked; renderCover(); });
  $("cover-open-pdf").addEventListener("click", () => { if (cover.pdf) invoke("cover_open", { path: cover.pdf }).catch(e => coverStatus(errText(e), false)); });
  const cv = $("cover-canvas");
  cv.addEventListener("pointerdown", coverDown);
  cv.addEventListener("pointermove", coverMove);
  cv.addEventListener("pointerup", coverUp);
  cv.addEventListener("pointercancel", coverUp);
  window.addEventListener("resize", () => coverPreview());
  // Les polices de TAMGA chargées : l'aperçu redessiné avec elles.
  if (document.fonts && document.fonts.ready) document.fonts.ready.then(() => coverPreview());
}

initCover();
