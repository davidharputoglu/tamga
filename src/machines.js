// TAMGA — galerie des machines : on choisit la machine, TAMGA en déduit l'architecture
// (la fin du nom du fichier : _arm64.deb, .aarch64.rpm, _armhf.deb…).
// Seules les machines dont le processeur est pris en charge par TAMGA sont présentes.
// Les dessins sont faits ici, en SVG (aucune photo, aucun logo de marque).

/* Couleurs des dessins (les mêmes en thème clair et sombre). */
const MC = {
  green: "#2f7d52", blue: "#24508f", black: "#262a31", red: "#9a3030", purple: "#5a3f8f",
  teal: "#1f6f6c", navy: "#22304f", orange: "#b5621f",
  metal: "#c4cbd3", metalD: "#8b949e", chip: "#16181d", gold: "#d8ac3a", port: "#aab3bc",
  screen: "#0f2f38", glow: "#37d6cf", case: "#3a404b", caseL: "#4b5260", beige: "#d9d0b8", beigeD: "#b7ad93"
};

function svgWrap(body, title) {
  return `<svg viewBox="0 0 160 110" role="img" aria-label="${title || ""}" xmlns="http://www.w3.org/2000/svg">${body}</svg>`;
}

/** Écran allumé (reflet turquoise de TAMGA). */
function screenArt(x, y, w, h, r) {
  return `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${r || 2}" fill="${MC.screen}"/>` +
    `<path d="M${x + w * 0.1} ${y + h * 0.75} L${x + w * 0.35} ${y + h * 0.45} L${x + w * 0.5} ${y + h * 0.6} L${x + w * 0.75} ${y + h * 0.3} L${x + w * 0.9} ${y + h * 0.42}" fill="none" stroke="${MC.glow}" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" opacity=".85"/>` +
    `<rect x="${x + w * 0.1}" y="${y + h * 0.14}" width="${w * 0.3}" height="${Math.max(2, h * 0.08)}" rx="1" fill="${MC.glow}" opacity=".45"/>`;
}

