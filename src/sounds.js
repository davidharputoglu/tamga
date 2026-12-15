// Sons de TAMGA : de petits sons doux, fabriqués par l'application elle-même (Web Audio), sans
// fichier audio. Chaque son correspond à ce qui se passe, sans exagération :
//   tap      geste ordinaire (bouton, onglet, liste)          — clic à peine audible
//   on, off  case cochée / décochée                           — clic qui monte / qui descend
//   page     changement d'écran                               — léger glissé
//   open     fenêtre qui s'ouvre (paramètres, machines…)      — deux notes brèves qui montent
//   close    fenêtre qui se ferme                             — deux notes brèves qui descendent
//   file     fichier déposé ou choisi                         — « pop » léger
//   start    conversion, installation… lancée                 — clic plus franc
//   notify   petit message (copié, information)               — une note claire et courte
//   ok       vérification terminée sans erreur                — une note de clochette
//   success  conversion, installation… terminée               — carillon calme, deux notes qui montent
//   warning  avertissement                                    — une note simple et neutre
//   error    erreur                                           — deux notes douces qui descendent
// Réglages (Paramètres → Sons) : sons activés (oui par défaut) et volume (60 % par défaut).
//
// TAMGA's sounds: small soft sounds synthesised by the app itself (Web Audio), no audio files.

