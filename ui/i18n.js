/* Steflix Studio — traduzione dell'interfaccia.
   Il codice resta in italiano: con un'altra lingua ogni testo che compare a schermo (pagine, finestre,
   messaggi, anche quelli che arrivano dal motore in Rust) viene cercato nel dizionario di quella lingua:
   1. corrispondenza esatta;
   2. modelli con parti variabili, es. "{0} job aggiunti alla coda" → "{0} jobs added to the queue";
   3. prefissi "Etichetta:" seguiti da un valore (es. "Aggiunto alla coda: film.mkv").
   Un testo non trovato resta in italiano: non si rompe niente. I registri e i comandi non vengono toccati.
   Dizionari: i18n-en.js (window.I18N_EN) e i18n-<lingua>.js (window.I18N_DICTS.<lingua>). */
'use strict';

/// Lingue disponibili: codice, nome nella propria lingua, sigla
const I18N_LANGS = [['it', 'Italiano', 'IT'], ['en', 'English', 'EN'], ['fr', 'Français', 'FR'], ['de', 'Deutsch', 'DE'], ['es', 'Español', 'ES']];

const I18N = {
  lang: 'it',
  cur: null, // dizionario compilato della lingua attiva
  cache: {},
  observer: null,
  busy: false,
};

const I18N_EN_WORDS = { italiano: 'Italian', inglese: 'English', francese: 'French', tedesco: 'German', spagnolo: 'Spanish', giapponese: 'Japanese', copia: 'copy', 'file esterno': 'external file', 'lingua non indicata': 'language not set', video: 'video', sottotitoli: 'subtitles', e: 'and' };

/// Dizionario grezzo di una lingua: { map, titles, words, locale }
function i18nRaw(lang) {
  if (lang === 'en') return { map: window.I18N_EN || {}, titles: window.I18N_TITLES_EN || {}, words: I18N_EN_WORDS, locale: 'en-GB' };
  return (window.I18N_DICTS || {})[lang] || null;
}

/// Compila (una volta sola) il dizionario di una lingua
function i18nCompile(lang) {
  if (I18N.cache[lang]) return I18N.cache[lang];
  const raw = i18nRaw(lang);
  if (!raw) return null;
  const c = { exact: new Map(), patterns: [], prefixes: [], titles: new Map(), words: raw.words || {}, locale: raw.locale || lang };
  const esc = (s) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  for (const [it, tx] of Object.entries(raw.map || {})) {
    if (/\{\d+\}/.test(it)) {
      // modello: le parti {n} diventano gruppi
      const order = [];
      const src = '^' + it.split(/(\{\d+\})/).map((p) => {
        const m = p.match(/^\{(\d+)\}$/);
        if (m) { order.push(+m[1]); return '([\\s\\S]*?)'; }
        return esc(p);
      }).join('') + '$';
      const fixed = it.replace(/\{\d+\}/g, '').length;
      if (fixed < 3) continue;
      c.patterns.push({ re: new RegExp(src), order, tx, fixed });
    } else {
      c.exact.set(it, tx);
      if (/[:：]$/.test(it) && it.length > 3) c.prefixes.push([it, tx]);
    }
  }
  // prima i modelli con più testo fisso (più specifici)
  c.patterns.sort((a, b) => b.fixed - a.fixed);
  c.prefixes.sort((a, b) => b[0].length - a[0].length);
  for (const [it, tx] of Object.entries(raw.titles || {})) c.titles.set(it, tx);
  return (I18N.cache[lang] = c);
}

/// Formato di data e ora della lingua attiva
function i18nLocale() {
  return I18N.lang === 'it' ? 'it-IT' : (I18N.cur?.locale || 'it-IT');
}