/** Carte électronique (Raspberry Pi, Orange Pi, RISC-V…). o : couleur, taille, prises. */
function boardArt(o) {
  const W = o.w || 124, H = o.h || 80;
  const x = (160 - W) / 2, y = (110 - H) / 2 + 2;
  let s = `<rect x="${x + 2}" y="${y + 3}" width="${W}" height="${H}" rx="6" fill="rgba(0,0,0,.25)"/>`;
  s += `<rect x="${x}" y="${y}" width="${W}" height="${H}" rx="6" fill="${o.color}" stroke="rgba(0,0,0,.35)"/>`;
  // Pistes discrètes
  s += `<path d="M${x + 10} ${y + H - 12} h${W * 0.35} l6 -6 h${W * 0.2}" fill="none" stroke="rgba(255,255,255,.12)" stroke-width="1.2"/>`;
  s += `<path d="M${x + 12} ${y + H * 0.5} h${W * 0.15} l5 5 h${W * 0.1}" fill="none" stroke="rgba(255,255,255,.1)" stroke-width="1.2"/>`;
  // Trous de fixation
  const holes = o.zero ? [[x + 5, y + 5], [x + W - 5, y + 5], [x + 5, y + H - 5], [x + W - 5, y + H - 5]]
    : [[x + 6, y + 6], [x + W - 30, y + 6], [x + 6, y + H - 6], [x + W - 30, y + H - 6]];
  for (const [hx, hy] of holes) s += `<circle cx="${hx}" cy="${hy}" r="2.6" fill="#0c0e11" stroke="${MC.gold}" stroke-width="1"/>`;
  // Connecteur GPIO (deux rangées de broches dorées) le long du bord haut
  if (o.gpio !== false) {
    const n = o.zero ? 18 : 20, gx = x + (o.zero ? 12 : 12), gw = (o.zero ? W - 24 : W - 48);
    s += `<rect x="${gx - 1.5}" y="${y + 2.5}" width="${gw + 1}" height="8.5" rx="1" fill="#111"/>`;
    for (let i = 0; i < n; i++) for (let r = 0; r < 2; r++) {
      s += `<rect x="${gx + i * gw / n}" y="${y + 3.6 + r * 3.6}" width="${gw / n * 0.55}" height="2.3" fill="${MC.gold}"/>`;
    }
  }
  // Processeur, avec radiateur ou ventilateur
  const ss = Math.min(W, H) * (o.zero ? 0.42 : 0.3);
  const sx = x + W * (o.zero ? 0.36 : 0.3) - ss / 2, sy = y + H * (o.zero ? 0.62 : 0.55) - ss / 2;
  if (o.fan) {
    s += `<rect x="${sx - 3}" y="${sy - 3}" width="${ss + 6}" height="${ss + 6}" rx="3" fill="${MC.black}" stroke="${MC.metalD}"/>`;
    const cx = sx + ss / 2, cy = sy + ss / 2, r = ss / 2;
    s += `<circle cx="${cx}" cy="${cy}" r="${r}" fill="#0f1114" stroke="${MC.metalD}"/>`;
    for (let k = 0; k < 7; k++) {
      const a = k * Math.PI * 2 / 7;
      s += `<path d="M${cx} ${cy} Q${cx + Math.cos(a + 0.5) * r * 0.9} ${cy + Math.sin(a + 0.5) * r * 0.9} ${cx + Math.cos(a) * r * 0.92} ${cy + Math.sin(a) * r * 0.92}" fill="none" stroke="${MC.metalD}" stroke-width="1.4"/>`;
    }
    s += `<circle cx="${cx}" cy="${cy}" r="${r * 0.22}" fill="${MC.metalD}"/>`;
  } else if (o.heatsink) {
    s += `<rect x="${sx}" y="${sy}" width="${ss}" height="${ss}" rx="2" fill="${MC.metal}"/>`;
    for (let k = 1; k < 6; k++) s += `<line x1="${sx + k * ss / 6}" y1="${sy + 2}" x2="${sx + k * ss / 6}" y2="${sy + ss - 2}" stroke="${MC.metalD}" stroke-width="1.2"/>`;
  } else {
    s += `<rect x="${sx}" y="${sy}" width="${ss}" height="${ss}" rx="2" fill="${MC.chip}" stroke="#3a3f47"/>`;
    s += `<circle cx="${sx + 4}" cy="${sy + 4}" r="1.1" fill="#555"/>`;
  }
  // Mémoire et petites puces
  if (!o.zero) {
    s += `<rect x="${sx + ss + 8}" y="${sy + 2}" width="${ss * 0.6}" height="${ss * 0.7}" rx="1.5" fill="${MC.chip}"/>`;
    s += `<rect x="${x + 10}" y="${y + 16}" width="10" height="7" rx="1" fill="${MC.chip}"/>`;
  } else {
    s += `<rect x="${sx + ss + 10}" y="${sy + 4}" width="${ss * 0.55}" height="${ss * 0.55}" rx="1.5" fill="${MC.chip}"/>`;
  }
  // Prises
  if (o.zero) {
    // Mini-prises sur le bord bas
    for (const px of [x + W * 0.55, x + W * 0.72, x + W * 0.84]) s += `<rect x="${px}" y="${y + H - 6}" width="9" height="8" rx="1.5" fill="${MC.port}" stroke="${MC.metalD}"/>`;
    s += `<rect x="${x + W * 0.12}" y="${y + H - 6}" width="14" height="8" rx="1.5" fill="${MC.port}" stroke="${MC.metalD}"/>`;
  } else {
    const usb = o.usb == null ? 4 : o.usb, rx = x + W - 24;
    let py = y + 6;
    if (o.eth !== false) {
      s += `<rect x="${rx}" y="${py}" width="28" height="20" rx="2" fill="${MC.port}" stroke="${MC.metalD}"/>`;
      s += `<rect x="${rx + 6}" y="${py + 5}" width="16" height="10" rx="1" fill="#2a2e35"/>`;
      py += 23;
    }
    for (let i = 0; i < usb / 2; i++) {
      s += `<rect x="${rx}" y="${py}" width="28" height="19" rx="2" fill="${MC.port}" stroke="${MC.metalD}"/>`;
      s += `<rect x="${rx + 5}" y="${py + 3.5}" width="18" height="4" rx="1" fill="${o.usb3 && i === 0 ? "#2d64c8" : "#2a2e35"}"/>`;
      s += `<rect x="${rx + 5}" y="${py + 11.5}" width="18" height="4" rx="1" fill="${o.usb3 && i === 0 ? "#2d64c8" : "#2a2e35"}"/>`;
      py += 22;
    }
    // HDMI et alimentation sur le bord bas
    for (let i = 0; i < (o.hdmi || 1); i++) s += `<rect x="${x + 30 + i * 15}" y="${y + H - 7}" width="12" height="8" rx="1.5" fill="${MC.port}" stroke="${MC.metalD}"/>`;
    s += `<rect x="${x + 10}" y="${y + H - 7}" width="11" height="8" rx="1.5" fill="${MC.port}" stroke="${MC.metalD}"/>`;
  }
  // Témoin lumineux
  s += `<circle cx="${x + (o.zero ? W - 12 : 13)}" cy="${y + H - (o.zero ? 14 : 15)}" r="1.8" fill="#57e389"/>`;
  return s;
}