const Sons = (() => {
  const KEY_ON = "tamga-sounds";
  const KEY_VOL = "tamga-sound-volume";
  const get = k => { try { return localStorage.getItem(k); } catch (e) { return null; } };
  const set = (k, v) => { try { localStorage.setItem(k, v); } catch (e) { /* pas de stockage */ } };

  let ctx = null;
  let master = null;

  function enabled() { return get(KEY_ON) !== "0"; }
  function volume() {
    const v = parseInt(get(KEY_VOL), 10);
    return v >= 0 && v <= 100 ? v : 60;
  }

  function audio() {
    if (!ctx) {
      const AC = window.AudioContext || window.webkitAudioContext;
      if (!AC) return null;
      try {
        ctx = new AC();
        // Les aigus sont un peu adoucis pour que rien ne soit criard.
        const soft = ctx.createBiquadFilter();
        soft.type = "lowpass";
        soft.frequency.value = 4500;
        master = ctx.createGain();
        master.connect(soft);
        soft.connect(ctx.destination);
      } catch (e) {
        ctx = null;
        return null;
      }
    }
    if (ctx.state === "suspended") ctx.resume().catch(() => {});
    return ctx;
  }

  // Niveau général des sons.
  const GAIN = 3;
  // Clochette : la note et deux harmoniques plus faibles.
  const BELL = [[2, 0.16], [3.01, 0.05]];
  // Chaque son : une ou plusieurs notes { at: début (s), f: fréquence (Hz), f2: fréquence d'arrivée,
  // d: durée (s), g: volume, type: forme d'onde, partials: harmoniques [rapport, volume] }.
  const RECIPES = {
    tap: [{ f: 1250, d: 0.04, g: 0.03 }],
    on: [{ f: 1050, f2: 1450, d: 0.06, g: 0.035 }],
    off: [{ f: 1300, f2: 900, d: 0.06, g: 0.03 }],
    page: [{ f: 620, f2: 820, d: 0.09, g: 0.03 }],
    open: [{ f: 660, d: 0.07, g: 0.04 }, { at: 0.05, f: 990, d: 0.1, g: 0.035 }],
    close: [{ f: 880, d: 0.07, g: 0.035 }, { at: 0.05, f: 587, d: 0.1, g: 0.035 }],
    file: [{ f: 420, f2: 880, d: 0.08, g: 0.06 }],
    start: [{ f: 523, d: 0.12, g: 0.05, partials: [[1.5, 0.45]] }],
    notify: [{ f: 880, d: 0.25, g: 0.035, partials: BELL }],
    ok: [{ f: 1047, d: 0.4, g: 0.04, partials: BELL }],
    success: [{ f: 784, d: 0.6, g: 0.06, partials: BELL }, { at: 0.13, f: 1047, d: 0.85, g: 0.06, partials: BELL }],
    warning: [{ f: 440, d: 0.38, g: 0.06, type: "triangle" }],
    error: [{ f: 330, d: 0.26, g: 0.065, partials: [[2, 0.1]] }, { at: 0.19, f: 262, d: 0.42, g: 0.065, partials: [[2, 0.1]] }]
  };
  // Le son le plus important l'emporte quand plusieurs arrivent pour un même geste
  // (ex. le clic du bouton « Convertir » et le son du travail qui commence).
  const PRIO = { tap: 1, on: 1, off: 1, page: 2, open: 3, close: 3, notify: 3, ok: 4, file: 4, start: 5, warning: 6, success: 7, error: 8 };

  function note(c, t0, o, vol) {
    const d = o.d || 0.1;
    const peak = Math.max(0.0002, (o.g || 0.05) * vol);
    const env = c.createGain();
    env.gain.setValueAtTime(0.0001, t0);
    env.gain.exponentialRampToValueAtTime(peak, t0 + 0.005);
    env.gain.exponentialRampToValueAtTime(0.0001, t0 + d);
    env.connect(master);
    for (const [ratio, pg] of [[1, 1], ...(o.partials || [])]) {
      const osc = c.createOscillator();
      osc.type = o.type || "sine";
      osc.frequency.setValueAtTime(o.f * ratio, t0);
      if (o.f2) osc.frequency.exponentialRampToValueAtTime(o.f2 * ratio, t0 + d * 0.6);
      const g = c.createGain();
      g.gain.value = pg;
      osc.connect(g);
      g.connect(env);
      osc.start(t0);
      osc.stop(t0 + d + 0.05);
    }
  }

  function render(name, delay) {
    const c = audio();
    if (!c || !RECIPES[name]) return;
    // Volume réglé (0 à 100 %) ; à 100 %, le son le plus fort reste bien en dessous du maximum.
    const vol = (volume() / 100) * GAIN;
    if (vol <= 0) return;
    const t0 = c.currentTime + 0.01 + (delay || 0);
    for (const o of RECIPES[name]) note(c, t0 + (o.at || 0), o, vol);
  }

  let pending = null;
  let timer = null;
  let lastAt = 0;
  let lastPrio = 0;

  // Les derniers sons joués (pour les tests de l'interface).
  const history = [];

  function flush() {
    const n = pending;
    pending = null;
    if (!n) return;
    lastAt = performance.now();
    lastPrio = PRIO[n] || 0;
    history.push(n);
    if (history.length > 50) history.shift();
    render(n);
  }

  /** Joue un son (s'il est activé). */
  function play(name) {
    if (!enabled() || !RECIPES[name]) return;
    const p = PRIO[name] || 0;
    // Un son au moins aussi important vient d'être joué pour ce geste : pas de doublon.
    if (performance.now() - lastAt < 150 && p <= lastPrio) return;
    if (pending && (PRIO[pending] || 0) >= p) return;
    pending = name;
    clearTimeout(timer);
    timer = setTimeout(flush, 15);
  }

  /** Fait entendre tous les sons, l'un après l'autre (bouton « Écouter » des Paramètres). */
  function demo() {
    const order = ["tap", "open", "file", "start", "success", "notify", "warning", "error", "close"];
    order.forEach((n, i) => render(n, i * 0.75));
  }

  // ------------------------------------------------------------ sons des gestes ordinaires
  const CLICKABLE = "button, [role='button'], [role='tab'], [role='radio'], a[href], summary, .lang-btn";
  function bindGlobal() {
    // Le navigateur ne laisse jouer du son qu'après un geste de l'utilisateur : le moteur audio est
    // préparé (ou réveillé) au premier appui sur une touche ou un bouton de la souris.
    const unlock = () => { if (enabled()) audio(); };
    document.addEventListener("pointerdown", unlock, true);
    document.addEventListener("keydown", unlock, true);
    document.addEventListener("click", e => {
      const b = e.target.closest && e.target.closest(CLICKABLE);
      if (!b || b.disabled) return;
      const s = b.dataset ? b.dataset.sound : null;
      if (s === "none") return;
      play(s || "tap");
    });
    document.addEventListener("change", e => {
      const el = e.target;
      if (!el || el.dataset.sound === "none") return;
      if (el.type === "checkbox") play(el.checked ? "on" : "off");
      else if (el.tagName === "SELECT" || el.type === "radio") play("tap");
    });
    // Fenêtres (paramètres, machines, à propos…) : ouverture et fermeture.
    if (window.HTMLDialogElement) {
      const proto = HTMLDialogElement.prototype;
      const showModal = proto.showModal;
      proto.showModal = function () {
        if (!this.open && this.dataset.sound !== "none") play("open");
        return showModal.apply(this, arguments);
      };
    }
    // L'événement « close » ne remonte pas : on l'écoute à la descente (capture).
    document.addEventListener("close", e => {
      if (e.target && e.target.tagName === "DIALOG" && e.target.dataset.sound !== "none") play("close");
    }, true);
  }
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", bindGlobal);
  else bindGlobal();

  return {
    play,
    demo,
    history,
    get state() { return ctx ? ctx.state : "none"; },
    get enabled() { return enabled(); },
    set enabled(v) { set(KEY_ON, v ? "1" : "0"); },
    get volume() { return volume(); },
    set volume(v) { set(KEY_VOL, String(Math.max(0, Math.min(100, Math.round(v))))); }
  };
})();
