// TAMGA — voyage en runes turciques pendant le travail
//
// 1. Saut dans l'hyperespace : au début du travail, les runes de l'Orkhon jaillissent du sceau
//    et filent vers l'écran en traînées turquoise, de plus en plus vite, puis un éclair.
// 2. Pluie de runes (comme dans le jeu Akbuzat, et comme la pluie de caractères de « Matrix ») :
//    des traînées de runes tombent du haut et surgissent des côtés et du bas, sur deux plans de
//    profondeur. Les mots choisis (« Vos mots en runes ») y passent en traînées plus grandes,
//    couleur or, avec un halo, écrites dans le sens de lecture : de droite à gauche à
//    l'horizontale, de haut en bas à la verticale.
// Rien ne bouge si le système demande moins d'animations, ou si la personne l'a désactivé.
//
// Rune voyage while TAMGA works: a light-speed jump out of the seal, then a Matrix-like rain of
// Old Turkic runes in which the chosen words pass by in gold.

const RuneVoyage = (() => {
  const RUNE_FIRST = 0x10C00, RUNE_COUNT = 0x49;
  const ORKHON = Array.from({ length: RUNE_COUNT }, (_, i) => String.fromCodePoint(RUNE_FIRST + i));

  // Saut
  const JUMP_PARTS = 170, DUST = 240, JUMP_MS = 1800, WARP = 3.6;
  // Pluie
  const RAIN_IN = [1150, 2300];          // la pluie apparaît pendant la sortie du saut
  const WORD_EVERY = 1.4;                // une traînée-mot toutes les 1,4 s
  const WORD_MAX = 3;                    // au plus 3 mots à l'écran
  const WORD_SCALE = 1.45;
  const LAYERS = [                       // plans de profondeur : loin, près
    { scale: 0.62, speed: 0.55, alpha: 0.32, density: 0.8 },
    { scale: 1.0, speed: 1.0, alpha: 0.85, density: 0.62 }
  ];
  const TURQUOISE = "0, 225, 217", HEAD = "214, 255, 250", GOLD = "242, 212, 138", GOLD_HALO = "242, 201, 76";

  let canvas = null, ctx = null, raf = 0, running = false;
  let w = 0, h = 0, dpr = 1, cx = 0, cy = 0, reach = 0, glyph = 24;
  let started = 0, last = 0, rainOn = false;
  let jump = [], dust = [], streams = [], wordStreams = [];
  let words = [], wordNext = 0, wordTimer = 0;
  let glyphs = ORKHON;
  const sprites = new Map();

  const reduced = () => window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  const rand = (a, b) => a + Math.random() * (b - a);
  const pick = arr => arr[(Math.random() * arr.length) | 0];

  // ---------------------------------------------------------------- dessin rapide des runes
  // Chaque rune est dessinée une fois dans une petite image (par taille et couleur), puis
  // recopiée : bien plus rapide que d'écrire du texte des centaines de fois par image.
  function sprite(ch, size, rgb, halo) {
    const key = ch + "|" + size + "|" + rgb + "|" + (halo || "");
    let s = sprites.get(key);
    if (s) return s;
    const pad = Math.ceil(size * 0.3) + (halo ? 3 : 0);
    const c = document.createElement("canvas");
    const box = Math.ceil(size * 1.3) + pad * 2;
    c.width = c.height = Math.ceil(box * dpr);
    const g = c.getContext("2d");
    g.scale(dpr, dpr);
    g.font = `${size}px "TAMGA Runes"`;
    g.textAlign = "center";
    g.textBaseline = "middle";
    if (halo) {
      g.fillStyle = `rgba(${halo}, 0.22)`;
      for (const [ox, oy] of [[-2, 0], [2, 0], [0, -2], [0, 2]]) g.fillText(ch, box / 2 + ox, box / 2 + oy);
    }
    g.fillStyle = `rgb(${rgb})`;
    g.fillText(ch, box / 2, box / 2);
    s = { c, box };
    sprites.set(key, s);
    return s;
  }

  function drawRune(ch, x, y, size, rgb, alpha, halo) {
    if (alpha <= 0.01) return;
    const s = sprite(ch, Math.round(size), rgb, halo);
    ctx.globalAlpha = Math.min(1, alpha);
    ctx.drawImage(s.c, x - s.box / 2, y - s.box / 2, s.box, s.box);
  }

  // ---------------------------------------------------------------- mise en place
  function resize() {
    dpr = Math.min(window.devicePixelRatio || 1, 2);
    w = window.innerWidth;
    h = window.innerHeight;
    canvas.width = Math.round(w * dpr);
    canvas.height = Math.round(h * dpr);
    canvas.style.width = w + "px";
    canvas.style.height = h + "px";
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    const stage = document.querySelector(".rune-stage");
    const r = stage ? stage.getBoundingClientRect() : null;
    cx = r && r.width ? r.left + r.width / 2 : w / 2;
    cy = r && r.height ? r.top + r.height / 2 : h / 2;
    reach = Math.hypot(Math.max(cx, w - cx), Math.max(cy, h - cy)) * 0.55;
    glyph = Math.max(16, Math.min(30, Math.round(h / 30)));
    sprites.clear();
    streams = [];
    LAYERS.forEach((L, li) => {
      const n = Math.round(w / (glyph * L.scale) * 0.6 * L.density);
      for (let i = 0; i < n; i++) streams.push(newStream(li, true));
    });
    wordStreams = [];
  }

  // ---------------------------------------------------------------- saut dans l'hyperespace
  function spawnJump(p, anywhere) {
    const a = Math.random() * Math.PI * 2, r = 0.08 + Math.random() * 0.92;
    p.x = Math.cos(a) * r; p.y = Math.sin(a) * r;
    p.z = anywhere ? rand(0.15, 1) : 1;
    p.word = words.length > 0 && Math.random() < 0.14;
    p.g = p.word ? pick(words) : pick(glyphs);
    p.s = (p.word ? 0.55 : 0.7) + Math.random() * 0.6;
    return p;
  }

  function phase(ms) {
    if (ms < 300) { const k = ms / 300; return { speed: -0.25 * Math.sin(k * Math.PI), flash: 0, trail: 0.2, warp: 0 }; }
    if (ms < 1150) { const k = (ms - 300) / 850, e = k * k * k; return { speed: 0.05 + (WARP - 0.05) * e, flash: k > 0.9 ? (k - 0.9) / 0.1 : 0, trail: 0.2 + 3.2 * e, warp: e }; }
    if (ms < JUMP_MS) { const k = (ms - 1150) / (JUMP_MS - 1150), e = 1 - Math.pow(1 - k, 3); return { speed: WARP + (0.11 - WARP) * e, flash: Math.max(0, 1 - k * 2), trail: 3.4 * (1 - e) + 0.35 * e, warp: 1 - e }; }
    return { speed: 0.11, flash: 0, trail: 0.35, warp: 0 };
  }

  function drawJump(ms, dt, fade) {
    const ph = phase(ms);
    ctx.globalCompositeOperation = "lighter";
    ctx.lineCap = "round";
    if (ph.warp > 0.02) {
      ctx.lineWidth = 1.2;
      for (const q of dust) {
        q.z -= ph.speed * dt * 1.15;
        if (q.z <= 0.03) { q.z = 1; continue; }
        const k = reach / q.z, kt = reach / Math.min(1, q.z + ph.speed * 0.1 * ph.trail);
        const x = cx + q.x * k, y = cy + q.y * k;
        if (x < -40 || x > w + 40 || y < -40 || y > h + 40) { q.z = 1; continue; }
        ctx.globalAlpha = 1;
        ctx.strokeStyle = `rgba(${q.white ? HEAD : TURQUOISE}, ${(0.6 * ph.warp * (1 - q.z * 0.6)).toFixed(3)})`;
        ctx.beginPath(); ctx.moveTo(cx + q.x * kt, cy + q.y * kt); ctx.lineTo(x, y); ctx.stroke();
      }
    }
    for (const p of jump) {
      p.z -= ph.speed * dt * (0.6 + p.s * 0.4);
      if (p.z > 1) p.z = 1;
      if (p.z <= 0.035) { spawnJump(p, false); continue; }
      const k = reach / p.z, x = cx + p.x * k, y = cy + p.y * k;
      if (x < -60 || x > w + 60 || y < -60 || y > h + 60) { spawnJump(p, false); continue; }
      const near = 1 - p.z;
      const alpha = Math.min(1, near * 1.4) * fade;
      const size = (7 + 30 * near * near) * p.s;
      const zt = Math.min(1, p.z + Math.max(0, ph.speed) * 0.08 * ph.trail + 0.004);
      const kt = reach / zt, tx = cx + p.x * kt, ty = cy + p.y * kt;
      if (Math.hypot(x - tx, y - ty) > 1.5) {
        const grad = ctx.createLinearGradient(tx, ty, x, y);
        grad.addColorStop(0, `rgba(${TURQUOISE}, 0)`);
        grad.addColorStop(1, `rgba(${TURQUOISE}, ${(alpha * 0.75).toFixed(3)})`);
        ctx.globalAlpha = 1;
        ctx.strokeStyle = grad;
        ctx.lineWidth = Math.max(1, size * 0.09);
        ctx.beginPath(); ctx.moveTo(tx, ty); ctx.lineTo(x, y); ctx.stroke();
      }
      const ga = alpha * Math.max(0.15, 1 - ph.trail / 3.4);
      if (ga > 0.03) {
        if (p.word) {
          ctx.globalAlpha = ga;
          ctx.font = `${size.toFixed(1)}px "TAMGA Runes"`;
          ctx.textAlign = "center"; ctx.textBaseline = "middle";
          ctx.fillStyle = `rgb(${GOLD})`;
          ctx.fillText(p.g, x, y);
        } else drawRune(p.g, x, y, size, TURQUOISE, ga);
      }
    }
    if (ph.flash > 0) {
      ctx.globalAlpha = 1;
      const g = ctx.createRadialGradient(cx, cy, 0, cx, cy, Math.max(w, h) * 0.75);
      g.addColorStop(0, `rgba(${TURQUOISE}, ${(0.5 * ph.flash).toFixed(3)})`);
      g.addColorStop(0.35, `rgba(${TURQUOISE}, ${(0.16 * ph.flash).toFixed(3)})`);
      g.addColorStop(1, `rgba(${TURQUOISE}, 0)`);
      ctx.fillStyle = g;
      ctx.fillRect(0, 0, w, h);
    }
    ctx.globalCompositeOperation = "source-over";
  }

  // ---------------------------------------------------------------- pluie de runes
  // Nouvelle traînée : 55 % tombent du haut, les autres arrivent de gauche, de droite ou du bas.
  function newStream(layer, anywhere, scale) {
    const L = LAYERS[layer];
    const size = glyph * L.scale * (scale || 1);
    const step = size * 1.15;
    const r = Math.random();
    const dir = r <= 0.55 ? [0, 1] : pick([[1, 0], [-1, 0], [0, -1]]);
    const snap = v => Math.round(v / step) * step;
    let x, y;
    if (dir[1] === 1) { x = snap(rand(0, w)); y = anywhere ? rand(-h * 0.3, h) : -step; }
    else if (dir[1] === -1) { x = snap(rand(0, w)); y = anywhere ? rand(0, h * 1.3) : h + step; }
    else if (dir[0] === 1) { x = anywhere ? rand(-w * 0.3, w) : -step; y = snap(rand(0, h)); }
    else { x = anywhere ? rand(0, w * 1.3) : w + step; y = snap(rand(0, h)); }
    const length = 6 + ((Math.random() * 17) | 0);
    return {
      layer, x, y, dir, step, size,
      speed: rand(2.5, 9) * size * L.speed,
      glyphs: Array.from({ length }, () => pick(glyphs)),
      flicker: rand(0.05, 0.25), t: 0
    };
  }

  // Traînée-mot : les runes du mot, fixes, dans le sens de lecture. glyphs[0] est la tête : en
  // descendant ou en allant vers la gauche, la première rune du mot doit être à la queue.
  function newWordStream() {
    const runes = words[wordNext % words.length];
    wordNext++;
    const letters = Array.from(runes).map(ch => (ch === " " || ch === ":") ? null : ch);
    const s = newStream(1, false, WORD_SCALE);
    if ((s.dir[1] === 1) || (s.dir[0] === -1)) letters.reverse();
    s.glyphs = letters;
    s.speed = rand(2.2, 3.6) * s.size / WORD_SCALE;
    s.word = true;
    return s;
  }

  function gone(s) {
    const n = s.glyphs.length;
    const tx = s.x - s.dir[0] * s.step * n, ty = s.y - s.dir[1] * s.step * n, m = s.step;
    return (s.dir[1] === 1 && ty > h + m) || (s.dir[1] === -1 && ty < -m) || (s.dir[0] === 1 && tx > w + m) || (s.dir[0] === -1 && tx < -m);
  }

  function drawRain(dt, fade) {
    for (let i = 0; i < streams.length; i++) {
      const s = streams[i];
      s.x += s.dir[0] * s.speed * dt;
      s.y += s.dir[1] * s.speed * dt;
      s.t += dt;
      if (s.t > s.flicker) { s.t = 0; s.glyphs[(Math.random() * s.glyphs.length) | 0] = pick(glyphs); }
      if (gone(s)) { streams[i] = newStream(s.layer, false); continue; }
      const L = LAYERS[s.layer], n = s.glyphs.length;
      for (let j = 0; j < n; j++) {
        const x = s.x - s.dir[0] * s.step * j, y = s.y - s.dir[1] * s.step * j;
        if (x < -s.step || x > w + s.step || y < -s.step || y > h + s.step) continue;
        if (j === 0) drawRune(s.glyphs[0], x, y, s.size, HEAD, L.alpha * fade);
        else drawRune(s.glyphs[j], x, y, s.size, TURQUOISE, (1 - j / n) * 0.85 * L.alpha * fade);
      }
    }
    for (let i = wordStreams.length - 1; i >= 0; i--) {
      const s = wordStreams[i];
      s.x += s.dir[0] * s.speed * dt;
      s.y += s.dir[1] * s.speed * dt;
      if (gone(s)) { wordStreams.splice(i, 1); continue; }
      s.glyphs.forEach((ch, j) => {
        if (!ch) return;
        drawRune(ch, s.x - s.dir[0] * s.step * j, s.y - s.dir[1] * s.step * j, s.size, GOLD, fade, GOLD_HALO);
      });
    }
    if (words.length) {
      wordTimer += dt;
      if (wordTimer >= WORD_EVERY && wordStreams.length < WORD_MAX) { wordTimer = 0; wordStreams.push(newWordStream()); }
    }
  }

  // Fond sombre et doux derrière le sceau et le texte : ils restent lisibles au-dessus de la pluie.
  function drawPlate(fade) {
    ctx.globalAlpha = 1;
    const r = Math.min(w, h) * 0.42;
    const g = ctx.createRadialGradient(cx, cy + 60, 0, cx, cy + 60, r);
    g.addColorStop(0, `rgba(18, 21, 29, ${(0.82 * fade).toFixed(3)})`);
    g.addColorStop(0.55, `rgba(18, 21, 29, ${(0.55 * fade).toFixed(3)})`);
    g.addColorStop(1, "rgba(18, 21, 29, 0)");
    ctx.fillStyle = g;
    ctx.fillRect(cx - r, cy + 60 - r, r * 2, r * 2);
  }

  // ---------------------------------------------------------------- boucle
  function frame(now) {
    if (!running) return;
    raf = requestAnimationFrame(frame);
    const dt = Math.min(0.05, (now - last) / 1000 || 0);
    last = now;
    const ms = now - started;
    ctx.globalAlpha = 1;
    ctx.clearRect(0, 0, w, h);
    const rainFade = Math.max(0, Math.min(1, (ms - RAIN_IN[0]) / (RAIN_IN[1] - RAIN_IN[0])));
    if (rainFade > 0) {
      rainOn = true;
      drawRain(dt, rainFade);
      drawPlate(rainFade);
    }
    const jumpFade = ms < JUMP_MS ? 1 : Math.max(0, 1 - (ms - JUMP_MS) / 600);
    if (jumpFade > 0) drawJump(ms, dt, jumpFade);
    ctx.globalAlpha = 1;
  }

  /**
   * Départ du voyage. Déjà en route (plusieurs étapes d'un même travail) : on continue.
   * @param {string[]} runeWords mots choisis, en runes (ils passent en entier, en or)
   * @param {boolean} ownLetters la pluie est faite des lettres de ces mots (sinon : tout l'alphabet)
   */
  function start(runeWords, ownLetters) {
    canvas = canvas || document.getElementById("voyage");
    if (!canvas || running || reduced()) return;
    ctx = ctx || canvas.getContext("2d");
    if (!ctx) return;
    words = (runeWords || []).filter(Boolean);
    const own = ownLetters ? words.flatMap(r => Array.from(r)).filter(g => g.codePointAt(0) >= RUNE_FIRST) : [];
    glyphs = own.length >= 6 ? own : ORKHON;
    running = true;
    canvas.hidden = false;
    const go = () => {
      if (!running) return;
      resize();
      jump = Array.from({ length: JUMP_PARTS }, () => spawnJump({}, true));
      dust = Array.from({ length: DUST }, () => {
        const a = Math.random() * Math.PI * 2, r = 0.05 + Math.random() * 0.95;
        return { x: Math.cos(a) * r, y: Math.sin(a) * r, z: rand(0.1, 1), white: Math.random() < 0.3 };
      });
      wordNext = (Math.random() * Math.max(1, words.length)) | 0;
      wordTimer = WORD_EVERY * 0.5;
      rainOn = false;
      started = last = performance.now();
      raf = requestAnimationFrame(frame);
    };
    // La police des runes doit être prête avant de dessiner.
    if (document.fonts && document.fonts.load) document.fonts.load('24px "TAMGA Runes"', ORKHON[0]).then(go, go);
    else go();
  }

  function stop() {
    if (!running) return;
    running = false;
    cancelAnimationFrame(raf);
    if (ctx) { ctx.globalAlpha = 1; ctx.clearRect(0, 0, w, h); }
    if (canvas) canvas.hidden = true;
  }

  window.addEventListener("resize", () => { if (running) resize(); });
  return { start, stop, get running() { return running; } };
})();