/** Module de calcul (carte étroite avec ses connecteurs). */
function moduleArt(o) {
  const W = 120, H = 62, x = 20, y = 26;
  let s = `<rect x="${x + 2}" y="${y + 3}" width="${W}" height="${H}" rx="5" fill="rgba(0,0,0,.25)"/>`;
  s += `<rect x="${x}" y="${y}" width="${W}" height="${H}" rx="5" fill="${o.color}" stroke="rgba(0,0,0,.35)"/>`;
  s += `<rect x="${x + 14}" y="${y + 14}" width="30" height="30" rx="2" fill="${MC.metal}"/>`;
  for (let k = 1; k < 6; k++) s += `<line x1="${x + 14 + k * 5}" y1="${y + 16}" x2="${x + 14 + k * 5}" y2="${y + 42}" stroke="${MC.metalD}" stroke-width="1.1"/>`;
  s += `<rect x="${x + 52}" y="${y + 16}" width="18" height="22" rx="1.5" fill="${MC.chip}"/>`;
  s += `<rect x="${x + 76}" y="${y + 16}" width="26" height="14" rx="1.5" fill="${MC.chip}"/>`;
  s += `<rect x="${x + 76}" y="${y + 34}" width="12" height="9" rx="1" fill="${MC.chip}"/>`;
  for (const cx of [x + 8, x + W - 8]) for (const cy of [y + 8, y + H - 8]) s += `<circle cx="${cx}" cy="${cy}" r="2.4" fill="#0c0e11" stroke="${MC.gold}"/>`;
  // Connecteurs sous la carte
  s += `<rect x="${x + 16}" y="${y + H - 3}" width="38" height="6" rx="1" fill="#111"/><rect x="${x + 66}" y="${y + H - 3}" width="38" height="6" rx="1" fill="#111"/>`;
  s += `<circle cx="${x + W - 16}" cy="${y + 12}" r="1.8" fill="#57e389"/>`;
  return s;
}

/** Ordinateur dans un clavier (Raspberry Pi 400 / 500). */
function keyboardArt(o) {
  let s = `<path d="M14 84 L22 40 Q24 34 30 34 L130 34 Q136 34 138 40 L146 84 Z" fill="rgba(0,0,0,.25)" transform="translate(2,3)"/>`;
  s += `<path d="M14 84 L22 40 Q24 34 30 34 L130 34 Q136 34 138 40 L146 84 Z" fill="${o.color}" stroke="rgba(0,0,0,.35)"/>`;
  s += `<path d="M18 84 L146 84 L146 90 Q146 92 144 92 L16 92 Q14 92 14 90 L14 84 Z" fill="${o.dark}"/>`;
  const rows = [[28, 41, 14], [26, 51, 14], [24, 61, 13], [22, 71, 12]];
  rows.forEach(([x0, yy, n], ri) => {
    for (let i = 0; i < n; i++) s += `<rect x="${x0 + i * 8.6 + ri * 1.5}" y="${yy}" width="7" height="7" rx="1.3" fill="${o.keys}"/>`;
  });
  s += `<rect x="52" y="78" width="56" height="5" rx="1.3" fill="${o.keys}"/>`;
  return s;
}

function desktopArt() {
  let s = `<rect x="14" y="14" width="96" height="62" rx="5" fill="${MC.case}" stroke="#1d2027"/>`;
  s += screenArt(19, 19, 86, 50, 2);
  s += `<path d="M54 76 L70 76 L74 90 L50 90 Z" fill="${MC.caseL}"/><rect x="40" y="89" width="44" height="4" rx="2" fill="${MC.case}"/>`;
  // Tour
  s += `<rect x="116" y="26" width="32" height="68" rx="4" fill="${MC.case}" stroke="#1d2027"/>`;
  s += `<rect x="121" y="32" width="22" height="5" rx="1" fill="${MC.caseL}"/><rect x="121" y="40" width="22" height="5" rx="1" fill="${MC.caseL}"/>`;
  s += `<circle cx="132" cy="58" r="4.5" fill="none" stroke="${MC.glow}" stroke-width="1.6"/><line x1="132" y1="53" x2="132" y2="57" stroke="${MC.glow}" stroke-width="1.6"/>`;
  for (let i = 0; i < 4; i++) s += `<line x1="121" y1="${70 + i * 4}" x2="143" y2="${70 + i * 4}" stroke="${MC.caseL}" stroke-width="1.5"/>`;
  return s;
}