/// Traduzione di un testo (senza spazi ai bordi); null = nessuna traduzione
function trCore(s, depth = 0) {
  const c = I18N.cur;
  if (!s || !c) return null;
  const e = c.exact.get(s);
  if (e !== undefined) return e;
  for (const p of c.patterns) {
    const m = s.match(p.re);
    if (m) {
      return p.tx.replace(/\{(\d+)\}/g, (_, n) => {
        const i = p.order.indexOf(+n);
        if (i < 0) return '';
        const v = m[i + 1];
        // anche la parte variabile può essere un testo noto (es. un messaggio del motore dentro "⚠ {0}")
        return (depth < 2 && /[A-Za-zÀ-ÿ]{3}/.test(v) ? trCore(v.trim(), depth + 1) ?? trWords(v) : null) ?? v;
      });
    }
  }
  for (const [it, tx] of c.prefixes) {
    if (s.startsWith(it)) return tx + s.slice(it.length);
  }
  // simbolo davanti (⚠ ✎ ✔ ● ♪ …): si tiene il simbolo e si traduce il resto
  const sym = s.match(/^([^\p{L}\p{N}"'(«]+)([\p{L}\p{N}][\s\S]*)$/u);
  if (sym && depth < 2) {
    const t = trCore(sym[2], depth + 1);
    if (t != null) return sym[1] + t;
  }
  return null;
}

// parole ricorrenti dentro le parti variabili dei messaggi del motore (lingue, "copia"…)
function trWords(v) {
  let changed = false;
  const out = v.replace(/file esterno|lingua non indicata|[A-Za-zÀ-ÿ]+/g, (w) => {
    const t = (I18N.cur?.words || {})[w.toLowerCase()];
    if (t) { changed = true; return t; }
    return w;
  });
  return changed ? out : null;
}

/// Traduce un testo mantenendo gli spazi ai bordi (uso dal codice: titoli delle finestre di dialogo ecc.)
function tr(s) {
  if (I18N.lang === 'it' || s == null) return s;
  const str = String(s);
  const m = str.match(/^(\s*)([\s\S]*?)(\s*)$/);
  const t = trCore(m[2]);
  return t == null ? str : m[1] + t + m[3];
}

// elementi da non tradurre: registri, comandi, campi di testo, percorsi
const I18N_SKIP = '.live-log, pre, textarea, script, style, code, .mono, .mx-cmd, [data-noi18n]';
const I18N_ATTRS = ['placeholder', 'title', 'aria-label'];

function i18nTextNode(n) {
  const p = n.parentElement;
  if (!p || p.closest(I18N_SKIP)) return;
  const cur = n.nodeValue;
  // il programma ha cambiato il testo dopo la nostra traduzione: il nuovo testo è l'originale
  if (n.__en !== undefined && cur !== n.__en) { n.__it = undefined; n.__en = undefined; }
  const orig = n.__it !== undefined ? n.__it : cur;
  if (!/[A-Za-zÀ-ÿ]/.test(orig)) return;
  const t = tr(orig);
  if (t !== orig && t !== cur) {
    n.__it = orig;
    n.__en = t;
    n.nodeValue = t;
  }
}

// per gli attributi (suggerimenti nei campi, descrizioni) si saltano solo registri e zone escluse
const I18N_SKIP_ATTR = '.live-log, pre, script, style, [data-noi18n]';

function i18nElement(el) {
  if (el.closest && el.closest(I18N_SKIP_ATTR)) return;
  // titoli di pagina con parole spezzate dal colore ("Impo<span>stazioni</span>")
  if (el.classList && el.classList.contains('ptitle') && !el.__itHtml) {
    const tx = I18N.cur && I18N.cur.titles.get(el.innerHTML.trim());
    if (tx) { el.__itHtml = el.innerHTML; el.innerHTML = tx; return; }
  }
  for (const a of I18N_ATTRS) {
    const v = el.getAttribute && el.getAttribute(a);
    if (!v) continue;
    el.__itAttr = el.__itAttr || {};
    const orig = el.__itAttr[a] !== undefined && el.__itAttr[a + ':en'] === v ? el.__itAttr[a] : v;
    const t = tr(orig);
    if (t !== v && t !== orig) { el.__itAttr[a] = orig; el.__itAttr[a + ':en'] = t; el.setAttribute(a, t); }
  }
}

function i18nApply(root) {
  if (I18N.lang === 'it' || !root) return;
  I18N.busy = true;
  try {
    if (root.nodeType === 3) { i18nTextNode(root); return; }
    if (root.nodeType !== 1 && root.nodeType !== 9) return;
    if (root.nodeType === 1) i18nElement(root);
    const els = root.querySelectorAll ? root.querySelectorAll('*') : [];
    for (const el of els) i18nElement(el);
    const w = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
    let n;
    while ((n = w.nextNode())) i18nTextNode(n);
  } finally {
    I18N.busy = false;
  }
}

/// Rimette l'italiano dove era stato tradotto
function i18nRestore() {
  const w = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  let n;
  while ((n = w.nextNode())) {
    if (n.__it !== undefined && n.nodeValue === n.__en) n.nodeValue = n.__it;
    n.__it = undefined; n.__en = undefined;
  }
  document.querySelectorAll('*').forEach((el) => {
    if (el.__itHtml) { el.innerHTML = el.__itHtml; el.__itHtml = undefined; }
    if (el.__itAttr) {
      for (const a of I18N_ATTRS) if (el.__itAttr[a] !== undefined && el.getAttribute(a) === el.__itAttr[a + ':en']) el.setAttribute(a, el.__itAttr[a]);
      el.__itAttr = undefined;
    }
  });
}

function i18nSetLang(lang) {
  if (!I18N_LANGS.some(([c]) => c === lang) || (lang !== 'it' && !i18nRaw(lang))) lang = 'it';
  if (lang === I18N.lang) return;
  // da una lingua straniera a un'altra si torna prima all'italiano, che è il testo di partenza
  if (I18N.lang !== 'it') i18nRestore();
  I18N.lang = lang;
  I18N.cur = lang === 'it' ? null : i18nCompile(lang);
  document.documentElement.lang = lang;
  try { localStorage.setItem('steflix.lang', lang); } catch (_) {}
  if (lang !== 'it') i18nApply(document.body);
}

(function i18nStart() {
  // lingua scelta l'ultima volta (subito, prima che arrivino le impostazioni): così la schermata di avvio è già giusta
  let saved = 'it';
  try { saved = localStorage.getItem('steflix.lang') || 'it'; } catch (_) {}
  I18N.observer = new MutationObserver((muts) => {
    if (I18N.lang === 'it' || I18N.busy) return;
    for (const m of muts) {
      if (m.type === 'characterData') i18nApply(m.target);
      else if (m.type === 'attributes') { if (m.target.nodeType === 1) { I18N.busy = true; try { i18nElement(m.target); } finally { I18N.busy = false; } } }
      else m.addedNodes.forEach((n) => i18nApply(n));
    }
  });
  const go = () => {
    I18N.observer.observe(document.body, { childList: true, subtree: true, characterData: true, attributes: true, attributeFilter: I18N_ATTRS });
    if (saved !== 'it') i18nSetLang(saved);
  };
  if (document.body) go(); else document.addEventListener('DOMContentLoaded', go);
})();