function laptopArt(o) {
  const c = o && o.silver ? MC.metal : MC.case, d = o && o.silver ? MC.metalD : "#1d2027";
  let s = `<rect x="32" y="14" width="96" height="62" rx="5" fill="${c}" stroke="${d}"/>`;
  s += screenArt(37, 19, 86, 52, 2);
  s += `<path d="M18 80 L32 76 L128 76 L142 80 L142 84 Q142 88 138 88 L22 88 Q18 88 18 84 Z" fill="${c}" stroke="${d}"/>`;
  s += `<rect x="66" y="80" width="28" height="3" rx="1.5" fill="${d}"/>`;
  if (o && o.notch) s += `<rect x="74" y="19" width="12" height="3.5" rx="1.5" fill="${c}"/>`;
  return s;
}

function miniPcArt() {
  let s = `<path d="M30 46 L80 30 L132 46 L82 62 Z" fill="${MC.caseL}" stroke="#1d2027"/>`;
  s += `<path d="M30 46 L82 62 L82 86 L30 70 Z" fill="${MC.case}" stroke="#1d2027"/>`;
  s += `<path d="M82 62 L132 46 L132 70 L82 86 Z" fill="#30353f" stroke="#1d2027"/>`;
  // Face avant (pente 16/52) : bouton et prises
  const fy = x => 46 + (x - 30) * 16 / 52;
  s += `<circle cx="40" cy="${fy(40) + 11}" r="3" fill="none" stroke="${MC.glow}" stroke-width="1.4"/>`;
  for (const px of [52, 63, 74]) {
    s += `<path d="M${px} ${fy(px) + 9} L${px + 7} ${fy(px + 7) + 9} L${px + 7} ${fy(px + 7) + 14} L${px} ${fy(px) + 14} Z" fill="${MC.port}"/>`;
  }
  s += `<path d="M60 42 L80 36 L102 42 L82 48 Z" fill="none" stroke="${MC.glow}" stroke-width="1" opacity=".6"/>`;
  return s;
}

function handheldArt() {
  let s = `<rect x="10" y="30" width="140" height="54" rx="22" fill="${MC.case}" stroke="#1d2027"/>`;
  s += screenArt(44, 38, 72, 38, 3);
  s += `<circle cx="27" cy="48" r="7" fill="#1b1e24" stroke="${MC.caseL}" stroke-width="2"/>`;
  s += `<circle cx="133" cy="64" r="7" fill="#1b1e24" stroke="${MC.caseL}" stroke-width="2"/>`;
  s += `<path d="M22 66 h10 M27 61 v10" stroke="${MC.metalD}" stroke-width="3" stroke-linecap="round"/>`;
  for (const [bx, by] of [[133, 40], [127, 46], [139, 46], [133, 52]]) s += `<circle cx="${bx}" cy="${by}" r="2.6" fill="${MC.metalD}"/>`;
  return s;
}

function serverArt(o) {
  let s = "";
  for (let i = 0; i < 3; i++) {
    const y = 18 + i * 26;
    s += `<rect x="16" y="${y}" width="128" height="22" rx="3" fill="${i === 1 && o && o.accent ? o.accent : MC.case}" stroke="#1d2027"/>`;
    for (let k = 0; k < 6; k++) s += `<rect x="${22 + k * 13}" y="${y + 5}" width="10" height="12" rx="1.5" fill="#20242b" stroke="${MC.caseL}"/>`;
    s += `<circle cx="112" cy="${y + 11}" r="2" fill="#57e389"/><circle cx="120" cy="${y + 11}" r="2" fill="${MC.glow}"/>`;
    s += `<rect x="128" y="${y + 6}" width="10" height="10" rx="1.5" fill="${MC.caseL}"/>`;
  }
  return s;
}

function mainframeArt() {
  let s = "";
  for (const [x, c] of [[24, MC.case], [64, "#2d3340"], [104, MC.case]]) {
    s += `<rect x="${x}" y="10" width="36" height="90" rx="3" fill="${c}" stroke="#1d2027"/>`;
    for (let k = 0; k < 9; k++) s += `<line x1="${x + 5}" y1="${18 + k * 6}" x2="${x + 31}" y2="${18 + k * 6}" stroke="${MC.caseL}" stroke-width="1.4"/>`;
    s += `<rect x="${x + 6}" y="76" width="24" height="16" rx="2" fill="#20242b"/>`;
    s += `<circle cx="${x + 12}" cy="84" r="1.8" fill="#57e389"/><circle cx="${x + 18}" cy="84" r="1.8" fill="${MC.glow}"/><circle cx="${x + 24}" cy="84" r="1.8" fill="#57e389"/>`;
  }
  return s;
}

function phoneArt() {
  let s = `<rect x="56" y="8" width="48" height="94" rx="9" fill="${MC.case}" stroke="#1d2027"/>`;
  s += screenArt(60, 16, 40, 76, 4);
  s += `<rect x="73" y="11" width="14" height="2.5" rx="1.2" fill="#1d2027"/>`;
  return s;
}

function oldPcArt() {
  let s = `<rect x="18" y="66" width="124" height="26" rx="3" fill="${MC.beige}" stroke="${MC.beigeD}"/>`;
  s += `<rect x="26" y="72" width="44" height="5" rx="1" fill="${MC.beigeD}"/><rect x="26" y="80" width="30" height="3" rx="1" fill="${MC.beigeD}"/>`;
  s += `<circle cx="126" cy="79" r="4" fill="none" stroke="#6f8f6f" stroke-width="1.5"/>`;
  s += `<path d="M38 12 L122 12 Q128 12 128 18 L128 58 Q128 64 122 64 L38 64 Q32 64 32 58 L32 18 Q32 12 38 12 Z" fill="${MC.beige}" stroke="${MC.beigeD}"/>`;
  s += `<rect x="40" y="18" width="80" height="40" rx="6" fill="#1d3b2e"/>`;
  s += `<text x="46" y="32" font-family="monospace" font-size="8" fill="#7cf29a">$ tamga_</text>`;
  return s;
}

const MACHINE_ART = {
  board: boardArt, module: moduleArt, keyboard: keyboardArt, desktop: desktopArt, laptop: laptopArt,
  minipc: miniPcArt, handheld: handheldArt, server: serverArt, mainframe: mainframeArt, phone: phoneArt, oldpc: oldPcArt
};

function machineSvg(m) {
  const [kind, o] = m.art;
  return svgWrap(MACHINE_ART[kind](o || {}), machineName(m));
}

/* Choix de processeur : 64 ou 32 bits pour les machines qui acceptent les deux systèmes. */
const A64 = { arch: "aarch64", bits: 64 }, A32 = { arch: "armv7", bits: 32 };
const X64 = { arch: "x86_64", bits: 64 };

const MACHINE_CATS = ["pc", "rpi", "boards", "arm", "riscv", "ibm"];

const MACHINES = [
  // PC (Intel, AMD)
  { id: "desktop", cat: "pc", key: "machine.desktop", models: "Intel · AMD", art: ["desktop"], opts: [X64], systems: "Linux Mint · Ubuntu · Fedora · Debian · openSUSE · Arch" },
  { id: "laptop", cat: "pc", key: "machine.laptop", models: "Intel · AMD", art: ["laptop"], opts: [X64], systems: "Linux Mint · Ubuntu · Fedora · Debian · openSUSE" },
  { id: "minipc", cat: "pc", key: "machine.minipc", models: "Intel NUC · Beelink · Minisforum", art: ["minipc"], opts: [X64], systems: "Ubuntu · Debian · Fedora · Proxmox" },
  { id: "handheld", cat: "pc", key: "machine.handheld", models: "Steam Deck · ROG Ally · Legion Go", art: ["handheld"], opts: [X64], systems: "SteamOS · Bazzite · ChimeraOS" },
  { id: "server", cat: "pc", key: "machine.server", models: "Intel Xeon · AMD EPYC", art: ["server"], opts: [X64], systems: "Debian · Ubuntu Server · RHEL · AlmaLinux · Rocky" },
  { id: "oldpc", cat: "pc", key: "machine.oldpc", models: "Pentium 4 · Atom · Athlon XP", art: ["oldpc"], opts: [{ arch: "i686", bits: 32 }], systems: "Debian 12 · antiX · Slackware" },
  // Raspberry Pi
  { id: "rpi5", cat: "rpi", name: "Raspberry Pi 5", art: ["board", { color: MC.green, fan: true, usb3: true }], opts: [A64, A32], systems: "Raspberry Pi OS · Ubuntu · DietPi" },
  { id: "rpi500", cat: "rpi", name: "Raspberry Pi 500 · 400", art: ["keyboard", { color: "#e9e4e4", dark: "#c9405a", keys: "#cfc8c8" }], opts: [A64, A32], systems: "Raspberry Pi OS · Ubuntu · DietPi" },
  { id: "rpi4", cat: "rpi", name: "Raspberry Pi 4", models: "4 B", art: ["board", { color: MC.green, heatsink: true, usb3: true, hdmi: 2 }], opts: [A64, A32], systems: "Raspberry Pi OS · Ubuntu · DietPi · Fedora" },
  { id: "rpi3", cat: "rpi", name: "Raspberry Pi 3", models: "3 B · 3 B+ · 3 A+", art: ["board", { color: MC.green }], opts: [A64, A32], systems: "Raspberry Pi OS · DietPi · Ubuntu" },
  { id: "rpizero2", cat: "rpi", name: "Raspberry Pi Zero 2 W", art: ["board", { color: MC.green, zero: true, w: 132, h: 54 }], opts: [A64, A32], systems: "Raspberry Pi OS · DietPi" },
  { id: "rpicm", cat: "rpi", name: "Raspberry Pi Compute Module", models: "CM3 · CM4 · CM5", art: ["module", { color: MC.green }], opts: [A64, A32], systems: "Raspberry Pi OS · Ubuntu" },
  { id: "rpi2", cat: "rpi", name: "Raspberry Pi 2", models: "2 B", art: ["board", { color: MC.green, usb: 4 }], opts: [A32], systems: "Raspberry Pi OS · DietPi" },
  // Autres cartes ARM
  { id: "orangepi", cat: "boards", name: "Orange Pi", models: "5 · 5 Plus · 3B · Zero 3", art: ["board", { color: MC.black, heatsink: true, usb3: true, hdmi: 2 }], opts: [A64], systems: "Armbian · DietPi · Ubuntu · Debian" },
  { id: "orangepi32", cat: "boards", name: "Orange Pi (H3)", models: "PC · One · Zero", art: ["board", { color: MC.blue, usb: 2 }], opts: [A32], systems: "Armbian · DietPi" },
  { id: "rock", cat: "boards", name: "Radxa ROCK", models: "ROCK 5B · ROCK 4 · ROCK Pi", art: ["board", { color: MC.navy, fan: true, usb3: true, hdmi: 2 }], opts: [A64], systems: "Armbian · DietPi · Debian · Ubuntu" },
  { id: "odroid", cat: "boards", name: "ODROID", models: "N2+ · M1 · C4", art: ["board", { color: MC.blue, heatsink: true, usb3: true }], opts: [A64], systems: "Armbian · DietPi · Ubuntu" },
  { id: "odroidxu4", cat: "boards", name: "ODROID-XU4 · HC1", art: ["board", { color: MC.black, fan: true, usb: 2 }], opts: [A32], systems: "Armbian · DietPi · Ubuntu" },
  { id: "nanopi", cat: "boards", name: "NanoPi", models: "R5S · R6S · M4", art: ["board", { color: MC.red, heatsink: true, usb: 2 }], opts: [A64], systems: "Armbian · DietPi · FriendlyWrt" },
  { id: "pine64", cat: "boards", name: "Pine64", models: "ROCKPro64 · Quartz64 · PINE A64", art: ["board", { color: MC.black, heatsink: true }], opts: [A64], systems: "Armbian · DietPi · Manjaro ARM" },
  { id: "bananapi", cat: "boards", name: "Banana Pi", models: "M5 · M2S · BPI-R3", art: ["board", { color: MC.blue, heatsink: true }], opts: [A64], systems: "Armbian · DietPi · Ubuntu" },
  { id: "librecomputer", cat: "boards", name: "Libre Computer", models: "Le Potato · Renegade · Alta", art: ["board", { color: MC.green }], opts: [A64], systems: "Debian · Ubuntu · Raspberry Pi OS · DietPi" },
  { id: "jetson", cat: "boards", name: "NVIDIA Jetson", models: "Nano · Orin Nano · Xavier NX", art: ["module", { color: MC.black }], opts: [A64], systems: "Jetson Linux (Ubuntu)" },
  { id: "beagle", cat: "boards", name: "BeagleBone", models: "Black · Green · AI", art: ["board", { color: MC.black, usb: 0, eth: true }], opts: [A32], systems: "Debian" },
  { id: "tinker", cat: "boards", name: "ASUS Tinker Board", models: "Tinker Board · S", art: ["board", { color: MC.blue, heatsink: true }], opts: [A32], systems: "Armbian · DietPi · Tinker OS" },
  // Autres machines ARM 64 bits
  { id: "armlaptop", cat: "arm", key: "machine.arm_laptop", models: "Snapdragon X · ThinkPad X13s · Pinebook Pro", art: ["laptop"], opts: [A64], systems: "Ubuntu · Fedora · Armbian" },
  { id: "phone", cat: "arm", key: "machine.phone", models: "PinePhone · Librem 5", art: ["phone"], opts: [A64], systems: "postmarketOS · Mobian · Manjaro ARM" },
  { id: "armserver", cat: "arm", key: "machine.arm_server", models: "Ampere Altra · AWS Graviton", art: ["server", { accent: "#2f4a3a" }], opts: [A64], systems: "Ubuntu Server · Debian · RHEL · Oracle Linux" },
  // RISC-V
  { id: "visionfive", cat: "riscv", name: "StarFive VisionFive 2", art: ["board", { color: MC.teal, heatsink: true }], opts: [{ arch: "riscv64", bits: 64 }], systems: "Debian · Ubuntu · Fedora" },
  { id: "milkv", cat: "riscv", name: "Milk-V", models: "Mars · Jupiter · Pioneer", art: ["board", { color: MC.purple, fan: true }], opts: [{ arch: "riscv64", bits: 64 }], systems: "Debian · Ubuntu · Fedora" },
  { id: "licheepi", cat: "riscv", name: "Sipeed Lichee Pi 4A", art: ["module", { color: MC.black }], opts: [{ arch: "riscv64", bits: 64 }], systems: "Debian · Ubuntu" },
  { id: "bpif3", cat: "riscv", name: "Banana Pi BPI-F3", art: ["board", { color: MC.blue, heatsink: true, usb3: true }], opts: [{ arch: "riscv64", bits: 64 }], systems: "Debian · Ubuntu · Bianbu" },
  // IBM
  { id: "power", cat: "ibm", key: "machine.power", models: "Power9 · Power10 · Raptor Talos II", art: ["server", { accent: "#3b2f4f" }], opts: [{ arch: "ppc64le", bits: 64 }], systems: "RHEL · SUSE · Ubuntu · Debian" },
  { id: "mainframe", cat: "ibm", key: "machine.mainframe", models: "IBM z16 · LinuxONE", art: ["mainframe"], opts: [{ arch: "s390x", bits: 64 }], systems: "RHEL · SUSE · Ubuntu" }
];

function machineName(m) {
  return m.key ? t(m.key) : m.name;
}

/** Nom canonique, comme le moteur : amd64 → x86_64, arm64 → aarch64, armhf → armv7… */
function canonArch(a) {
  a = String(a || "").trim().toLowerCase();
  return ({ amd64: "x86_64", x64: "x86_64", "x86-64": "x86_64", arm64: "aarch64", armhf: "armv7", armv7hl: "armv7", armv7h: "armv7", armv7l: "armv7", arm: "armv7",
    i386: "i686", i486: "i686", i586: "i686", x86: "i686", ppc64el: "ppc64le", all: "noarch", any: "noarch", "": "noarch" })[a] || a;
}

/** Les deux noms de l'architecture : « arm64 · aarch64 » (.deb · .rpm). */
/** Nom court (celui des .deb) : amd64, arm64, armhf, i386… */
function archShort(arch) {
  arch = canonArch(arch);
  if (arch === "noarch") return "all";
  return { x86_64: "amd64", aarch64: "arm64", armv7: "armhf", i686: "i386", ppc64le: "ppc64el" }[arch] || arch;
}

function archNames(arch) {
  arch = canonArch(arch);
  if (arch === "noarch") return "all · noarch";
  const deb = { x86_64: "amd64", aarch64: "arm64", armv7: "armhf", i686: "i386", ppc64le: "ppc64el", riscv64: "riscv64", s390x: "s390x" }[arch] || arch;
  return deb === arch ? arch : deb + " · " + arch;
}

/** Machine qui correspond à une architecture (pour afficher « Pour : … » quand on revient). */
function machineById(id) {
  return MACHINES.find(m => m.id === id) || null;
}

/* ----------------------------------------------------------------- fenêtre de choix
   ctx : { programs: processeur des programmes du paquet (ou null), javaBundle, current: {id, arch},
           onPick(machine, option) } */
const machinePicker = { ctx: null, cat: "all", open: null };

function openMachinePicker(ctx) {
  machinePicker.ctx = ctx;
  machinePicker.open = null;
  machinePicker.cat = "all";
  $("machines-search").value = "";
  renderMachinePicker();
  const d = $("machines");
  if (!d.open) d.showModal();
  $("machines-search").focus();
}

function machineFits(m, opt) {
  const c = machinePicker.ctx || {};
  if (c.javaBundle) return opt.arch !== "i686"; // Java pour Linux 32 bits PC : non fourni
  return !c.programs || c.programs === opt.arch;
}

function renderMachinePicker() {
  const c = machinePicker.ctx || {};
  // Filtres par famille
  const chips = $("machines-cats");
  chips.innerHTML = "";
  ["all"].concat(MACHINE_CATS).forEach(cat => {
    const b = el("button", "chip-btn" + (machinePicker.cat === cat ? " active" : ""), t("machines.cat_" + cat));
    b.type = "button";
    b.addEventListener("click", () => { machinePicker.cat = cat; renderMachinePicker(); });
    chips.appendChild(b);
  });
  // Rappel : ce que contient le paquet
  const note = $("machines-note");
  if (c.javaBundle) note.textContent = t("machines.note_java");
  else if (c.programs) note.textContent = t("machines.note_programs", { arch: archNames(c.programs) });
  else note.textContent = t("machines.note_any");
  note.className = "small machines-note" + (c.programs && !c.javaBundle ? " warn" : "");

  const q = $("machines-search").value.trim().toLowerCase();
  const grid = $("machines-grid");
  grid.innerHTML = "";
  let shown = 0;
  MACHINES.forEach(m => {
    if (machinePicker.cat !== "all" && m.cat !== machinePicker.cat) return;
    const text = (machineName(m) + " " + (m.models || "") + " " + m.systems + " " + m.opts.map(o => archNames(o.arch)).join(" ")).toLowerCase();
    if (q && !text.includes(q)) return;
    shown++;
    const fits = m.opts.filter(o => machineFits(m, o));
    const card = el("div", "machine-card" + (fits.length ? "" : " off") + (c.current && c.current.id === m.id ? " current" : ""));
    card.tabIndex = 0;
    card.setAttribute("role", "button");
    const art = el("div", "machine-art");
    art.innerHTML = machineSvg(m);
    card.appendChild(art);
    card.appendChild(el("div", "machine-name", machineName(m)));
    if (m.models) card.appendChild(el("div", "machine-models", m.models));
    // Une seule possibilité : les deux noms ; 64 et 32 bits : les noms courts (détail au clic).
    const archLine = el("div", "machine-arch mono", m.opts.length === 1 ? archNames(m.opts[0].arch)
      : m.opts.map(o => archShort(o.arch)).join(" / "));
    card.appendChild(archLine);
    const badge = el("div", "machine-fit " + (fits.length ? "ok" : "no"),
      fits.length ? t("machines.fits") : (c.javaBundle ? t("machines.no_java") : t("machines.no_fit", { arch: archShort(c.programs) })));
    card.appendChild(badge);
    // Deux systèmes possibles (64 / 32 bits) : on demande lequel est installé sur la machine.
    if (machinePicker.open === m.id && m.opts.length > 1) {
      const pick = el("div", "machine-bits");
      pick.appendChild(el("div", "small muted", t("machines.which_system")));
      m.opts.forEach(o => {
        const b = el("button", "btn small" + (machineFits(m, o) ? " primary" : ""), t("machines.system_bits_btn", { bits: o.bits }) + " → " + archNames(o.arch));
        b.type = "button";
        b.addEventListener("click", ev => { ev.stopPropagation(); pickMachine(m, o); });
        pick.appendChild(b);
      });
      card.appendChild(pick);
      card.classList.add("open");
    }
    const choose = () => {
      if (m.opts.length > 1) { machinePicker.open = machinePicker.open === m.id ? null : m.id; renderMachinePicker(); return; }
      pickMachine(m, m.opts[0]);
    };
    card.addEventListener("click", choose);
    card.addEventListener("keydown", ev => { if (ev.key === "Enter" || ev.key === " ") { ev.preventDefault(); choose(); } });
    grid.appendChild(card);
  });
  $("machines-empty").hidden = shown > 0;
}

function pickMachine(m, opt) {
  const c = machinePicker.ctx;
  $("machines").close();
  if (c && c.onPick) c.onPick(m, opt);
}

/** « Raspberry Pi 4 · système 64 bits → arm64 · aarch64 ». */
function machineLabel(m, opt) {
  const bits = m.opts.length > 1 ? " · " + t("machines.system_bits", { bits: opt.bits }) : "";
  return machineName(m) + bits + " → " + archNames(opt.arch);
}
