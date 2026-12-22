/* Steflix Studio — interfaccia (vanilla JS, Tauri v2 con withGlobalTauri) */
'use strict';

const TAURI = window.__TAURI__;
const invoke = (cmd, args) => TAURI.core.invoke(cmd, args || {});
const listen = (ev, cb) => TAURI.event.listen(ev, cb);
// titoli e filtri delle finestre di Windows nella lingua scelta
const dlgOpts = (o) => ({ ...o, title: o.title ? tr(o.title) : o.title, filters: o.filters ? o.filters.map((f) => ({ ...f, name: tr(f.name) })) : o.filters });
const dlgOpen = (options) => invoke('plugin:dialog|open', { options: dlgOpts(options) });
const dlgSave = (options) => invoke('plugin:dialog|save', { options: dlgOpts(options) });
const $ = (s, r = document) => r.querySelector(s);
const $$ = (s, r = document) => [...r.querySelectorAll(s)];

// ─────────────────────────── definizioni ───────────────────────────

const VIDEO_EXT = ['mkv', 'mp4', 'm2ts', 'ts', 'mts', 'avi', 'mov', 'webm', 'wmv', 'flv', 'mpg', 'mpeg', 'vob', 'm4v', '3gp', 'ogv', 'y4m', 'hevc', 'h264', '264', '265', 'ivf'];
const AUDIO_EXT = ['aac', 'ac3', 'eac3', 'dts', 'thd', 'flac', 'wav', 'mp3', 'opus', 'ogg', 'm4a', 'mka', 'w64'];
const SUB_EXT = ['srt', 'ass', 'ssa', 'vtt', 'sup', 'sub', 'idx'];

const X26X_PRESETS = ['ultrafast', 'superfast', 'veryfast', 'faster', 'fast', 'medium', 'slow', 'slower', 'veryslow', 'placebo'];
const NUM = (a, b) => Array.from({ length: b - a + 1 }, (_, i) => String(a + i));

const ENC = {
  ffmpeg_x265: { label: 'x265', desc: 'HEVC software · libx265 in ffmpeg', grp: 'sw', codec: 'hevc', rates: ['crf', 'cqp', 'vbr', 'cbr', 'twopass'], presets: X26X_PRESETS, tunes: ['', 'grain', 'animation', 'psnr', 'ssim', 'fastdecode', 'zerolatency'], q: [0, 51, 0.5], qlabel: 'CRF', depth: [8, 10], opts: ['bframes', 'ref', 'lookahead', 'aq', 'keyint', 'profile', 'level', 'hwdec'], profiles: ['', 'main', 'main10', 'main12', 'main444-10'], need: 'ffmpeg' },
  ffmpeg_x264: { label: 'x264', desc: 'H.264 software · libx264 in ffmpeg', grp: 'sw', codec: 'h264', rates: ['crf', 'cqp', 'vbr', 'cbr', 'twopass'], presets: X26X_PRESETS, tunes: ['', 'film', 'animation', 'grain', 'stillimage', 'fastdecode', 'zerolatency'], q: [0, 51, 0.5], qlabel: 'CRF', depth: [8, 10], opts: ['bframes', 'ref', 'lookahead', 'aq', 'keyint', 'profile', 'level', 'hwdec'], profiles: ['', 'baseline', 'main', 'high', 'high10', 'high422', 'high444'], need: 'ffmpeg' },
  ffmpeg_svtav1: { label: 'SVT-AV1', desc: 'AV1 software · libsvtav1 in ffmpeg', grp: 'sw', codec: 'av1', rates: ['crf', 'vbr', 'cbr'], presets: NUM(0, 13), tunes: ['', '0', '1', '2'], tuneLabels: { '': 'default', 0: '0 · VQ (visivo)', 1: '1 · PSNR', 2: '2 · SSIM' }, q: [1, 63, 1], qlabel: 'CRF', depth: [8, 10], opts: ['keyint', 'lookahead', 'hwdec'], need: 'ffmpeg' },
  ffmpeg_vp9: { label: 'VP9', desc: 'VP9 software · libvpx (web)', grp: 'sw', codec: 'vp9', rates: ['crf', 'vbr', 'twopass'], presets: NUM(0, 8), presetLabel: 'cpu-used', q: [0, 63, 1], qlabel: 'CRF', depth: [8, 10], opts: ['keyint', 'hwdec'], need: 'ffmpeg' },
  ffmpeg_prores: { label: 'ProRes', desc: 'Apple ProRes · intermedio per montaggio', grp: 'sw', codec: 'prores', rates: [], presets: [], q: null, depth: [10], opts: ['profile', 'hwdec'], profiles: ['0', '1', '2', '3', '4', '5'], profileLabels: { 0: 'Proxy', 1: 'LT', 2: 'Standard', 3: 'HQ', 4: '4444', 5: '4444 XQ' }, need: 'ffmpeg' },
  ffmpeg_ffv1: { label: 'FFV1', desc: 'Lossless · archiviazione', grp: 'sw', codec: 'ffv1', rates: [], presets: [], q: null, depth: [8, 10], opts: ['hwdec'], need: 'ffmpeg' },
  x265: { label: 'x265 CLI', desc: 'x265.exe dedicato (Patman/Mod) · HDR10', grp: 'sw', codec: 'hevc', rates: ['crf', 'cqp', 'vbr', 'cbr', 'twopass'], presets: X26X_PRESETS, tunes: ['', 'grain', 'animation', 'psnr', 'ssim', 'fastdecode', 'zerolatency'], q: [0, 51, 0.5], qlabel: 'CRF', depth: [8, 10], opts: ['bframes', 'ref', 'lookahead', 'aq', 'keyint', 'profile', 'level', 'hwdec'], profiles: ['', 'main', 'main10', 'main12'], need: 'x265' },
  x264: { label: 'x264 CLI', desc: 'x264.exe dedicato', grp: 'sw', codec: 'h264', rates: ['crf', 'cqp', 'vbr', 'cbr', 'twopass'], presets: X26X_PRESETS, tunes: ['', 'film', 'animation', 'grain', 'stillimage', 'fastdecode', 'zerolatency'], q: [0, 51, 0.5], qlabel: 'CRF', depth: [8, 10], opts: ['bframes', 'ref', 'lookahead', 'aq', 'keyint', 'profile', 'level', 'hwdec'], profiles: ['', 'baseline', 'main', 'high', 'high10'], need: 'x264' },
  svtav1: { label: 'SVT-AV1 CLI', desc: 'SvtAv1EncApp.exe dedicato', grp: 'sw', codec: 'av1', rates: ['crf', 'cqp', 'vbr', 'cbr'], presets: NUM(0, 13), tunes: ['', '0', '1', '2'], q: [1, 63, 1], qlabel: 'CRF', depth: [8, 10], opts: ['keyint', 'lookahead', 'hwdec'], need: 'svtav1' },
  nvencc: { label: 'NVEncC', desc: 'NVIDIA · filtri CUDA, HDR10+/Dolby Vision, AI upscaling', grp: 'nv', codecs: ['hevc', 'av1', 'h264'], rates: ['crf', 'cqp', 'vbr', 'cbr', 'twopass'], presets: NUM(1, 7).map((x) => 'p' + x), tunes: ['', 'hq', 'uhq', 'lowlatency'], q: [0, 51, 0.5], qlabel: 'QVBR', depth: [8, 10], opts: ['bframes', 'ref', 'lookahead', 'aq', 'multipass', 'gpu', 'keyint', 'profile', 'level', 'hwdec'], profiles: ['', 'main', 'main10', 'high'], need: 'nvencc' },
  ffmpeg_nvenc: { label: 'NVENC (ffmpeg)', desc: 'NVIDIA tramite ffmpeg, nessun tool extra', grp: 'nv', codecs: ['hevc', 'av1', 'h264'], rates: ['crf', 'cqp', 'vbr', 'cbr', 'twopass'], presets: NUM(1, 7).map((x) => 'p' + x), tunes: ['', 'hq', 'uhq', 'll', 'ull', 'lossless'], q: [0, 51, 0.5], qlabel: 'CQ', depth: [8, 10], opts: ['bframes', 'ref', 'lookahead', 'aq', 'multipass', 'gpu', 'keyint', 'profile', 'hwdec'], profiles: ['', 'main', 'main10', 'high'], hw: 'nvenc' },
  qsvencc: { label: 'QSVEncC', desc: 'Intel Quick Sync · filtri GPU', grp: 'in', codecs: ['hevc', 'av1', 'h264'], rates: ['crf', 'cqp', 'vbr', 'cbr', 'qvbr'], presets: ['best', 'higher', 'high', 'balanced', 'fast', 'faster', 'fastest'], q: [1, 51, 1], qlabel: 'ICQ', depth: [8, 10], opts: ['bframes', 'ref', 'lookahead', 'gpu', 'keyint', 'profile', 'level', 'hwdec'], profiles: ['', 'main', 'main10', 'high'], need: 'qsvencc' },
  ffmpeg_qsv: { label: 'QSV (ffmpeg)', desc: 'Intel tramite ffmpeg', grp: 'in', codecs: ['hevc', 'av1', 'h264', 'vp9'], rates: ['crf', 'cqp', 'vbr', 'cbr'], presets: ['veryslow', 'slower', 'slow', 'medium', 'fast', 'faster', 'veryfast'], q: [1, 51, 1], qlabel: 'ICQ', depth: [8, 10], opts: ['bframes', 'ref', 'lookahead', 'keyint', 'profile', 'hwdec'], profiles: ['', 'main', 'main10', 'high'], hw: 'qsv' },
  vceencc: { label: 'VCEEncC', desc: 'AMD AMF · filtri GPU', grp: 'amd', codecs: ['hevc', 'av1', 'h264'], rates: ['crf', 'cqp', 'vbr', 'cbr'], presets: ['slower', 'slow', 'balanced', 'fast'], q: [1, 51, 1], qlabel: 'QVBR', depth: [8, 10], opts: ['bframes', 'ref', 'lookahead', 'aq', 'gpu', 'keyint', 'profile', 'level', 'hwdec'], profiles: ['', 'main', 'main10', 'high'], need: 'vceencc' },
  ffmpeg_amf: { label: 'AMF (ffmpeg)', desc: 'AMD tramite ffmpeg', grp: 'amd', codecs: ['hevc', 'av1', 'h264'], rates: ['crf', 'cqp', 'vbr', 'cbr'], presets: ['quality', 'balanced', 'speed'], q: [1, 51, 1], qlabel: 'QVBR', depth: [8, 10], opts: ['bframes', 'lookahead', 'aq', 'keyint', 'profile', 'hwdec'], profiles: ['', 'main', 'main10', 'high'], hw: 'amf' },
  copy: { label: 'Copia', desc: 'Nessuna ricodifica (remux)', grp: 'cp', codec: 'copy', rates: [], presets: [], q: null, depth: [], opts: [], need: 'ffmpeg' },
};
const GROUPS = [
  ['sw', 'Software (CPU)', 'SW'],
  ['nv', 'NVIDIA', 'NVIDIA'],
  ['in', 'Intel', 'INTEL'],
  ['amd', 'AMD', 'AMD'],
  ['cp', 'Altro', 'COPY'],
];
const TAGCLS = { sw: 'sw', nv: 'nv', in: 'in', amd: 'amd', cp: 'cp' };
const RATE_LABEL = { crf: 'Qualità costante', cqp: 'QP costante', vbr: 'Bitrate variabile (VBR)', cbr: 'Bitrate costante (CBR)', twopass: '2 passaggi', qvbr: 'QVBR (qualità + bitrate)' };
const CODEC_LABEL = { h264: 'H.264 / AVC', hevc: 'H.265 / HEVC', av1: 'AV1', vp9: 'VP9' };
const AUDIO_CODECS = [['copy', 'Copia'], ['aac', 'AAC'], ['libopus', 'Opus'], ['ac3', 'AC-3 (Dolby)'], ['eac3', 'E-AC-3 (DD+)'], ['flac', 'FLAC'], ['libmp3lame', 'MP3'], ['libvorbis', 'Vorbis'], ['pcm_s16le', 'PCM 16 bit'], ['pcm_s24le', 'PCM 24 bit']];
const LANGS = ['ita', 'eng', 'jpn', 'fre', 'ger', 'spa', 'por', 'rus', 'chi', 'kor', 'ara', 'hin', 'pol', 'dut', 'swe', 'und'];
const CONTAINERS = [['mkv', 'MKV (Matroska)'], ['mp4', 'MP4'], ['mov', 'MOV (QuickTime)'], ['webm', 'WebM'], ['ts', 'MPEG-TS']];

const NAV = [
  ['source', '◉', 'Sorgente'],
  ['video', '▣', 'Video'],
  ['filters', '◐', 'Filtri & Anteprima'],
  ['editor', '✂', 'Editor & Tagli'],
  ['audio', '♪', 'Audio'],
  ['subs', '✎', 'Sottotitoli'],
  ['output', '⇲', 'Output'],
  ['mux', '⧉', 'Multiplexer'],
  ['fusion', '⧓', 'Fusione versioni'],
  ['profiles', '★', 'Profili'],
  ['queue', '☰', 'Coda'],
  ['hardware', '⚙', 'Hardware'],
  ['updates', '⟳', 'Aggiornamenti'],
  ['settings', '⚒', 'Impostazioni'],
];

function defaultProject() {
  return {
    name: '', source: '', media: null, output: '', container: 'mkv',
    video: { encoder: 'ffmpeg_x265', codec: 'hevc', rate: 'crf', quality: 20, bitrate: 5000, max_bitrate: 0, target_size_mb: 0, size_min_kbps: 0, size_max_kbps: 0, preset: 'slow', tune: '', profile: '', level: '', bit_depth: 10, keyint: 0, bframes: -1, ref_frames: -1, lookahead: 0, aq: true, aq_strength: 1.0, hw_decode: true, multipass: 'qres', gpu: -1, hdr_passthrough: true, custom_args: '', chunks: 0, options: {} },
    filters: { crop: { enabled: false, left: 0, top: 0, right: 0, bottom: 0 }, resize: false, width: 1920, height: 0, resize_algo: 'lanczos', keep_aspect: true, deinterlace: 'off', denoise: 'off', denoise_strength: 3, sharpen: false, sharpen_amount: 0.5, deband: false, tonemap: false, tonemap_algo: 'hable', auto_crop: false, fps: 0, rotate: 0, flip_h: false, flip_v: false, burn_subtitle: -1, custom_vf: '', gpu_filters: true, vs_enabled: false, vs_script: '' },
    audio: [], subtitles: [], copy_chapters: true, copy_attachments: true, copy_cover: false, safe_mux: false, title: '', trim_start: 0, trim_end: 0, segments: [],
  };
}

// ─────────────────────────── stato ───────────────────────────

const S = {
  tab: 'source',
  project: defaultProject(),
  settings: null,
  tools: [],
  hw: null,
  hwLoading: false,
  templates: [],
  jobs: [], running: false, paused: false,
  plan: null,
  pv: { pos: 0.3, filtered: true, img: null, loading: false, err: '' },
  ed: { t: 0, img: null, loading: false, filtered: false, thumbs: [], thumbsFor: '', markIn: null, err: '' },
  optTab: 0, optSearch: '',
  vmaf: null,
  logs: {},
  logModal: null,
  info: null,
  busy: '',
};

// ─────────────────────────── utilità ───────────────────────────

const esc = (s) => String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
const fmtBytes = (b) => !b ? '—' : b > 1073741824 ? (b / 1073741824).toFixed(2) + ' GB' : (b / 1048576).toFixed(1) + ' MB';
const fmtDur = (s) => { if (!s || s < 0) return '00:00:00'; s = Math.round(s); return [Math.floor(s / 3600), Math.floor(s / 60) % 60, s % 60].map((x) => String(x).padStart(2, '0')).join(':'); };
const fmtTime = (s) => { s = Math.max(0, +s || 0); const ms = Math.round((s % 1) * 1000); return fmtDur(Math.floor(s)) + '.' + String(ms).padStart(3, '0'); };
const parseTime = (t) => { t = String(t).trim(); if (!t) return 0; if (/^\d+(\.\d+)?$/.test(t)) return +t; return t.split(':').reduce((a, p) => a * 60 + (parseFloat(p) || 0), 0); };
const baseName = (p) => String(p || '').split(/[\\/]/).pop();
const extOf = (p) => (baseName(p).split('.').pop() || '').toLowerCase();
const get = (o, path) => path.split('.').reduce((a, k) => (a == null ? a : a[k]), o);
const set = (o, path, v) => { const ks = path.split('.'); const last = ks.pop(); const t = ks.reduce((a, k) => a[k], o); t[last] = v; };
const opt = (v, label, cur) => `<option value="${esc(v)}" ${String(cur) === String(v) ? 'selected' : ''}>${esc(label)}</option>`;
const errMsg = (e) => (typeof e === 'string' ? e : e?.message || JSON.stringify(e));

function toast(msg, kind = '', ms = 0) {
  const d = document.createElement('div');
  d.className = 'toast ' + kind;
  d.textContent = msg;
  $('#toasts').appendChild(d);
  setTimeout(() => d.remove(), ms || (kind === 'err' ? 8000 : 4000));
}

function modal(html) {
  $('#modal').innerHTML = html;
  $('#modalBack').classList.add('show');
}
function closeModal() {
  $('#modalBack').classList.remove('show');
  S.logModal = null;
}
$('#modalBack').addEventListener('mousedown', (e) => { if (e.target.id === 'modalBack' && !autoQRunning) closeModal(); });
document.addEventListener('keydown', (e) => { if (e.key === 'Escape' && !autoQRunning) closeModal(); });

function askText(title, label, value = '') {
  return new Promise((res) => {
    modal(`<h2>${esc(title)}</h2><div class="field"><label>${esc(label)}</label><input id="askIn" value="${esc(value)}"></div>
      <div class="foot"><button class="btn ghost" id="askNo">Annulla</button><button class="btn neon" id="askOk">OK</button></div>`);
    const i = $('#askIn'); i.focus(); i.select();
    const done = (v) => { closeModal(); res(v); };
    $('#askOk').onclick = () => done(i.value.trim());
    $('#askNo').onclick = () => done(null);
    i.onkeydown = (e) => { if (e.key === 'Enter') done(i.value.trim()); };
  });
}

function confirmBox(title, text) {
  return new Promise((res) => {
    modal(`<h2>${esc(title)}</h2><p class="muted">${text}</p><div class="foot"><button class="btn ghost" id="cNo">Annulla</button><button class="btn neon" id="cOk">Conferma</button></div>`);
    $('#cOk').onclick = () => { closeModal(); res(true); };
    $('#cNo').onclick = () => { closeModal(); res(false); };
  });
}

// ─────────────────────────── disponibilità encoder ───────────────────────────

function toolFound(id) { return S.tools.find((t) => t.id === id)?.found; }
function encAvailable(id) {
  const e = ENC[id];
  if (e.need) return toolFound(e.need) ? 'y' : (S.tools.length ? 'n' : '');
  if (e.hw) {
    if (!S.hw) return '';
    return S.hw.encoders.some((x) => x.name.endsWith('_' + e.hw) && x.working) ? 'y' : 'n';
  }
  return '';
}

// ─────────────────────────── piano / riepilogo ───────────────────────────

let planTimer = null;
function schedulePlan() {
  clearTimeout(planTimer);
  planTimer = setTimeout(refreshPlan, 220);
}
// nome automatico: con un modello attivo il nome segue codec, risoluzione, HDR… finché non lo modifichi a mano
async function autoOutput() {
  const p = S.project;
  if (!S.settings?.output_template || !p?.source || p.mux) return;
  const fresh = S.autoOutSrc !== p.source;
  if (!fresh && p.output !== S.autoOut) return;
  try {
    const o = await invoke('default_output', { project: p });
    S.autoOut = o; S.autoOutSrc = p.source;
    if (o && o !== p.output) {
      p.output = o;
      const i = document.querySelector('[data-k="output"]');
      if (i && document.activeElement !== i) i.value = o;
    }
  } catch (_) {}
}

async function refreshPlan() {
  await autoOutput();
  try {
    S.plan = await invoke('plan', { project: S.project });
  } catch (e) {
    S.plan = { commands: [], labels: [], warnings: [errMsg(e)], bitrate: 0, width: 0, height: 0, duration: 0, frames: 0 };
  }
  renderSummary();
}

function estSizeMB() {
  const p = S.project, pl = S.plan;
  if (!pl || !pl.duration) return null;
  const v = p.video;
  let vk = null;
  if (v.encoder === 'copy') vk = (p.media?.video?.[0]?.bitrate || p.media?.bitrate || 0) / 1000;
  else if (v.target_size_mb > 0 || ['vbr', 'cbr', 'twopass', 'qvbr'].includes(v.rate)) vk = pl.bitrate;
  if (vk == null) return null;
  const ak = p.audio.filter((a) => a.enabled).reduce((s, a) => s + (a.codec === 'copy' ? ((p.media?.audio?.find((x) => x.index === a.stream_index)?.bitrate || 640000) / 1000) : a.bitrate), 0);
  return ((vk + ak) * pl.duration) / 8 / 1024 * 1.01;
}


// ── sottotitoli forzati ──
function subEvents(p, s) {
  const st = p.media?.subtitles?.find((x) => x.order === s.order);
  return st && st.events ? ` <span class="muted sub-ev" data-noi18n>· ${st.events}</span>` : '';
}

// ── modello del nome dei file ──
const NAME_TOKENS = [['{titolo}', 'titolo'], ['{anno}', 'anno'], ['{risoluzione}', 'risoluzione'], ['{codec}', 'codec'], ['{hdr}', 'HDR'], ['{audio}', 'lingue audio'], ['{encoder}', 'encoder'], ['{nome}', 'nome originale'], ['{suffisso}', 'suffisso'], ['{data}', 'data']];
const NAME_PRESETS = [['', 'Nome originale + suffisso'], ['{titolo} ({anno})', 'Titolo (Anno)'], ['{titolo} ({anno}) {risoluzione} {codec} {hdr} {audio}', 'Dettagliato'], ['{titolo} ({anno})/{titolo} ({anno})', 'Plex / Jellyfin (cartella per film)']];
function nameTemplateField(s) {
  const t = s.output_template || '';
  return `<div class="field name-tpl" style="grid-column:1/-1"><label>Nome del file finale</label>
    <div class="inline"><input id="setTpl" value="${esc(t)}" placeholder="vuoto = nome originale + suffisso" class="mono" data-noi18n></div>
    <div class="tpl-chips">${NAME_TOKENS.map(([k, l]) => `<button type="button" class="chip-btn" data-act="tplToken" data-v="${k}" title="${esc(l)}" data-noi18n>${k}</button>`).join('')}</div>
    <div class="tpl-presets"><span class="muted">Modelli pronti:</span> ${NAME_PRESETS.map(([v, l]) => `<button type="button" class="btn sm ghost" data-act="tplPreset" data-v="${esc(v)}">${l}</button>`).join('')}</div>
    <div class="tpl-preview" id="tplPreview"></div>
    <span class="hint">Titolo e anno vengono ricavati dal nome del file (“Wall.Street.1987.iTA.1080p” → Wall Street, 1987). Con / si creano sottocartelle. Il nome si aggiorna da solo quando cambi codec o risoluzione, finché non lo modifichi a mano.</span></div>`;
}
async function tplPreviewRefresh() {
  const el = $('#tplPreview'); if (!el) return;
  const tpl = $('#setTpl')?.value.trim() || '';
  const sample = S.project?.source ? S.project : null;
  if (!sample) { el.innerHTML = '<span class="muted">Apri un video per vedere l\'anteprima del nome.</span>'; return; }
  try {
    const o = await invoke('output_name_preview', { project: sample, template: tpl });
    el.innerHTML = `<span class="muted">Esempio con il video aperto:</span> <b class="mono" data-noi18n>${esc(o)}</b>`;
  } catch (e) { el.textContent = errMsg(e); }
}

// ── pagella di qualità ──
const Q_CLASS = { ottima: 'q-top', 'molto buona': 'q-good', buona: 'q-ok', discreta: 'q-warn', scarsa: 'q-bad' };
function fmtClock(s) { s = Math.max(0, Math.round(s)); return `${Math.floor(s / 3600)}:${String(Math.floor(s / 60) % 60).padStart(2, '0')}:${String(s % 60).padStart(2, '0')}`; }
function qualityBadge(j) {
  const q = j.quality;
  return `<button class="q-badge ${Q_CLASS[q.verdict] || ''}" data-act="jobQuality" data-id="${j.id}" title="Apri la pagella"><span>🎯 VMAF <b>${q.score.toFixed(1)}</b></span><span class="q-verd">${esc(q.verdict)}</span></button>`;
}
function qualityModalHtml(j) {
  const q = j.quality;
  const lo = Math.min(80, Math.floor(Math.min(...q.samples.map((x) => x.score)) - 2));
  const bars = q.samples.map((x) => {
    const h = Math.max(4, ((x.score - lo) / (100 - lo)) * 100);
    const c = x.score >= 95 ? 'q-top' : x.score >= 93 ? 'q-good' : x.score >= 90 ? 'q-ok' : x.score >= 85 ? 'q-warn' : 'q-bad';
    return `<div class="q-col"><div class="q-val">${x.score.toFixed(1)}</div><div class="q-bar-wrap"><div class="q-bar ${c}" style="height:${h}%"></div></div><div class="q-t" data-noi18n>${fmtClock(x.at)}</div></div>`;
  }).join('');
  return `<h2>🎯 Pagella di qualità · ${esc(j.name)}</h2>
    <div class="q-head"><div class="q-score ${Q_CLASS[q.verdict] || ''}">${q.score.toFixed(1)}<small>VMAF</small></div>
      <div><div class="q-verdict">Qualità ${esc(q.verdict)}</div><p class="muted" style="margin:4px 0 0">${esc(q.advice)}</p></div></div>
    <div class="q-chart">${bars}</div>
    <p class="hint">Punteggio VMAF in ${q.samples.length} punti del film (100 = identico all'originale). Tratto peggiore: <b>${q.worst.toFixed(1)}</b> a <span data-noi18n>${fmtClock(q.worst_at)}</span>. Scala: 95+ ottima · 93 molto buona · 90 buona · 85 discreta.</p>
    <div class="foot"><button class="btn ghost" data-act="jobLog" data-id="${j.id}">Apri il log</button><button class="btn neon" data-act="closeModal">Chiudi</button></div>`;
}

// ── grana pellicola (SVT-AV1) ──
const GRAIN_LEVELS = [['', 'Nessuna', 'la grana viene codificata così com\'è'], ['4', 'Leggera', 'film digitali, grana appena visibile'], ['8', 'Media', 'la maggior parte dei film su pellicola'], ['12', 'Forte', 'pellicola anni 60–80, Criterion e restauri'], ['18', 'Molto forte', '16 mm, pellicola molto granulosa']];
function grainField(v) {
  const cur = v.options?.['film-grain'] || '';
  const known = GRAIN_LEVELS.some(([k]) => k === cur);
  const lv = GRAIN_LEVELS.find(([k]) => k === cur);
  return `<div class="field grain-field" style="margin-top:14px"><label>🎞 Grana pellicola (film grain sintetico)</label>
    <div class="seg grain-seg">${GRAIN_LEVELS.map(([k, l]) => `<button class="${k === cur ? 'on' : ''}" data-act="setGrain" data-v="${k}">${l}</button>`).join('')}${known ? '' : `<button class="on" data-act="setGrain" data-v="${esc(cur)}">Personalizzata (${esc(cur)})</button>`}</div>
    <span class="hint">${lv ? esc(lv[2]) + ' · ' : ''}L'encoder toglie la grana, ne salva una “ricetta” e il lettore la ricrea: a parità di qualità il file è molto più piccolo. Da usare solo su film con grana visibile.</span></div>`;
}
// ── IA NVIDIA RTX (NVEncC) ──
function rtxCard(p) {
  const f = p.filters, v = p.video;
  const srcHdr = !!p.media?.video?.[0]?.hdr?.is_hdr;
  const vsr = f.resize && f.resize_algo === 'ngx-vsr';
  const thdr = v.options?.['vpp-ngx-truehdr'] === 'true';
  const sh = p.media?.video?.[0]?.height || 0;
  return `<div class="card rtx-card"><h3>IA NVIDIA RTX <span class="chip v">NVEncC</span></h3>
    <div class="rtx-grid">
      <div class="rtx-item ${vsr ? 'on' : ''}"><b>⬆ RTX Video Super Resolution</b>
        <p>Ingrandisce con l'intelligenza artificiale della scheda video: molto più nitido di un ridimensionamento normale. Ideale per portare un 1080p a 4K o un DVD a 1080p.</p>
        <div class="inline">${[[3840, '→ 4K'], [2560, '→ 1440p'], [1920, '→ 1080p']].map(([w, l]) => `<button class="btn sm ${vsr && f.width === w ? 'neon' : 'ghost'}" data-act="rtxUpscale" data-w="${w}">${l}</button>`).join('')}${vsr ? '<button class="btn sm ghost" data-act="rtxUpscale" data-w="0">Disattiva</button>' : ''}</div>
        ${vsr && sh && f.width && sh >= (f.width * 9 / 16) - 8 ? '<div class="hint warn-t">Il sorgente è già a questa risoluzione o più grande: l\'IA non aggiunge dettaglio.</div>' : ''}
      </div>
      <div class="rtx-item ${thdr ? 'on' : ''}"><b>☀ RTX Video HDR (SDR → HDR10)</b>
        <p>Trasforma un film SDR in HDR10 con l'IA: colori e luci più ampi sulle TV HDR. Il file esce a 10 bit, BT.2020 / PQ.</p>
        <div class="inline">${srcHdr ? '<span class="hint">Il sorgente è già HDR: non serve.</span>' : v.codec === 'h264' ? '<span class="hint">Scegli HEVC o AV1 come codec: H.264 non supporta l\'HDR.</span>' : `<button class="btn sm ${thdr ? 'neon' : 'ghost'}" data-act="rtxHdr" data-v="${thdr ? '' : 'true'}">${thdr ? '✔ Attivo — disattiva' : 'Attiva'}</button>`}</div>
        ${thdr && f.tonemap ? '<div class="hint warn-t">Il tone mapping HDR → SDR è attivo: disattivalo, altrimenti l\'effetto si annulla.</div>' : ''}
      </div>
    </div>
    <div class="hint" style="margin-top:8px">Richiedono una scheda RTX e driver recenti. I filtri girano sulla GPU: “Filtri su GPU” viene attivato da solo.</div>
  </div>`;
}

// ── temi grafici ──
// [id, nome, descrizione, sfondo, superficie, testo, accento, secondo, terzo]
const THEMES = [
  ['obsidian', 'Obsidian Neon', 'ciano e magenta su ossidiana', '#040509', '#0d1019', '#dfe6ff', '#00f0ff', '#ff2bd6', '#8b5cff'],
  ['synthwave', "Synthwave '84", 'tramonto al neon anni 80', '#0c0418', '#1b0b36', '#fbe4ff', '#ff6ec7', '#ffb000', '#9d4dff'],
  ['matrix', 'Matrix', 'codice verde fosforo', '#000703', '#041409', '#c9ffd9', '#00ff66', '#b6ff3b', '#12b85a'],
  ['gold', 'Steflix Gold', "l'oro del logo, da sala cinema", '#080604', '#15100a', '#f5ecd9', '#f0c766', '#ff8a3d', '#b8862b'],
  ['bloodmoon', 'Blood Moon', 'eclissi rossa, cremisi e brace', '#0a0305', '#19080c', '#ffe3e6', '#ff3b4f', '#ff9f43', '#a3203f'],
  ['abyss', 'Ocean Abyss', 'bioluminescenza degli abissi', '#01060d', '#061321', '#d8f6ff', '#2ee6c5', '#4d8dff', '#6a5cff'],
  ['arctic', 'Arctic', 'chiaro, ghiaccio e blu polare', '#e9eef5', '#ffffff', '#1a2233', '#0a7fd8', '#d6336c', '#6b4cff'],
];
function applyTheme(id) {
  if (!THEMES.some((t) => t[0] === id)) id = 'obsidian';
  if (id === 'obsidian') delete document.documentElement.dataset.theme;
  else document.documentElement.dataset.theme = id;
  try { localStorage.setItem('steflix.theme', id); } catch (_) {}
}
function themePickerHtml() {
  const cur = document.documentElement.dataset.theme || 'obsidian';
  return `<div class="theme-grid">${THEMES.map(([id, name, desc, b0, b1, tt, ta, tm, tv]) => `<button type="button" class="theme-card ${id === cur ? 'on' : ''}" data-act="setTheme" data-theme-id="${id}" style="--tb0:${b0};--tb1:${b1};--tt:${tt};--ta:${ta};--tm:${tm};--tv:${tv}"><div class="tc-prev"><i></i><i></i><i></i></div><span class="tc-check">✔</span><b data-noi18n>${esc(name)}</b><span>${esc(desc)}</span></button>`).join('')}</div>`;
}

// ── stime di tempo e dimensione ──
function fmtLen(secs) {
  if (!secs || secs <= 0) return '—';
  const m = Math.round(secs / 60);
  if (m < 1) return '< 1 min';
  if (m < 60) return m + ' min';
  return Math.floor(m / 60) + ' h ' + String(m % 60).padStart(2, '0') + ' min';
}
function estBasisHint(basis, n) {
  if (basis === 'storico') return n > 1 ? `da ${n} lavori simili` : 'da 1 lavoro simile';
  if (basis === 'di massima') return 'stima di massima';
  if (basis === 'esatta') return 'dal bitrate';
  return '';
}
function estSizeHtml(e, fallbackMB) {
  if (e && e.size_mb > 0) {
    const approx = e.size_basis !== 'esatta' ? '≈ ' : '';
    return `${approx}${fmtBytes(e.size_mb * 1048576)}<div class="est-sub">${estBasisHint(e.size_basis, e.samples)}</div>`;
  }
  if (fallbackMB) return fmtBytes(fallbackMB * 1048576);
  return '<span class="muted">dipende dalla qualità</span>';
}
function estTimeHtml(e) {
  if (!e || !(e.secs > 0)) return '—';
  return `≈ ${fmtLen(e.secs)}<div class="est-sub">${estBasisHint(e.time_basis, e.samples)}</div>`;
}
/// stime della coda: id → stima
const QEST = { map: {}, at: 0, busy: false };
async function queueEstimatesRefresh(force) {
  if (QEST.busy || (!force && Date.now() - QEST.at < 4000)) return;
  QEST.busy = true;
  try {
    const list = await invoke('queue_estimates');
    QEST.map = {}; list.forEach((x) => { QEST.map[x.id] = x.estimate; });
    QEST.at = Date.now();
    if (S.tab === 'queue') { const el = $('#queueEta'); if (el) el.innerHTML = queueEtaHtml(); S.jobs.forEach((j) => { const m = $('#je-' + j.id); if (m) m.innerHTML = jobEstHtml(j); }); }
  } catch (_) {} finally { QEST.busy = false; }
}
function jobEstHtml(j) {
  const e = QEST.map[j.id];
  if (!e || j.status !== 'waiting' && j.status !== 'paused') return '';
  const parts = [];
  if (e.secs > 0) parts.push('⏱ ≈ ' + fmtLen(e.secs));
  if (e.size_mb > 0) parts.push((e.size_basis === 'esatta' ? '' : '≈ ') + fmtBytes(e.size_mb * 1048576));
  return parts.length ? `<span class="est-job" title="${esc(estBasisHint(e.time_basis, e.samples))}">${parts.join(' · ')}</span>` : '';
}
/// tempo rimanente della coda: job in corso (ETA) + job in attesa (stime)
function queueEtaHtml() {
  const waiting = S.jobs.filter((j) => j.status === 'waiting' || j.status === 'paused');
  const run = S.jobs.find((j) => j.status === 'running');
  let secs = 0, unknown = 0;
  if (run) {
    const m = String(run.eta || '').match(/(\d+):(\d+):(\d+)/);
    if (m) secs += +m[1] * 3600 + +m[2] * 60 + +m[3];
    else { const e = QEST.map[run.id]; if (e && e.secs) secs += e.secs * (1 - (run.progress || 0) / 100); }
  }
  waiting.forEach((j) => { const e = QEST.map[j.id]; if (e && e.secs > 0) secs += e.secs; else unknown++; });
  if (!secs || (!run && !waiting.length)) return '';
  const end = new Date(Date.now() + secs * 1000);
  const hhmm = end.toLocaleTimeString(i18nLocale(), { hour: '2-digit', minute: '2-digit' });
  const day = end.toDateString() !== new Date().toDateString() ? (end.getDate() === new Date(Date.now() + 86400000).getDate() ? ' domani' : ' ' + end.toLocaleDateString(i18nLocale())) : '';
  return `<div class="queue-eta">⏱ Tempo rimanente stimato: <b>${fmtLen(secs)}</b> · fine verso le <b>${hhmm}${day}</b>${unknown ? ` <span class="muted">(${unknown} senza stima)</span>` : ''}${S.running ? '' : ' <span class="muted">· a coda avviata</span>'}</div>`;
}

function renderSummary() {
  const p = S.project, pl = S.plan || {};
  const v = p.video, e = ENC[v.encoder] || {};
  const est = estSizeMB();
  const src = p.media?.video?.[0];
  const cmds = (pl.commands || []).map((c, i) => `<div class="cmd"><span class="lbl">▸ ${esc(pl.labels?.[i] || 'Step ' + (i + 1))}</span>${esc(c)}</div>`).join('');
  $('#summary').innerHTML = `
    <div class="sum-h">Riepilogo</div>
    <div class="stat-grid">
      <div class="stat"><div class="l">Encoder</div><div class="n c">${esc(e.label || v.encoder)}</div></div>
      <div class="stat"><div class="l">Codec</div><div class="n">${esc((v.encoder === 'copy' ? 'copia' : (e.codec || v.codec)).toUpperCase())} ${v.encoder !== 'copy' && e.depth?.length ? v.bit_depth + 'bit' : ''}</div></div>
      <div class="stat"><div class="l">Risoluzione</div><div class="n">${p.source && pl.width && pl.height ? pl.width + '×' + pl.height : '—'}</div></div>
      <div class="stat"><div class="l">Durata</div><div class="n">${fmtDur(pl.duration)}</div></div>
      <div class="stat"><div class="l">${v.rate === 'crf' || v.rate === 'cqp' ? (e.qlabel || 'Qualità') : 'Bitrate'}</div><div class="n c">${v.encoder === 'copy' || !e.q ? '—' : v.rate === 'crf' || v.rate === 'cqp' ? v.quality : pl.bitrate + ' kbps'}</div></div>
      <div class="stat"><div class="l">Peso stimato</div><div class="n">${estSizeHtml(pl.estimate, est)}</div></div>
      <div class="stat"><div class="l">Tempo stimato</div><div class="n">${estTimeHtml(pl.estimate)}</div></div>
      <div class="stat"><div class="l">Sorgente</div><div class="n">${src ? src.width + '×' + src.height + ' ' + (src.hdr?.is_hdr ? src.hdr.format : 'SDR') : '—'}</div></div>
    </div>
    ${(pl.warnings || []).map((w) => `<div class="warn ${/non trovato|Nessun/i.test(w) ? 'err' : ''}">⚠ ${esc(w)}</div>`).join('')}
    <div class="sum-h" style="margin-top:14px">Righe di comando</div>
    ${cmds || '<div class="muted">Carica un sorgente per vedere i comandi.</div>'}
    ${cmds ? '<button class="btn sm ghost" data-act="copyCmds">⧉ Copia comandi</button>' : ''}
  `;
}

// ─────────────────────────── navigazione ───────────────────────────

function renderNav() {
  const waiting = S.jobs.filter((j) => j.status === 'waiting' || j.status === 'running' || j.status === 'paused').length;
  $('#nav').innerHTML = NAV.map(([id, ic, label]) => `<div class="nav-item ${S.tab === id ? 'active' : ''}" data-tab="${id}" role="button" tabindex="0" aria-label="${label}"><span class="ic">${ic}</span>${label}${id === 'queue' && waiting ? `<span class="badge">${waiting}</span>` : ''}${id === 'updates' && updCount() ? `<span class="badge upd">${updCount()}</span>` : ''}</div>`).join('');
  const ff = S.tools.find((t) => t.id === 'ffmpeg');
  const enc = S.hw ? S.hw.encoders.filter((e) => e.working).length : null;
  $('#sideFoot').innerHTML = `
    <div>ffmpeg: ${ff ? (ff.found ? '<span class="ok">● trovato</span>' : '<span class="ko">● mancante</span>') : '…'}</div>
    <div>Encoder GPU: ${enc == null ? '<span class="muted">non rilevati</span>' : `<span class="${enc ? 'ok' : 'ko'}">● ${enc} attivi</span>`}</div>
    <div class="side-ver"><span class="muted">v${esc(S.info?.version || '')}</span>
      <span class="lang-sw" data-noi18n title="Lingua · Language · Langue · Sprache · Idioma">${I18N_LANGS.map(([c, n, a]) => `<button class="${I18N.lang === c ? 'on' : ''}" data-act="setLang" data-l="${c}" title="${n}">${a}</button>`).join('')}</span></div>`;
}
$('#nav').addEventListener('click', (e) => {
  const it = e.target.closest('[data-tab]');
  if (!it) return;
  S.tab = it.dataset.tab;
  renderNav();
  renderPage();
});

function renderTop() {
  const p = S.project;
  $('#srcTitle').innerHTML = p.source ? `${esc(baseName(p.source))}<small>${esc(p.media ? fmtDur(p.media.duration) + ' · ' + fmtBytes(p.media.size) : '')}</small>` : 'Nessun sorgente <small>trascina un video nella finestra</small>';
  const sel = $('#tplSelect');
  const def = S.settings?.default_template || '';
  sel.innerHTML = '<option value="">★ Profilo…</option>'
    + `<optgroup label="I miei profili">${S.templates.map((t, i) => (t.builtin ? '' : `<option value="${i}">● ${esc(t.name)}${t.name === def ? '  ★' : ''}</option>`)).join('')}</optgroup>`
    + `<optgroup label="Profili predefiniti">${S.templates.map((t, i) => (t.builtin ? `<option value="${i}">${esc(t.name)}${t.name === def ? '  ★' : ''}</option>` : '')).join('')}</optgroup>`
    + '<option value="manage">⚙ Gestisci profili…</option>';
}

// ─────────────────────────── pagine ───────────────────────────

function renderPage() {
  const fn = { source: pgSource, video: pgVideo, filters: pgFilters, editor: pgEditor, audio: pgAudio, subs: pgSubs, output: pgOutput, queue: pgQueue, hardware: pgHardware, settings: pgSettings, profiles: pgProfiles, updates: pgUpdates, mux: pgMux, fusion: pgFusion }[S.tab];
  $('#page').innerHTML = fn();
  // le pagine che non riguardano il progetto di codifica a tutta larghezza, senza il riepilogo
  document.querySelector('.content')?.classList.toggle('wide', ['mux', 'updates', 'fusion'].includes(S.tab));
  if (S.tab === 'filters') drawCropGuide();
  if (S.tab === 'queue') { scrollLiveLog(); queueEstimatesRefresh(); }
  if (S.tab === 'settings') tplPreviewRefresh();
  if (S.tab === 'editor') edEnsure();
  if (S.tab === 'mux') muxPreviewSoon();
}

function field(label, inner, cls = '') { return `<div class="field ${cls}"><label>${label}</label>${inner}</div>`; }
function num(k, val, attrs = '') { return `<input type="number" data-k="${k}" data-t="num" value="${esc(val)}" ${attrs}>`; }
function txt(k, val, attrs = '') { return `<input type="text" data-k="${k}" data-t="str" value="${esc(val)}" ${attrs}>`; }
function chk(k, val, rer = false) { return `<input type="checkbox" data-k="${k}" data-t="bool" ${val ? 'checked' : ''} ${rer ? 'data-rr="1"' : ''}>`; }
function sel(k, val, options, rer = false, t = 'str') { return `<select data-k="${k}" data-t="${t}" ${rer ? 'data-rr="1"' : ''}>${options.map((o) => (Array.isArray(o) ? opt(o[0], o[1], val) : opt(o, o, val))).join('')}</select>`; }
function row(label, inner, hint = '') { return `<div class="field row"><label>${label}${hint ? `<div class="hint">${hint}</div>` : ''}</label>${inner}</div>`; }

function pgSource() {
  const p = S.project, m = p.media;
  if (!m) {
    return `<h1 class="ptitle">Sorgente <span class="acc">video</span></h1><p class="psub">Carica un file per analizzarlo (ffprobe): tracce, HDR, capitoli.</p>
      <div class="dropzone" data-act="open"><div class="big">⏏</div><h2>Trascina qui un video</h2><p>oppure clicca per sceglierlo · più file = modalità batch</p></div>
      <div class="inline" style="margin-top:12px"><button class="btn" data-act="openBluray">💿 Apri cartella Blu-ray (BDMV)</button></div>`;
  }
  const v = m.video[0];
  const hdr = v?.hdr || {};
  const chips = [
    v && `<span class="chip c">${esc((v.codec || '').toUpperCase())} ${esc(v.profile)}</span>`,
    v && `<span class="chip v">${v.width}×${v.height} · ${(+v.fps).toFixed(3)} fps</span>`,
    v && `<span class="chip v">${v.bit_depth} bit · ${esc(v.pix_fmt)}</span>`,
    hdr.is_hdr ? `<span class="chip m">${esc(hdr.format)}</span>` : '<span class="chip g">SDR</span>',
    hdr.dolby_vision ? '<span class="chip m">Dolby Vision</span>' : '',
    hdr.hdr10_plus ? '<span class="chip m">HDR10+</span>' : '',
    v && v.field_order && v.field_order !== 'progressive' && v.field_order !== 'unknown' ? `<span class="chip a">Interlacciato (${esc(v.field_order)})</span>` : '',
  ].filter(Boolean).join('');
  return `<h1 class="ptitle">Sorgente <span class="acc">analizzato</span></h1><p class="psub">${esc(m.path)}</p>
  <div class="card"><h3>Video</h3>${chips}
    <div class="kv" style="margin-top:10px">
      <div class="k">Contenitore</div><div class="v">${esc(m.format_long || m.format)}</div>
      <div class="k">Durata</div><div class="v">${fmtTime(m.duration)}</div>
      <div class="k">Dimensione</div><div class="v">${fmtBytes(m.size)} · ${Math.round(m.bitrate / 1000)} kbps totali</div>
      ${v ? `<div class="k">Frame</div><div class="v">${v.frames}</div>
      <div class="k">Aspetto</div><div class="v">SAR ${esc(v.sar || '1:1')} · DAR ${esc(v.dar || '—')}</div>
      <div class="k">Colore</div><div class="v">${esc([v.color_primaries, v.color_transfer, v.color_space, v.color_range].filter(Boolean).join(' / ') || '—')}</div>` : ''}
      ${hdr.master_display ? `<div class="k">Mastering</div><div class="v mono">${esc(hdr.master_display)}</div>` : ''}
      ${hdr.max_cll ? `<div class="k">MaxCLL/FALL</div><div class="v">${hdr.max_cll} / ${hdr.max_fall} nits</div>` : ''}
    </div>
  </div>
  <div class="card"><h3>Audio · ${m.audio.length} tracce</h3>
    ${m.audio.map((a) => `<div class="kv"><div class="k">#${a.order + 1} ${esc(a.language || 'und')}</div><div class="v">${esc(a.codec.toUpperCase())} ${esc(a.profile)} · ${a.channels}ch ${esc(a.layout)} · ${a.sample_rate} Hz ${a.bitrate ? '· ' + Math.round(a.bitrate / 1000) + ' kbps' : ''} ${a.default ? '<span class="chip c">default</span>' : ''} ${esc(a.title)}</div></div>`).join('') || '<span class="muted">nessuna</span>'}
  </div>
  <div class="card"><h3>Sottotitoli · ${m.subtitles.length} · Capitoli · ${m.chapters.length} · Allegati · ${m.attachments}</h3>
    ${m.subtitles.map((s) => `<div class="kv"><div class="k">#${s.order + 1} ${esc(s.language || 'und')}</div><div class="v">${esc(s.codec)} ${s.text ? '<span class="chip g">testo</span>' : '<span class="chip a">grafico</span>'} ${s.default ? '<span class="chip c">default</span>' : ''} ${s.forced ? '<span class="chip m">forced</span>' : ''} ${esc(s.title)}</div></div>`).join('') || '<span class="muted">nessun sottotitolo</span>'}
  </div>
  <div class="inline"><button class="btn" data-act="open">Apri un altro video</button><button class="btn" data-act="openBluray">💿 Apri Blu-ray</button><button class="btn ghost" data-act="reprobe">↻ Rianalizza</button></div>`;
}

function pgVideo() {
  const v = S.project.video;
  const e = ENC[v.encoder];
  const groups = GROUPS.map(([g, title, tag]) => {
    const items = Object.entries(ENC).filter(([, x]) => x.grp === g);
    return `<div class="grp-title">${title}</div><div class="enc-groups">${items.map(([id, x]) => {
      const av = encAvailable(id);
      return `<div class="enc ${v.encoder === id ? 'sel' : ''}" data-enc="${id}" role="button" tabindex="0" aria-pressed="${v.encoder === id}" aria-label="${esc(x.label)}"><span class="tag ${TAGCLS[g]}">${tag}</span><div class="t">${esc(x.label)}</div><div class="d">${esc(x.desc)}</div>${av ? `<span class="avail ${av}" title="${av === 'y' ? 'disponibile' : 'non disponibile'}"></span>` : ''}</div>`;
    }).join('')}</div>`;
  }).join('');
  const has = (o) => e.opts.includes(o);
  const quality = e.q && (v.rate === 'crf' || v.rate === 'cqp' || v.rate === 'qvbr');
  const bitrate = ['vbr', 'cbr', 'twopass', 'qvbr'].includes(v.rate) || (v.encoder.includes('amf') && v.rate === 'crf');
  const presetOpts = e.presets.map((x) => [x, x]);
  if (v.encoder !== 'copy' && e.presets.length && !e.presets.includes(v.preset)) presetOpts.unshift([v.preset, v.preset + ' (personalizzato)']);
  return `<h1 class="ptitle">Encoder <span class="acc">video</span></h1><p class="psub">Software, GPU NVIDIA / Intel / AMD, oppure copia. Il pallino verde indica che lo strumento è disponibile.</p>
  <div class="card"><h3>Scelta encoder</h3>${groups}</div>
  ${v.encoder === 'copy' ? '<div class="card"><h3>Copia</h3><p class="muted">Il video viene copiato senza ricodifica. Filtri e impostazioni di qualità non si applicano.</p></div>' : `
  <div class="card"><h3>Controllo qualità</h3>
    <div class="grid">
      ${e.codecs ? field('Codec', sel('video.codec', v.codec, e.codecs.map((c) => [c, CODEC_LABEL[c] || c]), true)) : ''}
      ${e.rates.length ? field('Modalità', sel('video.rate', v.rate, e.rates.map((r) => [r, RATE_LABEL[r]]), true)) : ''}
      ${e.presets.length ? field(e.presetLabel || 'Preset', sel('video.preset', v.preset, presetOpts)) : ''}
      ${e.tunes ? field('Tune', sel('video.tune', v.tune, e.tunes.map((t) => [t, e.tuneLabels?.[t] ?? (t || 'nessuno')]))) : ''}
      ${e.depth.length > 1 ? field('Profondità colore', sel('video.bit_depth', v.bit_depth, e.depth.map((d) => [d, d + ' bit']), true, 'int')) : ''}
      ${has('profile') && e.profiles ? field('Profilo', sel('video.profile', v.profile, e.profiles.map((p) => [p, e.profileLabels?.[p] ?? (p || 'auto')]))) : ''}
      ${has('level') ? field('Livello', txt('video.level', v.level, 'placeholder="auto"')) : ''}
    </div>
    ${quality ? `<div class="field" style="margin-top:14px"><label>${e.qlabel} · più basso = qualità migliore</label><div class="q-wrap"><input type="range" min="${e.q[0]}" max="${e.q[1]}" step="${e.q[2]}" data-k="video.quality" data-t="num" value="${v.quality}" data-live="qv"><div class="q-val" id="qv">${v.quality}</div><button class="btn sm neon-m" data-act="autoQ" title="Trova il valore giusto misurando la qualità su campioni del film">🎯 CRF automatico</button></div></div>` : ''}
    ${['svtav1', 'ffmpeg_svtav1'].includes(v.encoder) ? grainField(v) : ''}
    ${bitrate ? `<div class="grid" style="margin-top:12px">
      ${field('Bitrate video (kbps)', num('video.bitrate', v.bitrate, 'min="50" step="50"'))}
      ${field('Bitrate massimo (kbps)', num('video.max_bitrate', v.max_bitrate, 'min="0" step="100" placeholder="0 = auto"'))}
      ${field('Dimensione obiettivo (MB)', num('video.target_size_mb', v.target_size_mb, 'min="0" step="10"') + '<span class="hint">0 = disattivato · calcola il bitrate dalla durata</span>')}
      ${v.target_size_mb > 0 ? field('Bitrate minimo (kbps)', num('video.size_min_kbps', v.size_min_kbps || 0, 'min="0" step="100"') + '<span class="hint">film lunghi: non scende sotto (il file cresce)</span>') : ''}
      ${v.target_size_mb > 0 ? field('Bitrate massimo per la dimensione (kbps)', num('video.size_max_kbps', v.size_max_kbps || 0, 'min="0" step="100"') + '<span class="hint">film corti: non sale sopra (il file è più piccolo)</span>') : ''}
    </div>` : ''}
  </div>
  <div class="card"><h3>Opzioni avanzate</h3>
    <div class="grid">
      ${has('keyint') ? field('Intervallo keyframe (GOP)', num('video.keyint', v.keyint, 'min="0"') + '<span class="hint">0 = automatico</span>') : ''}
      ${has('bframes') ? field('B-frame', num('video.bframes', v.bframes, 'min="-1" max="16"') + '<span class="hint">-1 = automatico</span>') : ''}
      ${has('ref') ? field('Frame di riferimento', num('video.ref_frames', v.ref_frames, 'min="-1" max="16"') + '<span class="hint">-1 = automatico</span>') : ''}
      ${has('lookahead') ? field('Lookahead (frame)', num('video.lookahead', v.lookahead, 'min="0" max="250"') + '<span class="hint">0 = predefinito</span>') : ''}
      ${has('multipass') ? field('Multipass NVENC', sel('video.multipass', v.multipass, [['disabled', 'Disattivato'], ['qres', '2-pass ¼ risoluzione'], ['fullres', '2-pass piena risoluzione']])) : ''}
      ${has('gpu') ? field('GPU', num('video.gpu', v.gpu, 'min="-1" max="8"') + '<span class="hint">-1 = automatica</span>') : ''}
      ${has('aq') ? field('Forza AQ', num('video.aq_strength', v.aq_strength, 'min="0" max="3" step="0.1"')) : ''}
      ${v.encoder !== 'copy' ? field('Chunk in parallelo', num('video.chunks', v.chunks || 0, 'min="0" max="16"') + '<span class="hint">0 = disattivato · divide il film in pezzi codificati insieme (ideale per x265/SVT-AV1 su CPU), poi li unisce senza ricodifica</span>') : ''}
    </div>
    <div class="grid g2" style="margin-top:6px">
      ${has('aq') ? row('Adaptive Quantization', chk('video.aq', v.aq)) : ''}
      ${has('hwdec') ? row('Decodifica hardware', chk('video.hw_decode', v.hw_decode), 'ffmpeg -hwaccel / --avhw') : ''}
      ${row('Conserva HDR', chk('video.hdr_passthrough', v.hdr_passthrough), 'HDR10 · HDR10+ · Dolby Vision (NVEncC/QSV/VCE)')}
    </div>
    <div class="field" style="margin-top:10px"><label>Argomenti extra per l'encoder</label>${txt('video.custom_args', v.custom_args, 'placeholder="es. --vpp-ngx-truehdr  oppure  -x265-params no-sao=1" class="mono"')}</div>
  </div>
  ${optPanel()}`}`;
}

function optPanel() {
  const v = S.project.video;
  const fam = OPT_FAMILY[v.encoder];
  const schema = OPT_SCHEMA[fam];
  if (!schema) return '';
  const opts = v.options || {};
  const q = S.optSearch.trim().toLowerCase();
  const modCount = (g) => g.o.filter((o) => opts[o.k] !== undefined && opts[o.k] !== '').length;
  const total = Object.keys(opts).filter((k) => opts[k] !== '').length;
  const tab = Math.min(S.optTab, schema.length - 1);
  const list = q ? schema.flatMap((g) => g.o.filter((o) => (o.k + ' ' + o.l + ' ' + o.h).toLowerCase().includes(q))) : schema[tab].o;
  const ctrl = (o) => {
    const val = opts[o.k] ?? '';
    const a = `data-opt="${esc(o.k)}"`;
    if (o.t === 'b') {
      const items = o.nn ? [['', 'predefinito (no)'], ['true', 'Sì']] : [['', `predefinito (${o.d ? 'sì' : 'no'})`], ['true', 'Sì'], ['false', 'No']];
      return `<select ${a}>${items.map(([x, l]) => opt(x, l, val)).join('')}</select>`;
    }
    if (o.t === 'e') return `<select ${a}>${[['', `predefinito${o.d !== '' ? ' (' + o.d + ')' : ''}`], ...o.v.map((x) => [x, x])].map(([x, l]) => opt(x, l, val)).join('')}</select>`;
    if (o.t === 'i' || o.t === 'f') return `<input type="number" ${a} value="${esc(val)}" placeholder="${esc(o.d)}" ${o.min !== undefined ? `min="${o.min}"` : ''} ${o.max !== undefined ? `max="${o.max}"` : ''} step="${o.step || 1}">`;
    return `<input type="text" class="mono" ${a} value="${esc(val)}" placeholder="${esc(o.d || o.h || '')}">`;
  };
  return `<div class="card"><h3>Opzioni complete · ${esc(ENC[v.encoder].label)} ${total ? `<span class="chip m">${total} modificate</span>` : ''}<span class="right"><input id="optSearch" placeholder="Cerca opzione…" value="${esc(S.optSearch)}" style="width:180px;padding:5px 9px"><button class="btn sm ghost" data-act="optReset" ${total ? '' : 'disabled'}>↺ Ripristina tutto</button></span></h3>
    ${q ? '' : `<div class="seg" style="margin-bottom:12px;flex-wrap:wrap">${schema.map((g, i) => `<button class="${i === tab ? 'on' : ''}" data-act="optTab" data-i="${i}">${esc(g.g)}${modCount(g) ? ` · ${modCount(g)}` : ''}</button>`).join('')}</div>`}
    <div class="grid opt-grid">${list.map((o) => `<div class="field ${opts[o.k] !== undefined && opts[o.k] !== '' ? 'mod' : ''}" title="${esc(o.h)}"><label>${esc(o.l)} <span class="mono muted">--${esc(o.k)}</span></label>${ctrl(o)}${o.h ? `<span class="hint">${esc(o.h)}</span>` : ''}</div>`).join('') || '<div class="muted">Nessuna opzione trovata</div>'}</div>
  </div>`;
}

function pgFilters() {
  const p = S.project, f = p.filters, v = p.video;
  const rig = ['nvencc', 'qsvencc', 'vceencc'].includes(v.encoder);
  const src = p.media?.video?.[0];
  const pv = S.pv;
  const resizeAlgos = [['lanczos', 'Lanczos'], ['spline36', 'Spline36'], ['bicubic', 'Bicubico'], ['bilinear', 'Bilineare']];
  if (v.encoder === 'nvencc') resizeAlgos.push(['ngx-vsr', 'NVIDIA RTX Video Super Resolution (AI)'], ['nvvfx-superres', 'NVIDIA Maxine SuperRes (AI)']);
  const deint = [['off', 'Nessuno'], ['bwdif', 'BWDIF'], ['bwdif_double', 'BWDIF doppio frame rate'], ['yadif', 'YADIF'], ['yadif_double', 'YADIF doppio frame rate']];
  if (rig) deint.push(['nnedi', 'NNEDI (GPU)'], ['afs', 'AFS auto field shift (GPU)']);
  const subs = p.subtitles.filter((s) => !s.external_path);
  return `<h1 class="ptitle">Filtri <span class="acc">&amp; anteprima</span></h1>
  <p class="psub">${rig ? (f.gpu_filters ? 'I filtri verranno eseguiti sulla GPU (--vpp-*) da ' + ENC[v.encoder].label + '.' : 'Filtri CPU (ffmpeg) inviati in pipe all\'encoder GPU.') : 'Filtri ffmpeg (CPU). L\'anteprima mostra il risultato.'}${v.encoder === 'copy' ? ' <b style="color:var(--amber)">Con "Copia" i filtri non si applicano.</b>' : ''}</p>
  <div class="card"><h3>Anteprima <span class="right"><span class="seg"><button class="${pv.filtered ? '' : 'on'}" data-act="pvMode" data-v="0">Originale</button><button class="${pv.filtered ? 'on' : ''}" data-act="pvMode" data-v="1">Filtrato</button></span><button class="btn sm" data-act="pvRefresh">↻ Aggiorna</button></span></h3>
    <div class="preview-box" id="pvBox">${pv.img ? `<img id="pvImg" src="${pv.img}">` : `<div class="ph">${p.source ? 'Clicca “Aggiorna” per generare l\'anteprima' : 'Carica un sorgente'}</div>`}${pv.loading ? '<div class="spinner"></div>' : ''}</div>
    ${pv.err ? `<div class="warn err" style="margin-top:8px">${esc(pv.err)}</div>` : ''}
    <div class="q-wrap" style="margin-top:10px"><input type="range" min="0" max="1" step="0.001" value="${pv.pos}" id="pvPos"><span class="mono" id="pvTime">${fmtTime((p.media?.duration || 0) * pv.pos)}</span></div>
  </div>
  <div class="card"><h3>Ritaglio (crop) <span class="right"><button class="btn sm" data-act="autocrop" ${p.source ? '' : 'disabled'}>✂ Autocrop</button></span></h3>
    <div class="grid">
      ${row('Attivo', chk('filters.crop.enabled', f.crop.enabled))}
      ${row('Ritaglio automatico all\'apertura', chk('filters.auto_crop', f.auto_crop))}
      ${field('Sinistra', num('filters.crop.left', f.crop.left, 'min="0" step="2"'))}
      ${field('Sopra', num('filters.crop.top', f.crop.top, 'min="0" step="2"'))}
      ${field('Destra', num('filters.crop.right', f.crop.right, 'min="0" step="2"'))}
      ${field('Sotto', num('filters.crop.bottom', f.crop.bottom, 'min="0" step="2"'))}
    </div>
    ${src ? `<div class="hint muted" style="margin-top:6px">Risultato: ${src.width - (f.crop.enabled ? f.crop.left + f.crop.right : 0)}×${src.height - (f.crop.enabled ? f.crop.top + f.crop.bottom : 0)}</div>` : ''}
  </div>
  ${v.encoder === 'nvencc' ? rtxCard(p) : ''}
  <div class="card"><h3>Ridimensionamento</h3>
    <div class="grid">
      ${row('Attivo', chk('filters.resize', f.resize, true))}
      ${field('Larghezza', num('filters.width', f.width, 'min="0" step="2"'))}
      ${field('Altezza', num('filters.height', f.height, 'min="0" step="2"') + '<span class="hint">0 = calcolata</span>')}
      ${field('Algoritmo', sel('filters.resize_algo', f.resize_algo, resizeAlgos))}
      ${row('Mantieni proporzioni', chk('filters.keep_aspect', f.keep_aspect))}
    </div>
    <div class="inline" style="margin-top:10px">${[[3840, 'UHD 2160p'], [2560, '1440p'], [1920, '1080p'], [1280, '720p'], [854, '480p']].map(([w, l]) => `<button class="btn sm ghost" data-act="resizePreset" data-w="${w}">${l}</button>`).join('')}</div>
  </div>
  <div class="card"><h3>Pulizia &amp; qualità</h3>
    <div class="grid">
      ${field('Deinterlacciamento', sel('filters.deinterlace', f.deinterlace, deint))}
      ${field('Denoise', sel('filters.denoise', f.denoise, [['off', 'Nessuno'], ['hqdn3d', rig ? 'KNN (GPU)' : 'HQDN3D (veloce)'], ['nlmeans', 'NLMeans (qualità)']]))}
      ${field('Forza denoise', num('filters.denoise_strength', f.denoise_strength, 'min="0.5" max="10" step="0.5"'))}
      ${field('Nitidezza', num('filters.sharpen_amount', f.sharpen_amount, 'min="0" max="3" step="0.1"'))}
    </div>
    <div class="grid g3" style="margin-top:6px">
      ${row('Sharpen', chk('filters.sharpen', f.sharpen))}
      ${row('Deband', chk('filters.deband', f.deband))}
      ${rig ? row('Filtri su GPU', chk('filters.gpu_filters', f.gpu_filters, true), 'disattiva = filtri ffmpeg in pipe') : '<span></span>'}
    </div>
  </div>
  <div class="card"><h3>Colore &amp; geometria</h3>
    <div class="grid">
      ${row('Tonemapping HDR→SDR', chk('filters.tonemap', f.tonemap))}
      ${field('Algoritmo tonemap', sel('filters.tonemap_algo', f.tonemap_algo, [['pl_bt2390', 'libplacebo BT.2390 (consigliato, GPU rigaya)'], ['pl_spline', 'libplacebo Spline'], ['pl_st2094', 'libplacebo ST 2094-40 (HDR10+)'], ['hable', 'Hable'], ['mobius', 'Mobius'], ['reinhard', 'Reinhard'], ['bt2390', 'BT.2390']]))}
      ${field('Rotazione', sel('filters.rotate', f.rotate, [[0, '0°'], [90, '90°'], [180, '180°'], [270, '270°']], false, 'int'))}
      ${field('Frame rate', num('filters.fps', f.fps, 'min="0" step="0.001"') + '<span class="hint">0 = invariato</span>')}
      ${row('Specchia orizzontale', chk('filters.flip_h', f.flip_h))}
      ${row('Specchia verticale', chk('filters.flip_v', f.flip_v))}
    </div>
  </div>
  <div class="card"><h3>Sottotitoli impressi &amp; filtri personalizzati</h3>
    <div class="grid g2">
      ${field('Imprimi sottotitolo (burn-in)', sel('filters.burn_subtitle', f.burn_subtitle, [[-1, 'Nessuno'], ...subs.map((s) => [s.order, `#${s.order + 1} ${s.language} ${s.codec} ${s.title}`])], false, 'int'))}
      ${field('Filtri ffmpeg (-vf) aggiuntivi', txt('filters.custom_vf', f.custom_vf, 'class="mono" placeholder="es. eq=saturation=1.1,vibrance=0.2"'))}
    </div>
  </div>
  ${vsCard()}`;
}

// ─────────────────────────── profili ───────────────────────────

/// Se il progetto chiede il ritaglio automatico, rileva le bande nere (una volta sola per sorgente).
async function maybeAutoCrop(p, quiet) {
  if (!p?.filters?.auto_crop || !p.media || p.filters.crop.enabled) return false;
  try {
    if (!quiet) toast('Rilevo le bande nere…');
    const c = await invoke('autocrop', { project: p });
    Object.assign(p.filters.crop, c, { enabled: c.left + c.right + c.top + c.bottom > 0 });
    if (!quiet) toast(p.filters.crop.enabled ? `Bande nere tolte: ${c.left}/${c.top}/${c.right}/${c.bottom}` : 'Nessuna banda nera', 'ok');
    return true;
  } catch (e) {
    if (!quiet) toast('Ritaglio automatico non riuscito: ' + errMsg(e), 'err');
    return false;
  }
}

function findTpl(name) { return name ? S.templates.find((t) => t.name === name) : null; }

function tplChips(t) {
  const v = t.video || {}, e = ENC[v.encoder] || {}, f = t.filters || {};
  const rate = v.encoder === 'copy' || !e.q ? '' : (v.rate === 'crf' || v.rate === 'cqp') ? `${e.qlabel || 'Q'} ${v.quality}` : v.target_size_mb > 0 ? `${v.target_size_mb} MB` : `${v.bitrate} kbps${v.rate === 'twopass' ? ' · 2 pass' : ''}`;
  const c = [
    `<span class="chip c">${esc(e.label || v.encoder)}</span>`,
    v.encoder !== 'copy' ? `<span class="chip v">${esc((e.codec || v.codec || '').toUpperCase())}${e.depth?.length ? ' ' + v.bit_depth + 'bit' : ''}</span>` : '',
    rate ? `<span class="chip v">${esc(rate)}</span>` : '',
    v.preset ? `<span class="chip g">preset ${esc(v.preset)}</span>` : '',
    `<span class="chip g">${esc((t.container || '').toUpperCase())}</span>`,
    t.audio_codec ? `<span class="chip g">audio ${esc(t.audio_codec)}${t.audio_bitrate && t.audio_codec !== 'copy' ? ' ' + t.audio_bitrate + 'k' : ''}${t.audio_keep_lossy ? ' (copia se già buono)' : ''}</span>` : '',
    t.audio_languages ? `<span class="chip g">${esc(t.audio_languages)}${t.audio_one_per_language ? ' · 1 per lingua' : ''}</span>` : '',
    f.auto_crop ? '<span class="chip a">auto crop</span>' : '',
    v.target_size_mb > 0 && (v.size_min_kbps || v.size_max_kbps) ? `<span class="chip v">${v.size_min_kbps || '…'}–${v.size_max_kbps || '…'} kbps</span>` : '',
    f.resize ? `<span class="chip a">${f.width}${f.height ? '×' + f.height : 'px'}</span>` : '',
    f.tonemap ? `<span class="chip a">HDR→SDR${String(f.tonemap_algo || '').startsWith('pl_') ? ' libplacebo' : ''}</span>` : '',
    f.vs_enabled ? '<span class="chip m">VapourSynth</span>' : '',
    v.chunks > 1 ? `<span class="chip m">${v.chunks} chunk</span>` : '',
    Object.keys(v.options || {}).length ? `<span class="chip g">${Object.keys(v.options).length} opzioni avanzate</span>` : '',
  ];
  return c.filter(Boolean).join(' ');
}

function profRow(t) {
  const n = esc(t.name), s = S.settings || {};
  const badges = (t.name === s.default_template ? '<span class="chip m">★ predefinito</span> ' : '') + (t.name === s.batch_template ? '<span class="chip c">⧉ batch</span>' : '');
  return `<div class="prof-row">
    <div class="prof-main">
      <div class="prof-name">${t.builtin ? '' : '<span class="dot">●</span>'}${n} ${badges}</div>
      ${t.description ? `<div class="muted prof-desc">${esc(t.description)}</div>` : ''}
      <div class="prof-chips">${tplChips(t)}</div>
    </div>
    <div class="prof-acts">
      <button class="btn sm neon" data-act="profApply" data-name="${n}" title="Applica al progetto corrente">Applica</button>
      <button class="btn sm" data-act="profDefault" data-name="${n}" title="Usa per ogni nuovo video">★</button>
      <button class="btn sm ghost" data-act="profDup" data-name="${n}" title="Duplica">⧉</button>
      ${t.builtin ? '' : `<button class="btn sm ghost" data-act="profEdit" data-name="${n}" title="Rinomina / descrizione">✎</button>
      <button class="btn sm ghost" data-act="profUpdate" data-name="${n}" title="Sovrascrivi con le impostazioni correnti">⟳</button>`}
      <button class="btn sm ghost" data-act="profExport" data-name="${n}" title="Esporta in un file">⇩</button>
      ${t.builtin ? '' : `<button class="btn sm ghost danger" data-act="profDelete" data-name="${n}" title="Elimina">✕</button>`}
    </div>
  </div>`;
}

function pgProfiles() {
  const s = S.settings || {};
  const user = S.templates.filter((t) => !t.builtin), built = S.templates.filter((t) => t.builtin);
  const q = (S.profSearch || '').toLowerCase();
  const match = (t) => !q || (t.name + ' ' + (t.description || '') + ' ' + (ENC[t.video?.encoder]?.label || '')).toLowerCase().includes(q);
  const opts = (cur) => `<option value="">— nessuno (mantieni le impostazioni correnti) —</option>` + S.templates.map((t) => opt(t.name, (t.builtin ? '' : '● ') + t.name, cur)).join('');
  return `<h1 class="ptitle">Profili <span class="acc">di codifica</span></h1>
  <p class="psub">Un profilo salva encoder, qualità, opzioni avanzate, chunk, filtri (anche lo script VapourSynth), contenitore e regola audio. Non salva sorgente, ritaglio e tagli, che dipendono dal singolo video.</p>
  <div class="card"><h3>Automatismi</h3>
    <div class="grid g2">
      ${field('Profilo predefinito', `<select id="profDefault">${opts(s.default_template)}</select><span class="hint">applicato a ogni video che apri e all'avvio</span>`)}
      ${field('Profilo per il batch', `<select id="profBatch">${opts(s.batch_template)}</select><span class="hint">usato per i file aggiunti con ⧉ Batch</span>`)}
    </div>
  </div>
  <div class="card"><h3>I miei profili <span class="muted" style="font-weight:400">(${user.length})</span>
    <span class="right"><button class="btn sm neon" data-act="profNew">＋ Nuovo dalle impostazioni attuali</button> <button class="btn sm" data-act="profImport">⇧ Importa</button> <button class="btn sm ghost" data-act="profExportAll" ${user.length ? '' : 'disabled'}>⇩ Esporta tutti</button></span></h3>
    <input type="text" id="profSearch" class="prof-search" placeholder="Cerca profilo…" value="${esc(S.profSearch || '')}">
    ${user.filter(match).map(profRow).join('') || '<p class="muted">Nessun profilo personale. Imposta video, filtri e audio come ti servono e premi <b>＋ Nuovo dalle impostazioni attuali</b>, oppure duplica un profilo predefinito con ⧉.</p>'}
  </div>
  <div class="card"><h3>Profili predefiniti <span class="muted" style="font-weight:400">(${built.length} · non modificabili, ma puoi duplicarli)</span></h3>
    ${built.filter(match).map(profRow).join('')}
  </div>`;
}

async function reloadTemplates() {
  S.templates = await invoke('list_templates');
  renderTop();
  if (S.tab === 'profiles') renderPage();
}

/// Crea (old = null) o modifica un profilo: nome + descrizione
function profEditModal(old, name, desc) {
  return new Promise((res) => {
    modal(`<h2>${old ? 'Modifica profilo' : 'Nuovo profilo'}</h2>
      ${old ? '' : '<p class="muted" style="margin-top:0">Salva le impostazioni attuali (video, filtri, contenitore, audio) come profilo.</p>'}
      <div class="field"><label>Nome</label><input id="peName" value="${esc(name)}"></div>
      <div class="field"><label>Descrizione (facoltativa)</label><input id="peDesc" value="${esc(desc)}" placeholder="es. serie TV 1080p, film 4K HDR, archivio…"></div>
      <div class="field"><label>Lingue audio da tenere (in ordine, la prima diventa predefinita)</label><input id="peLangs" value="${esc(old ? (findTpl(old)?.audio_languages || '') : '')}" placeholder="es. ita,eng · vuoto = tutte"></div>
      <label class="inline" style="gap:8px"><input type="checkbox" id="peOne" ${old && findTpl(old)?.audio_one_per_language ? 'checked' : ''}> Una sola traccia per lingua (la migliore, commenti esclusi)</label>
      <label class="inline" style="gap:8px"><input type="checkbox" id="peKeep" ${old && findTpl(old)?.audio_keep_lossy ? 'checked' : ''}> Copia senza ricodificare l'audio già AC3/E-AC3 entro il bitrate del profilo</label>
      <label class="inline" style="gap:8px;margin-top:6px"><input type="checkbox" id="peDef"> Rendi predefinito per i nuovi video</label>
      <div class="foot"><button class="btn ghost" id="peNo">Annulla</button><button class="btn neon" id="peOk">Salva</button></div>`);
    const i = $('#peName'); i.focus(); i.select();
    $('#peDef').checked = !!old && S.settings.default_template === old;
    $('#peNo').onclick = () => { closeModal(); res(false); };
    const ok = async () => {
      const nn = $('#peName').value.trim(), dd = $('#peDesc').value.trim(), mkDef = $('#peDef').checked;
      const al = $('#peLangs').value.trim(), a1 = $('#peOne').checked, ak = $('#peKeep').checked;
      if (!nn) { toast('Scrivi un nome', 'err'); return; }
      try {
        let t;
        if (old) { t = { ...findTpl(old), name: nn, description: dd }; }
        else { t = await invoke('template_from_project', { name: nn, project: S.project }); t.name = nn; t.description = dd; }
        t.audio_languages = al; t.audio_one_per_language = a1; t.audio_keep_lossy = ak;
        await invoke('put_template', { template: t, oldName: old });
        let ch = false;
        if (old && old !== nn) {
          if (S.settings.default_template === old) { S.settings.default_template = nn; ch = true; }
          if (S.settings.batch_template === old) { S.settings.batch_template = nn; ch = true; }
        }
        if (mkDef && S.settings.default_template !== nn) { S.settings.default_template = nn; ch = true; }
        if (!mkDef && old && S.settings.default_template === nn) { S.settings.default_template = ''; ch = true; }
        if (ch) await invoke('save_settings', { settings: S.settings });
        closeModal();
        await reloadTemplates();
        toast(old ? 'Profilo aggiornato' : 'Profilo creato: ' + nn, 'ok');
        res(true);
      } catch (e) { toast(errMsg(e), 'err'); }
    };
    $('#peOk').onclick = ok;
    $('#peName').onkeydown = (e) => { if (e.key === 'Enter') ok(); };
  });
}

const VS_PRESETS = [
  ['qtgmc', 'QTGMC (deinterlacciamento di qualità)', "clip = haf.QTGMC(clip, Preset='Slower', TFF=True, FPSDivisor=2)"],
  ['qtgmc2', 'QTGMC doppio frame rate (50/60p)', "clip = haf.QTGMC(clip, Preset='Slower', TFF=True)"],
  ['ivtc', 'IVTC telecine → 23.976 (VIVTC)', 'clip = core.vivtc.VFM(clip, order=1)\nclip = core.vivtc.VDecimate(clip)'],
  ['knlm', 'KNLMeansCL denoise (GPU)', "clip = core.resize.Bicubic(clip, format=vs.YUV420P16)\nclip = core.knlm.KNLMeansCL(clip, d=1, a=2, h=1.2, channels='Y')"],
  ['bm3d', 'BM3D denoise (CUDA)', 'clip = core.resize.Bicubic(clip, format=vs.YUV444PS)\nclip = core.bm3dcuda.BM3Dv2(clip, sigma=3, radius=1)'],
  ['dft', 'DFTTest denoise', 'clip = core.dfttest.DFTTest(clip, sigma=2.0)'],
  ['deband', 'Deband f3kdb', 'clip = core.neo_f3kdb.Deband(clip, range=15, y=48, cb=32, cr=32, grainy=16, grainc=16, output_depth=16)'],
  ['cas', 'Sharpen CAS', 'clip = core.cas.CAS(clip, sharpness=0.5)'],
];
function vsCard() {
  const f = S.project.filters;
  const has = toolFound('vspipe');
  return `<div class="card"><h3>VapourSynth <span class="right">${has ? '<span class="chip g">vspipe trovato</span>' : '<span class="chip a">non trovato: tools\\VapourSynth</span>'}</span></h3>
    <p class="muted" style="margin-top:0">Sostituisce i filtri ffmpeg con uno script VapourSynth (come in StaxRip). La variabile <span class="mono">clip</span> contiene il video già caricato e tagliato; crop, ridimensionamento e rotazione impostati sopra vengono applicati dopo il tuo script. Disponibili <span class="mono">core</span>, <span class="mono">vs</span>, <span class="mono">haf</span> (havsfunc), <span class="mono">mvf</span> (mvsfunc).</p>
    <div class="grid g2">
      ${row('Usa VapourSynth', chk('filters.vs_enabled', f.vs_enabled, true))}
      ${field('Aggiungi preset', `<div class="inline"><select id="vsPreset"><option value="">— scegli —</option>${VS_PRESETS.map(([k, l]) => `<option value="${k}">${esc(l)}</option>`).join('')}</select><button class="btn" data-act="vsAdd">＋ Aggiungi</button><button class="btn ghost" data-act="vsView">Vedi script completo</button></div>`)}
    </div>
    <textarea data-k="filters.vs_script" data-t="str" class="mono vs-ed" spellcheck="false" rows="9" ${f.vs_enabled ? '' : 'disabled'}>${esc(f.vs_script || '')}</textarea>
  </div>`;
}

function drawCropGuide() {
  const img = $('#pvImg'), f = S.project.filters, src = S.project.media?.video?.[0];
  $$('.crop-guide').forEach((x) => x.remove());
  if (!img || !src || !f.crop.enabled || S.pv.filtered) return;
  const place = () => {
    const box = $('#pvBox');
    if (!box || !img.naturalWidth) return;
    const r = img.getBoundingClientRect(), b = box.getBoundingClientRect();
    const sx = r.width / src.width, sy = r.height / src.height;
    const g = document.createElement('div');
    g.className = 'crop-guide';
    g.style.left = (r.left - b.left + f.crop.left * sx) + 'px';
    g.style.top = (r.top - b.top + f.crop.top * sy) + 'px';
    g.style.width = (r.width - (f.crop.left + f.crop.right) * sx) + 'px';
    g.style.height = (r.height - (f.crop.top + f.crop.bottom) * sy) + 'px';
    box.appendChild(g);
  };
  if (img.complete) place(); else img.onload = place;
}

function pgAudio() {
  const p = S.project;
  const rows = p.audio.map((a, i) => `<tr class="${a.enabled ? '' : 'off'}">
    <td>${chk(`audio.${i}.enabled`, a.enabled, true)}</td>
    <td class="info-cell">${a.external_path ? `<b>Esterno</b><br>${esc(baseName(a.external_path))}` : `<b>${esc(a.info.split(' ').slice(0, 2).join(' '))}</b><br>${esc(a.info.split(' ').slice(2).join(' '))}`}</td>
    <td>${sel(`audio.${i}.codec`, a.codec, AUDIO_CODECS, true)}</td>
    <td>${a.codec === 'copy' || a.codec.startsWith('pcm') || a.codec === 'flac' ? '<span class="muted">—</span>' : num(`audio.${i}.bitrate`, a.bitrate, 'min="32" step="16" style="width:80px"')}</td>
    <td>${a.codec === 'copy' ? '<span class="muted">—</span>' : sel(`audio.${i}.channels`, a.channels, [[0, 'orig.'], [1, 'mono'], [2, 'stereo'], [6, '5.1'], [8, '7.1']], false, 'int')}</td>
    <td>${a.codec === 'copy' ? '<span class="muted">—</span>' : sel(`audio.${i}.sample_rate`, a.sample_rate, [[0, 'orig.'], [44100, '44.1k'], [48000, '48k'], [96000, '96k']], false, 'int')}</td>
    <td><div class="inline" style="gap:4px"><input list="langs" data-k="audio.${i}.language" data-t="str" value="${esc(a.language)}" style="width:62px">${aiAudio() && !a.external_path && p.source ? `<button class="btn sm ghost" data-act="aiLang" data-i="${i}" title="Ascolta 40 secondi della traccia con l'IA locale e ne riconosce la lingua" ${S.aiLangBusy != null ? 'disabled' : ''}>${S.aiLangBusy === i ? '⏳' : '🎧'}</button>` : ''}</div></td>
    <td>${txt(`audio.${i}.title`, a.title)}</td>
    <td>${num(`audio.${i}.delay_ms`, a.delay_ms, 'step="10" style="width:72px"')}</td>
    <td>${chk(`audio.${i}.normalize`, a.normalize)}</td>
    <td>${chk(`audio.${i}.default`, a.default)}</td>
    <td>${a.external_path ? `<button class="btn sm danger" data-act="rmAudio" data-i="${i}">✕</button>` : ''}</td>
  </tr>`).join('');
  return `<h1 class="ptitle">Tracce <span class="acc">audio</span></h1><p class="psub">Copia, ricodifica, downmix, normalizzazione EBU R128, ritardo, lingua e titolo per ogni traccia.</p>
  <datalist id="langs">${LANGS.map((l) => `<option value="${l}">`).join('')}</datalist>
  <div class="card"><h3>Tracce <span class="right"><button class="btn sm" data-act="addAudio">＋ File audio esterno</button>
    <select id="allAudio" class="btn sm"><option value="">Applica a tutte…</option>${AUDIO_CODECS.map(([c, l]) => `<option value="${c}">${l}</option>`).join('')}</select></span></h3>
    ${p.audio.length ? `<table class="t"><thead><tr><th></th><th>Traccia</th><th>Codec</th><th>kbps</th><th>Canali</th><th>Hz</th><th>Lingua</th><th>Titolo</th><th>Ritardo ms</th><th>Norm.</th><th>Default</th><th></th></tr></thead><tbody>${rows}</tbody></table>` : '<div class="empty">Nessuna traccia audio</div>'}
  </div>`;
}

function pgSubs() {
  const p = S.project;
  const rows = p.subtitles.map((s, i) => `<tr class="${s.enabled ? '' : 'off'}">
    <td>${chk(`subtitles.${i}.enabled`, s.enabled, true)}</td>
    <td class="info-cell">${s.external_path ? `<b>Esterno</b><br>${esc(baseName(s.external_path))}` : `<b>#${s.order + 1}</b> ${esc(s.codec)} ${s.text ? '<span class="chip g">testo</span>' : '<span class="chip a">grafico</span>'}${subEvents(p, s)}${(s.info || '').includes('forzati') ? ' <span class="chip v" title="Riconosciuti in automatico: compaiono solo nei tratti in lingua straniera">forzati</span>' : ''}`}</td>
    <td><input list="langs" data-k="subtitles.${i}.language" data-t="str" value="${esc(s.language)}" style="width:62px"></td>
    <td>${txt(`subtitles.${i}.title`, s.title)}</td>
    <td>${chk(`subtitles.${i}.default`, s.default)}</td>
    <td>${chk(`subtitles.${i}.forced`, s.forced)}</td>
    <td>${s.external_path ? `<button class="btn sm danger" data-act="rmSub" data-i="${i}">✕</button>` : ''}</td>
  </tr>`).join('');
  return `<h1 class="ptitle">Sotto<span class="acc">titoli</span></h1><p class="psub">Mantieni, aggiungi file esterni (SRT/ASS/SUP), imposta default/forced. In MP4 i testuali vengono convertiti in mov_text. Per imprimerli nel video vai su Filtri.</p>
  <datalist id="langs">${LANGS.map((l) => `<option value="${l}">`).join('')}</datalist>
  <div class="card"><h3>Tracce <span class="right"><button class="btn sm" data-act="forcedScan" ${p.source && p.subtitles.some((x) => !x.external_path) ? '' : 'disabled'} title="Conta i sottotitoli di ogni traccia e riconosce quelle forzate (legge tutto il file)">${S.forcedBusy ? '⏳ Analisi in corso…' : '🔍 Cerca sottotitoli forzati'}</button> <button class="btn sm" data-act="addSub">＋ File sottotitoli</button></span></h3>
    ${p.subtitles.length ? `<table class="t"><thead><tr><th></th><th>Traccia</th><th>Lingua</th><th>Titolo</th><th>Default</th><th>Forced</th><th></th></tr></thead><tbody>${rows}</tbody></table>` : '<div class="empty">Nessun sottotitolo</div>'}
  </div>`;
}

function pgOutput() {
  const p = S.project;
  return `<h1 class="ptitle">Output <span class="acc">&amp; contenitore</span></h1><p class="psub">Destinazione, formato, metadati, capitoli e taglio.</p>
  <div class="card"><h3>File di destinazione</h3>
    <div class="field"><label>Percorso</label><div class="inline">${txt('output', p.output, 'class="mono"')}<button class="btn" data-act="pickOutput">Sfoglia…</button><button class="btn ghost" data-act="resetOutput" title="Ripristina nome predefinito">↺</button></div></div>
    <div class="grid" style="margin-top:12px">
      ${field('Contenitore', sel('container', p.container, CONTAINERS, true))}
      ${field('Titolo', txt('title', p.title, 'placeholder="dal sorgente"'))}
      ${row('Copia capitoli', chk('copy_chapters', p.copy_chapters))}
      ${row('Copia allegati (font MKV)', chk('copy_attachments', p.copy_attachments))}
      ${row('Copia la copertina (poster)', chk('copy_cover', p.copy_cover))}
    </div>
  </div>
  <div class="card"><h3>Taglio (trim)</h3>
    <div class="grid">
      ${field('Inizio', `<input type="text" class="mono" data-k="trim_start" data-t="time" value="${fmtTime(p.trim_start)}">`)}
      ${field('Fine', `<input type="text" class="mono" data-k="trim_end" data-t="time" value="${fmtTime(p.trim_end)}">` + '<span class="hint">00:00:00.000 = fino alla fine</span>')}
    </div>
  </div>
  <div class="card"><h3>Calcolatore bitrate</h3>
    <p class="muted" style="margin-top:0">Imposta una dimensione obiettivo: il bitrate video viene calcolato togliendo l'audio. Attiva automaticamente la modalità 2 passaggi/VBR.</p>
    <div class="inline">${[[700, 'CD 700MB'], [1400, '1,4 GB'], [4480, 'DVD 4,7GB'], [8100, 'DVD DL'], [23500, 'BD 25GB']].map(([mb, l]) => `<button class="btn sm ghost" data-act="sizePreset" data-mb="${mb}">${l}</button>`).join('')}<button class="btn sm ghost" data-act="sizePreset" data-mb="0">Disattiva</button></div>
  </div>`;
}

function jobCard(j) {
  const pct = (j.progress || 0).toFixed(1);
  const an = j.anomalies || [];
  const st = { waiting: 'In attesa', running: 'In corso', paused: 'In pausa', done: an.length ? 'Completato con anomalie' : 'Completato', failed: 'Errore', cancelled: 'Annullato' }[j.status];
  const stCls = j.status === 'done' && an.length ? 'done warn' : j.status;
  return `<div class="job ${j.status === 'running' ? 'running' : ''} ${an.length ? 'has-anom' : ''}" id="job-${j.id}">
    <div><div class="name"><span class="st ${stCls}">${st}</span>${esc(j.name)}</div>
      <div class="meta" id="jm-${j.id}">${j.project.mux ? `⧉ Multiplexer · ${j.project.mux.sources.length} file` : esc(ENC[j.project.video.encoder]?.label || j.project.video.encoder)} · ${esc(j.project.container.toUpperCase())} ${j.status === 'done' ? '' : '· ' + esc(baseName(j.project.output))}
      ${j.status === 'running' || j.status === 'paused' ? ` · <b>${pct}%</b> · step ${j.step_index + 1}/${j.step_count} ${esc(j.step)} · ${j.fps ? j.fps.toFixed(1) + ' fps · ' : ''}ETA ${esc(j.eta)} · trascorso ${esc(j.elapsed)}` : ''}
      ${j.status === 'done' ? ` · ${fmtBytes(j.output_size)}` : ''} <span id="je-${j.id}">${jobEstHtml(j)}</span></div>
      ${j.status === 'done' ? `<div class="out-path" data-noi18n title="${esc(j.project.output)}">💾 ${esc(j.project.output)}</div>` : ''}
      ${j.quality ? qualityBadge(j) : ''}</div>
    <div class="acts">
      <button class="btn sm ghost" data-act="jobUp" data-id="${j.id}" title="Su">▲</button>
      <button class="btn sm ghost" data-act="jobDown" data-id="${j.id}" title="Giù">▼</button>
      <button class="btn sm ghost" data-act="jobLog" data-id="${j.id}">Log</button>
      <button class="btn sm ghost" data-act="jobCmds" data-id="${j.id}">Comandi</button>
      ${j.status !== 'running' && j.status !== 'paused' ? `<button class="btn sm ghost" data-act="jobEdit" data-id="${j.id}">Modifica</button>` : ''}
      ${['done', 'failed', 'cancelled'].includes(j.status) ? `<button class="btn sm ghost" data-act="jobReset" data-id="${j.id}" title="Rimetti in coda per rifarlo">↻</button>` : ''}
      ${j.status === 'done' ? `<button class="btn sm" data-act="jobOpen" data-id="${j.id}" title="Apre la cartella con il file selezionato">📁 Cartella</button>` : ''}
      ${j.status !== 'running' && j.status !== 'paused' ? `<button class="btn sm ghost" data-act="jobRemove" data-id="${j.id}" title="Toglie il lavoro dalla lista della coda. Il file su disco NON viene cancellato.">Togli dalla lista</button>` : ''}
    </div>
    <div class="bar"><i id="jb-${j.id}" style="width:${pct}%"></i></div>
    ${j.error ? `<div class="err">${esc(j.error)}${j.status === 'failed' && aiLlm() ? ` <button class="btn sm" data-act="aiExplain" data-id="${j.id}" title="Chiede all'IA locale cosa è andato storto e cosa cambiare">🤖 Spiega con IA</button>` : ''}</div>` : ''}
    ${an.length ? `<div class="anom"><div class="anom-h">⚠ ${an.length === 1 ? '1 anomalia' : an.length + ' anomalie'}${j.status === 'running' || j.status === 'paused' ? ' finora' : ''} <button class="btn sm ghost" data-act="jobAnom" data-id="${j.id}">Dettagli</button></div>
      <ul>${an.slice(0, 3).map((x) => `<li>${esc(x)}</li>`).join('')}${an.length > 3 ? `<li class="muted">… e altre ${an.length - 3}</li>` : ''}</ul></div>` : ''}
  </div>`;
}

function anomModalHtml(j) {
  return `<h2>⚠ Anomalie · ${esc(j.name)}</h2>
    <p class="muted" style="margin-top:0">Il lavoro ${j.status === 'done' ? 'è terminato' : j.status === 'failed' ? 'non è terminato' : 'è in corso'}, ma qualcosa non è andato come previsto. Il dettaglio completo è nel Log.</p>
    <ul class="anom-list">${(j.anomalies || []).map((x) => `<li>${esc(x)}</li>`).join('')}</ul>
    <div class="foot"><button class="btn ghost" data-act="jobLog" data-id="${j.id}">Apri il log</button><button class="btn neon" data-act="closeModal">Chiudi</button></div>`;
}

/// Riepilogo a fine coda: cosa è andato bene, cosa ha anomalie, cosa è fallito
function queueSummary(ids) {
  const js = S.jobs.filter((j) => ids.has(j.id) && ['done', 'failed', 'cancelled'].includes(j.status));
  if (!js.length) return;
  const ok = js.filter((j) => j.status === 'done' && !(j.anomalies || []).length);
  const warn = js.filter((j) => j.status === 'done' && (j.anomalies || []).length);
  const bad = js.filter((j) => j.status === 'failed');
  if (!warn.length && !bad.length) { toast(`✔ Coda completata: ${ok.length} ${ok.length === 1 ? 'file' : 'file'} senza anomalie`, 'ok'); return; }
  const item = (j, cls) => `<div class="sum-job ${cls}"><b>${esc(j.name)}</b>
    ${j.status === 'failed' ? `<div class="err">${esc((j.error || '').split('\n')[0])}</div>` : ''}
    ${(j.anomalies || []).length ? `<ul>${j.anomalies.map((x) => `<li>${esc(x)}</li>`).join('')}</ul>` : ''}
    <div class="inline"><button class="btn sm ghost" data-act="jobLog" data-id="${j.id}">Log</button>${j.status === 'failed' && aiLlm() ? `<button class="btn sm" data-act="aiExplain" data-id="${j.id}">🤖 Spiega con IA</button>` : ''}</div></div>`;
  modal(`<h2>Coda terminata — controlla i risultati</h2>
    <div class="sum-counts"><span class="chip g">✔ ${ok.length} senza anomalie</span><span class="chip a">⚠ ${warn.length} con anomalie</span><span class="chip r">✕ ${bad.length} non riusciti</span></div>
    ${bad.map((j) => item(j, 'bad')).join('')}${warn.map((j) => item(j, 'warn')).join('')}
    <div class="foot"><button class="btn neon" data-act="closeModal">Chiudi</button></div>`);
}

function pgQueue() {
  const run = S.jobs.find((j) => j.status === 'running' || j.status === 'paused');
  return `<h1 class="ptitle">Coda <span class="acc">job</span></h1><p class="psub">I job vengono eseguiti in ordine. La coda viene salvata e ripristinata alla riapertura.</p>
  <div class="card"><h3>Controlli</h3>
    <div class="inline" style="flex-wrap:wrap">
      <button class="btn neon-m" data-act="startQueue" ${S.running ? 'disabled' : ''}>▶ Avvia coda</button>
      <button class="btn" data-act="pauseQueue" ${S.running ? '' : 'disabled'}>${S.paused ? '⏵ Riprendi' : '⏸ Pausa'}</button>
      <button class="btn danger" data-act="stopQueue" ${S.running ? '' : 'disabled'}>■ Interrompi</button>
      <button class="btn ghost" data-act="stopAfter" ${S.running ? '' : 'disabled'}>⏭ Ferma dopo il job corrente</button>
      <button class="btn ghost" data-act="clearDone">🧹 Rimuovi completati</button>
      <span style="flex:1"></span>
      ${row('Spegni il PC a fine coda', `<input type="checkbox" id="shutdownChk" ${S.settings?.shutdown_after_queue ? 'checked' : ''}>`)}
    </div>
    <div id="queueEta">${queueEtaHtml()}</div>
  </div>
  ${S.jobs.length ? S.jobs.map(jobCard).join('') : '<div class="empty">La coda è vuota. Prepara un progetto e premi “Aggiungi alla coda”.</div>'}
  ${run ? `<div class="card"><h3>Output in tempo reale · ${esc(run.name)}</h3><div class="live-log" id="liveLog">${esc((S.logs[run.id] || []).join('\n'))}</div></div>` : ''}`;
}

function scrollLiveLog() { const l = $('#liveLog'); if (l) l.scrollTop = l.scrollHeight; }

function pgHardware() {
  const h = S.hw;
  const cards = h ? h.encoders.map((e) => `<div class="hw ${e.working ? 'ok' : e.listed ? 'bad' : 'na'}" title="${esc(e.error)}"><div class="n">${esc(e.name)}</div><div class="s">${e.working ? '● funzionante' : e.listed ? '● presente ma non utilizzabile' : 'non compilato in ffmpeg'}</div></div>`).join('') : '';
  return `<h1 class="ptitle">Accelerazione <span class="acc">hardware</span></h1><p class="psub">Rilevamento reale: ogni encoder GPU viene provato con una breve codifica di test.</p>
  <div class="card"><h3>Rilevamento <span class="right"><button class="btn sm neon" data-act="detectHw" ${S.hwLoading ? 'disabled' : ''}>${S.hwLoading ? 'Rilevamento…' : '⟳ Rileva hardware'}</button></span></h3>
    ${S.hwLoading ? '<div class="spinner"></div>' : !h ? '<p class="muted">Premi “Rileva hardware”.</p>' : `
      <div class="kv"><div class="k">GPU</div><div class="v">${h.gpus.map(esc).join('<br>') || '—'}</div>
      <div class="k">Decoder ffmpeg</div><div class="v">${h.ffmpeg_hwaccels.map((x) => `<span class="chip v">${esc(x)}</span>`).join('') || '—'}</div>
      <div class="k">Consigliato</div><div class="v"><b style="color:var(--lime)">${esc(h.suggestion)}</b></div></div>`}
  </div>
  ${h ? `<div class="card"><h3>Encoder ffmpeg</h3><div class="hw-grid">${cards}</div></div>
  ${h.rigaya.map(([id, out]) => `<div class="card"><h3>${esc(id.toUpperCase())} --check-hw</h3><pre class="out">${esc(out)}</pre></div>`).join('')}` : ''}`;
}

// ─────────────────────────── IA locale (facoltativa) ───────────────────────────

/// Stato dei servizi IA trovati sul PC: le funzioni IA compaiono solo se c'è qualcosa acceso
async function aiRefresh(show) {
  S.aiBusy = true; if (S.tab === 'settings') renderPage();
  try { S.ai = await invoke('ai_status'); } catch (e) { S.ai = null; }
  S.aiBusy = false;
  if (['settings', 'queue', 'audio', 'fusion'].includes(S.tab)) renderPage();
  if (show) toast(tr(S.ai?.llm || S.ai?.audio ? 'IA locale trovata' : 'Nessuna IA locale trovata'), S.ai?.llm || S.ai?.audio ? 'ok' : '');
}
const aiLlm = () => !!(S.ai && S.ai.enabled && S.ai.llm);
const aiAudio = () => !!(S.ai && S.ai.enabled && S.ai.audio);

function aiCard(s) {
  const st = S.ai;
  const svc = (x, what) => x ? `<span class="chip g">${esc(x.name)}</span> <span class="mono muted" data-noi18n>${esc(x.url)}${x.model ? ' · ' + esc(x.model) : ''}</span>` : `<span class="chip">non trovato</span> <span class="muted">${what}</span>`;
  const models = st?.llm?.models || [];
  return `<div class="card"><h3>IA locale <span class="muted" style="font-weight:400">· facoltativa</span> <span class="right"><button class="btn sm" data-act="aiScan">${S.aiBusy ? '⏳ Ricerca…' : '⟳ Cerca servizi'}</button> <button class="btn sm" data-act="aiTest" ${aiLlm() ? '' : 'disabled'}>Prova</button></span></h3>
    <p class="muted" style="margin-top:0">Steflix Studio non contiene modelli di IA: se sul PC è acceso un servizio compatibile lo usa via API, altrimenti tutto funziona come sempre. Cerca da solo <b>Basalt / Strata</b> (porta 8080), <b>Ollama</b> (11434), <b>LM Studio</b> (1234) e <b>VoiceStudio</b> (3900).</p>
    <div class="ai-svc"><div><b>Testo e immagini</b><div>${svc(st?.llm, '— serve per “Spiega con IA” e la seconda opinione nella Fusione')}</div></div>
      <div><b>Audio</b><div>${svc(st?.audio, '— serve per riconoscere la lingua delle tracce audio')}</div></div></div>
    <div class="grid g2" style="margin-top:10px">
      ${row('Usa l\'IA locale se disponibile', `<input type="checkbox" id="setAiOn" ${s.ai_enabled !== false ? 'checked' : ''}>`)}
      <div></div>
      ${field('Indirizzo servizio testo/immagini (facoltativo)', `<input id="setAiUrl" value="${esc(s.ai_llm_url || '')}" class="mono" placeholder="automatico · es. http://192.168.1.20:8080">`)}
      ${field('Modello', `<input id="setAiModel" value="${esc(s.ai_llm_model || '')}" class="mono" list="aiModels" placeholder="${esc(st?.llm?.models?.[0] || 'automatico')}"><datalist id="aiModels">${models.map((m) => `<option value="${esc(m)}">`).join('')}</datalist><span class="hint">per la seconda opinione nella Fusione serve un modello che legge le immagini (es. Qwen-VL, Gemma 3, Llama 3.2 Vision)</span>`)}
      ${field('Indirizzo servizio audio (facoltativo)', `<input id="setAiAudioUrl" value="${esc(s.ai_audio_url || '')}" class="mono" placeholder="automatico · es. http://127.0.0.1:3900">`)}
      ${field('Modello audio', `<input id="setAiAudioModel" value="${esc(s.ai_audio_model || '')}" class="mono" placeholder="automatico">`)}
    </div>
    <div class="foot" style="display:flex;justify-content:flex-end;margin-top:12px"><button class="btn neon" data-act="saveSettings">Salva impostazioni</button></div>
  </div>`;
}

function pgSettings() {
  const s = S.settings || {};
  const tools = S.tools.map((t) => `<tr><td><b>${esc(t.label)}</b><div class="muted" style="font-size:11px">${esc(t.purpose)}</div></td>
    <td>${t.found ? '<span class="chip g">trovato</span>' : '<span class="chip r">mancante</span>'}<div class="mono muted" style="font-size:10.5px;max-width:260px;overflow:hidden;text-overflow:ellipsis">${esc(t.version)}</div></td>
    <td><div class="inline"><input data-tool="${t.id}" value="${esc(s.tool_paths?.[t.id] || '')}" placeholder="${esc(t.path || 'automatico')}" class="mono"><button class="btn sm" data-act="pickTool" data-id="${t.id}">…</button></div></td>
    <td><a class="lnk" data-act="openUrl" data-url="${esc(t.url)}">download</a></td></tr>`).join('');
  return `<h1 class="ptitle">Impo<span class="acc">stazioni</span></h1><p class="psub">Configurazione salvata in ${esc(S.info?.config_dir || '')}</p>
  <div class="card"><h3>Strumenti esterni <span class="right"><button class="btn sm" data-act="detectTools">⟳ Rileva</button></span></h3>
    <p class="muted" style="margin-top:0">Ricerca automatica in: cartella <span class="mono">tools</span> accanto a Steflix Studio.exe (${esc(S.info?.exe_dir || '')}), cartella strumenti personalizzata, PATH di sistema.</p>
    <div class="field"><label>Cartella strumenti personalizzata</label><div class="inline"><input id="setToolsDir" value="${esc(s.tools_dir || '')}" class="mono"><button class="btn" data-act="pickDir" data-target="setToolsDir">…</button></div></div>
    <table class="t" style="margin-top:10px"><thead><tr><th>Strumento</th><th>Stato</th><th>Percorso forzato</th><th></th></tr></thead><tbody>${tools}</tbody></table>
  </div>
  <div class="card"><h3>Generale</h3>
    <div class="grid g2">
      ${field('Lingua dell\'interfaccia', `<select id="setUiLang" data-noi18n>${I18N_LANGS.map(([v, l]) => opt(v, l, I18N.lang)).join('')}</select><span class="hint">Il programma parte sempre in italiano finché non scegli un'altra lingua.</span>`)}
      <div class="field" style="grid-column:1/-1"><label>Tema grafico</label>${themePickerHtml()}<span class="hint">Il tema cambia subito e resta salvato; il layout non cambia.</span></div>
      ${field('Cartella di output predefinita', `<div class="inline"><input id="setOutDir" value="${esc(s.output_dir || '')}" placeholder="stessa del sorgente" class="mono"><button class="btn" data-act="pickDir" data-target="setOutDir">…</button></div>`)}
      ${field('Cartella temporanea', `<div class="inline"><input id="setTmpDir" value="${esc(s.temp_dir || '')}" placeholder="accanto all'output" class="mono"><button class="btn" data-act="pickDir" data-target="setTmpDir">…</button></div>`)}
      ${field('Suffisso nome output', `<input id="setSuffix" value="${esc(s.output_suffix ?? '_orip')}">`)}
      ${nameTemplateField(s)}
      ${field('Contenitore predefinito', `<select id="setCont">${CONTAINERS.map(([c, l]) => opt(c, l, s.default_container)).join('')}</select>`)}
      ${field('Priorità processi', `<select id="setPrio">${[['idle', 'Bassa (idle)'], ['below_normal', 'Sotto il normale'], ['normal', 'Normale'], ['above_normal', 'Sopra il normale'], ['high', 'Alta']].map(([c, l]) => opt(c, l, s.priority)).join('')}</select>`)}
      ${field('Lingua predefinita tracce', `<input id="setLang" value="${esc(s.default_language || 'ita')}" list="langs2"><datalist id="langs2">${LANGS.map((l) => `<option value="${l}">`).join('')}</datalist>`)}
      ${row('Conserva file temporanei', `<input type="checkbox" id="setKeep" ${s.keep_temp ? 'checked' : ''}>`)}
      ${row('Pagella di qualità a fine lavoro', `<input type="checkbox" id="setQReport" ${s.quality_report !== false ? 'checked' : ''}>`, 'confronto VMAF con l\'originale in 6 punti del film · qualche minuto in più')}
      ${row('Sovrascrivi output esistente', `<input type="checkbox" id="setOver" ${s.overwrite ? 'checked' : ''}>`)}
      ${field('Lavori in contemporanea nella coda', `<input type="number" id="setPar" min="1" max="8" value="${esc(s.parallel_jobs || 1)}">`)}
      ${row('Modalità sicura NVEncC/QSVEncC/VCEEncC sempre attiva', `<input type="checkbox" id="setSafe" ${s.nvenc_safe_mode ? 'checked' : ''}>`)}
      <p class="hint" style="grid-column:1/-1;margin-top:-4px">L'encoder GPU fa solo il video; audio, sottotitoli e capitoli li gestisce ffmpeg in un passaggio separato. Più robusta (utile con file su NAS o con tracce audio irregolari), un po' più lenta. Anche se è spenta, se l'encoder si blocca il lavoro riparte da solo in modalità sicura.</p>
    </div>
    <div class="foot" style="display:flex;justify-content:flex-end;margin-top:12px"><button class="btn neon" data-act="saveSettings">Salva impostazioni</button></div>
  </div>
  ${aiCard(s)}
  <div class="card"><h3>Aggiornamento del programma</h3>
    <div class="grid g2">
      ${field('Repository GitHub delle versioni', `<input id="setUpdRepo" value="${esc(s.update_repo ?? 'dravenbrigadier/steflix-studio')}" class="mono" placeholder="utente/repository">`)}
      ${field('Chiave di accesso GitHub (solo per repository privati)', `<input id="setUpdToken" type="password" value="${esc(s.update_token || '')}" class="mono" placeholder="github_pat_…" autocomplete="off"><span class="hint">token "fine-grained" con permesso di sola lettura <b>Contents</b> sul repository · <a class="lnk" data-act="openUrl" data-url="https://github.com/settings/personal-access-tokens/new">crea la chiave</a> · resta solo su questo PC</span>`)}
      ${row('Controlla da solo all\'avvio se c\'è una nuova versione', `<input type="checkbox" id="setUpdAuto" ${s.update_auto !== false ? 'checked' : ''}>`)}
    </div>
    <div class="foot" style="display:flex;justify-content:flex-end;margin-top:12px;gap:8px"><button class="btn" data-act="appUpdGo">⟳ Vai agli aggiornamenti</button><button class="btn neon" data-act="saveSettings">Salva impostazioni</button></div>
  </div>`;
}

// ─────────────────────────── status bar ───────────────────────────

function renderStatus(line = '') {
  const r = S.jobs.find((j) => j.status === 'running' || j.status === 'paused');
  const done = S.jobs.filter((j) => j.status === 'done').length;
  $('#statusbar').innerHTML = r
    ? `<span>${S.paused ? '⏸' : '⚡'} <b>${esc(r.name)}</b> ${(r.progress || 0).toFixed(1)}%</span><div class="mini"><i style="width:${r.progress || 0}%"></i></div><span>${r.fps ? r.fps.toFixed(1) + ' fps · ' : ''}ETA ${esc(r.eta || '--:--')}</span><span class="grow">${esc(line)}</span>`
    : `<span>${S.running ? 'Coda in esecuzione' : 'Pronto'}</span><span class="muted">· ${S.jobs.length} job · ${done} completati</span><span class="grow">${esc(S.busy)}</span>`;
}

// ─────────────────────────── binding input ───────────────────────────

function onFieldChange(el, live) {
  const k = el.dataset.k;
  if (!k) return;
  let v;
  switch (el.dataset.t) {
    case 'num': v = el.value === '' ? 0 : parseFloat(el.value); if (isNaN(v)) return; break;
    case 'int': v = parseInt(el.value, 10); break;
    case 'bool': v = el.checked; break;
    case 'time': v = parseTime(el.value); break;
    default: v = el.value;
  }
  set(S.project, k, v);
  if (el.dataset.live) { const o = $('#' + el.dataset.live); if (o) o.textContent = v; }
  // effetti collaterali
  if (k === 'container') autoOutputExt();
  if (k === 'video.target_size_mb' && v > 0 && !['vbr', 'twopass', 'cbr'].includes(S.project.video.rate)) {
    const e = ENC[S.project.video.encoder];
    S.project.video.rate = e.rates.includes('twopass') ? 'twopass' : 'vbr';
    if (!live) renderPage();
  }
  if (k === 'video.codec' || k === 'video.bit_depth') { /* ok */ }
  if (!live && el.dataset.rr) renderPage();
  if (S.tab === 'filters' && k.startsWith('filters.crop')) drawCropGuide();
  schedulePlan();
}
function onOptChange(el) {
  const v = S.project.video;
  v.options = v.options || {};
  const val = el.value.trim();
  if (val === '') delete v.options[el.dataset.opt]; else v.options[el.dataset.opt] = val;
  el.closest('.field')?.classList.toggle('mod', val !== '');
  schedulePlan();
}
$('#page').addEventListener('input', (e) => {
  const el = e.target;
  if (el.id === 'profSearch') { S.profSearch = el.value; const pos = el.selectionStart; renderPage(); const n = $('#profSearch'); if (n) { n.focus(); n.setSelectionRange(pos, pos); } return; }
  if (el.id === 'optSearch') { S.optSearch = el.value; const pos = el.selectionStart; renderPage(); const n = $('#optSearch'); if (n) { n.focus(); n.setSelectionRange(pos, pos); } return; }
  if (el.dataset.opt) { onOptChange(el); return; }
  if (el.id === 'setTpl') { clearTimeout(S.tplT); S.tplT = setTimeout(tplPreviewRefresh, 200); return; }
  if (el.id === 'edTimeIn') return;
  if (el.id === 'pvPos') { S.pv.pos = +el.value; $('#pvTime').textContent = fmtTime((S.project.media?.duration || 0) * S.pv.pos); return; }
  if (el.type === 'range' || el.type === 'number' || el.type === 'text' || el.list || el.tagName === 'TEXTAREA') onFieldChange(el, true);
});
$('#page').addEventListener('change', (e) => {
  const el = e.target;
  if (el.dataset.opt) { onOptChange(el); renderPage(); return; }
  if (el.id === 'edTimeIn') { edSeek(parseTime(el.value)); return; }
  if (el.id === 'pvPos') { loadPreview(); return; }
  if (el.id === 'profDefault' || el.id === 'profBatch') {
    S.settings[el.id === 'profDefault' ? 'default_template' : 'batch_template'] = el.value;
    invoke('save_settings', { settings: S.settings });
    renderTop(); renderPage();
    toast(el.value ? `Profilo ${el.id === 'profDefault' ? 'predefinito' : 'batch'}: ${el.value}` : 'Nessun profilo impostato', 'ok');
    return;
  }
  if (el.id === 'shutdownChk') { S.settings.shutdown_after_queue = el.checked; invoke('save_settings', { settings: S.settings }); return; }
  if (el.id === 'allAudio') { const c = el.value; if (c) { S.project.audio.forEach((a) => { a.codec = c; }); renderPage(); schedulePlan(); } return; }
  if (el.dataset.t === 'time') { onFieldChange(el, false); el.value = fmtTime(get(S.project, el.dataset.k)); return; }
  onFieldChange(el, false);
});

async function autoOutputExt() {
  if (!S.project.output) return;
  const ext = { mkv: 'mkv', mp4: 'mp4', mov: 'mov', webm: 'webm', ts: 'ts' }[S.project.container];
  S.project.output = S.project.output.replace(/\.[^.\\/]+$/, '.' + ext);
  const i = $('[data-k="output"]');
  if (i) i.value = S.project.output;
}

// ─────────────────────────── azioni ───────────────────────────

document.addEventListener('click', async (e) => {
  const encEl = e.target.closest('[data-enc]');
  if (encEl) { selectEncoder(encEl.dataset.enc); return; }
  const a = e.target.closest('[data-act]');
  if (!a) return;
  const act = a.dataset.act;
  try {
    await ACTIONS[act]?.(a);
  } catch (err) {
    toast(errMsg(err), 'err');
  }
});

document.addEventListener('keydown', (e) => {
  if ((e.key === 'Enter' || e.key === ' ') && e.target.matches?.('[role=button][data-enc],[role=button][data-tab]')) {
    e.preventDefault();
    e.target.click();
  }
});

function selectEncoder(id) {
  const v = S.project.video, e = ENC[id];
  if (OPT_FAMILY[v.encoder] !== OPT_FAMILY[id] && v.options && Object.keys(v.options).length) {
    v.options = {};
    toast('Opzioni avanzate azzerate: appartenevano a un altro encoder');
  }
  v.encoder = id;
  if (e.codecs && !e.codecs.includes(v.codec)) v.codec = e.codecs[0];
  if (e.codec) v.codec = e.codec;
  if (!e.rates.includes(v.rate)) v.rate = e.rates[0] || 'crf';
  if (e.presets.length && !e.presets.includes(v.preset)) {
    v.preset = { ffmpeg_x265: 'slow', ffmpeg_x264: 'slow', x265: 'slow', x264: 'slow', ffmpeg_svtav1: '6', svtav1: '6', ffmpeg_vp9: '2', nvencc: 'p7', ffmpeg_nvenc: 'p7', qsvencc: 'best', ffmpeg_qsv: 'slower', vceencc: 'slow', ffmpeg_amf: 'quality' }[id] || e.presets[0];
  }
  if (e.tunes && !e.tunes.includes(v.tune)) v.tune = '';
  if (e.profiles && !e.profiles.includes(v.profile)) v.profile = '';
  if (!e.profiles) v.profile = '';
  if (id === 'ffmpeg_prores' && !v.profile) v.profile = '3';
  if (e.q) {
    if (v.quality < e.q[0] || v.quality > e.q[1]) v.quality = Math.round((e.q[0] + e.q[1]) / 2);
    const typical = { ffmpeg_svtav1: 30, svtav1: 30, ffmpeg_vp9: 32 }[id];
    if (typical && v.quality < 15) v.quality = typical;
  }
  if (e.depth.length && !e.depth.includes(v.bit_depth)) v.bit_depth = e.depth[e.depth.length - 1];
  renderPage();
  schedulePlan();
}

async function openSource(path) {
  S.busy = 'Analisi di ' + baseName(path) + '…';
  renderStatus();
  try {
    let np = await invoke('probe_file', { path });
    const cur = S.project;
    // conserva le impostazioni correnti (come un template attivo)
    np.video = cur.video;
    np.container = cur.container;
    const det = np.filters;
    np.filters = { ...cur.filters, crop: det.crop, burn_subtitle: -1, deinterlace: det.deinterlace !== 'off' ? det.deinterlace : cur.filters.deinterlace };
    if (!cur.filters.resize) { np.filters.width = det.width; np.filters.height = 0; }
    const rule = cur.audio.find((x) => x.enabled && x.codec !== 'copy');
    if (rule) np.audio.forEach((x) => { x.codec = rule.codec; x.bitrate = rule.bitrate; x.channels = rule.channels; });
    np.output = await invoke('default_output', { project: np });
    const dt = findTpl(S.settings?.default_template);
    if (dt) np = await invoke('apply_template', { project: np, template: dt });
    await maybeAutoCrop(np);
    S.project = np;
    S.pv.img = null; S.pv.err = '';
    S.ed = { t: 0, img: null, loading: false, filtered: false, thumbs: [], thumbsFor: '', markIn: null, err: '' };
    S.busy = '';
    renderTop();
    renderPage();
    schedulePlan();
    toast('Sorgente caricato: ' + baseName(path), 'ok');
  } catch (err) {
    S.busy = '';
    renderStatus();
    toast(errMsg(err), 'err');
  }
}

async function batchAdd(paths) {
  const bt = findTpl(S.settings?.batch_template);
  const ok = await confirmBox('Batch', bt
    ? `Aggiungere <b>${paths.length}</b> file alla coda con il profilo batch <b>${esc(bt.name)}</b>?`
    : `Aggiungere <b>${paths.length}</b> file alla coda con le impostazioni correnti (encoder, filtri, contenitore, regola audio)?`);
  if (!ok) return;
  const cur = S.project;
  let n = 0;
  for (const path of paths) {
    S.busy = `Batch: analisi ${baseName(path)} (${n + 1}/${paths.length})`;
    renderStatus();
    try {
      let np = await invoke('probe_file', { path });
      np.video = cur.video;
      np.container = cur.container;
      np.filters = { ...cur.filters, crop: { enabled: false, left: 0, top: 0, right: 0, bottom: 0 }, burn_subtitle: -1 };
      if (!cur.filters.resize) { np.filters.width = np.media?.video?.[0]?.width || 1920; np.filters.height = 0; }
      const rule = cur.audio.find((x) => x.enabled);
      if (rule) np.audio.forEach((x) => { x.codec = rule.codec; x.bitrate = rule.bitrate; x.channels = rule.channels; x.normalize = rule.normalize; });
      np.segments = [];
      np.copy_chapters = cur.copy_chapters;
      np.copy_attachments = cur.copy_attachments;
      np.copy_cover = cur.copy_cover;
      np.output = await invoke('default_output', { project: np });
      if (bt) np = await invoke('apply_template', { project: np, template: bt });
      await maybeAutoCrop(np, true);
      await invoke('queue_add', { project: np });
      n++;
    } catch (err) {
      toast(baseName(path) + ': ' + errMsg(err), 'err');
    }
  }
  S.busy = '';
  renderStatus();
  toast(`${n} job aggiunti alla coda`, 'ok');
}

async function loadPreview() {
  const p = S.project;
  if (!p.source || !p.media) return;
  S.pv.loading = true; S.pv.err = '';
  if (S.tab === 'filters') renderPage();
  try {
    S.pv.img = await invoke('preview', { project: p, time: p.media.duration * S.pv.pos, filtered: S.pv.filtered });
  } catch (err) {
    S.pv.err = errMsg(err);
  }
  S.pv.loading = false;
  if (S.tab === 'filters') renderPage();
}


// ─────────────────────────── editor & tagli ───────────────────────────

const srcDur = () => S.project.media?.duration || 0;
const srcFps = () => S.project.media?.video?.[0]?.fps || 25;

function pgEditor() {
  const p = S.project, ed = S.ed, dur = srcDur();
  if (!p.media) return `<h1 class="ptitle">Editor <span class="acc">&amp; tagli</span></h1><div class="dropzone" data-act="open"><div class="big">✂</div><h2>Carica un video</h2><p>per scorrere i fotogrammi e definire i tratti da tenere</p></div>`;
  const segs = (p.segments || []).slice().sort((a, b) => a.start - b.start);
  const pct = (t) => (dur ? (t / dur) * 100 : 0);
  const kept = segs.reduce((a, x) => a + Math.max(0, x.end - x.start), 0);
  const thumbs = ed.thumbs.length ? ed.thumbs.map((u) => `<div class="th" style="background-image:url('${u}')"></div>`).join('') : '<div class="muted" style="padding:20px">Generazione miniature…</div>';
  return `<h1 class="ptitle">Editor <span class="acc">&amp; tagli</span></h1>
  <p class="psub">Scorri il film fotogramma per fotogramma e scegli i tratti da tenere. Senza tratti viene codificato tutto (o il taglio inizio/fine della pagina Output). Tasti: ←/→ fotogramma · Maiusc ±1 s · Ctrl ±10 s · I inizio · O fine · Invio aggiungi.</p>
  <div class="card"><h3>Anteprima <span class="right"><span class="seg"><button class="${ed.filtered ? '' : 'on'}" data-act="edMode" data-v="0">Originale</button><button class="${ed.filtered ? 'on' : ''}" data-act="edMode" data-v="1">Filtrato</button></span></span></h3>
    <div class="preview-box">${ed.img ? `<img src="${ed.img}">` : '<div class="ph">…</div>'}${ed.loading ? '<div class="spinner"></div>' : ''}</div>
    ${ed.err ? `<div class="warn err" style="margin-top:8px">${esc(ed.err)}</div>` : ''}
    <div class="timeline" id="timeline">
      <div class="thumbs">${thumbs}</div>
      ${segs.map((x, i) => `<div class="seg-band" style="left:${pct(x.start)}%;width:${pct(x.end - x.start)}%" title="Tratto ${i + 1}"></div>`).join('')}
      ${ed.markIn != null ? `<div class="mark-in" style="left:${pct(ed.markIn)}%"></div>` : ''}
      <div class="playhead" style="left:${pct(ed.t)}%"></div>
    </div>
    <div class="ed-bar">
      <button class="btn sm" data-act="edStep" data-d="-10">« 10 s</button>
      <button class="btn sm" data-act="edStep" data-d="-1">‹ 1 s</button>
      <button class="btn sm" data-act="edStep" data-d="-f">◂ frame</button>
      <input id="edTimeIn" class="mono" value="${fmtTime(ed.t)}" style="width:130px;text-align:center">
      <span class="mono muted">frame ${Math.round(ed.t * srcFps())}</span>
      <button class="btn sm" data-act="edStep" data-d="f">frame ▸</button>
      <button class="btn sm" data-act="edStep" data-d="1">1 s ›</button>
      <button class="btn sm" data-act="edStep" data-d="10">10 s »</button>
      <span style="flex:1"></span>
      <button class="btn sm neon" data-act="edIn">[ Inizio (I)</button>
      <button class="btn sm neon" data-act="edOut">Fine (O) ]</button>
      <button class="btn sm danger" data-act="edCutOut" title="Elimina il tratto tra Inizio e il punto attuale (es. pubblicità)">✂ Elimina tratto</button>
    </div>
    ${ed.markIn != null ? `<div class="hint" style="margin-top:6px">Inizio segnato a <b class="mono">${fmtTime(ed.markIn)}</b>: vai alla fine del tratto e premi “Fine” per tenerlo, oppure “Elimina tratto” per toglierlo.</div>` : ''}
  </div>
  <div class="card"><h3>Tratti da tenere · ${segs.length} <span class="right">${segs.length ? `<span class="chip c">${fmtDur(kept)} su ${fmtDur(dur)}</span><button class="btn sm ghost" data-act="segClear">Rimuovi tutti</button>` : ''}</span></h3>
    ${segs.length ? `<table class="t"><thead><tr><th>#</th><th>Inizio</th><th>Fine</th><th>Durata</th><th></th></tr></thead><tbody>${segs.map((x, i) => `<tr>
      <td>${i + 1}</td>
      <td><a class="lnk mono" data-act="edGo" data-t="${x.start}">${fmtTime(x.start)}</a></td>
      <td><a class="lnk mono" data-act="edGo" data-t="${x.end}">${fmtTime(x.end)}</a></td>
      <td class="mono">${fmtTime(x.end - x.start)}</td>
      <td><button class="btn sm danger" data-act="segDel" data-i="${i}">✕</button></td></tr>`).join('')}</tbody></table>` : '<div class="muted">Nessun tratto: verrà codificato tutto il film.</div>'}
  </div>`;
}

let edTimer = null;
function edSeek(t, immediate = false) {
  const dur = srcDur();
  S.ed.t = Math.max(0, Math.min(dur > 0 ? dur - 1 / srcFps() : 0, t));
  const ph = $('.playhead'); if (ph && dur) ph.style.left = (S.ed.t / dur) * 100 + '%';
  const ti = $('#edTimeIn'); if (ti) ti.value = fmtTime(S.ed.t);
  clearTimeout(edTimer);
  edTimer = setTimeout(edLoad, immediate ? 0 : 150);
}
async function edLoad() {
  if (!S.project.media) return;
  const want = S.ed.t;
  S.ed.loading = true; S.ed.err = '';
  try {
    const img = await invoke('preview', { project: S.project, time: want, filtered: S.ed.filtered, width: 1280 });
    if (want === S.ed.t) S.ed.img = img;
  } catch (e) { S.ed.err = errMsg(e); }
  S.ed.loading = false;
  if (S.tab === 'editor') renderPage();
}
async function edEnsure() {
  const p = S.project;
  if (!p.media) return;
  if (!S.ed.img && !S.ed.loading) edSeek(S.ed.t || 0, true);
  if (S.ed.thumbsFor !== p.source) {
    S.ed.thumbsFor = p.source;
    S.ed.thumbs = [];
    try { S.ed.thumbs = await invoke('thumbnails', { project: p, count: 24, width: 160 }); } catch (e) { /* facoltative */ }
    if (S.tab === 'editor') renderPage();
  }
}
function addSegment(a, b) {
  if (b < a) [a, b] = [b, a];
  if (b - a < 0.1) { toast('Tratto troppo corto', 'err'); return; }
  const segs = (S.project.segments || []).concat([{ start: a, end: b }]).sort((x, y) => x.start - y.start);
  // unisce tratti sovrapposti
  const out = [];
  for (const sg of segs) {
    const last = out[out.length - 1];
    if (last && sg.start <= last.end) last.end = Math.max(last.end, sg.end); else out.push({ ...sg });
  }
  S.project.segments = out;
  S.ed.markIn = null;
  renderPage(); schedulePlan();
}
function cutOut(a, b) {
  if (b < a) [a, b] = [b, a];
  const dur = srcDur();
  const base = (S.project.segments && S.project.segments.length) ? S.project.segments : [{ start: 0, end: dur }];
  const out = [];
  for (const sg of base) {
    if (b <= sg.start || a >= sg.end) { out.push({ ...sg }); continue; }
    if (a - sg.start > 0.1) out.push({ start: sg.start, end: a });
    if (sg.end - b > 0.1) out.push({ start: b, end: sg.end });
  }
  const changed = JSON.stringify(out) !== JSON.stringify(base);
  S.ed.markIn = null;
  if (!changed) { renderPage(); toast('Quel tratto è già escluso', 'err'); return; }
  S.project.segments = out;
  renderPage(); schedulePlan();
  toast(`Tratto ${fmtTime(a)} → ${fmtTime(b)} eliminato`, 'ok');
}
document.addEventListener('keydown', (e) => {
  if (S.tab !== 'editor' || !S.project.media) return;
  if (['INPUT', 'SELECT', 'TEXTAREA'].includes(document.activeElement?.tagName)) return;
  const fr = 1 / srcFps();
  const k = e.key;
  if (k === 'ArrowRight' || k === 'ArrowLeft') {
    const sign = k === 'ArrowRight' ? 1 : -1;
    const step = e.ctrlKey ? 10 : e.shiftKey ? 1 : fr;
    edSeek(S.ed.t + sign * step); e.preventDefault();
  } else if (k === 'i' || k === 'I') { ACTIONS.edIn(); e.preventDefault(); }
  else if (k === 'o' || k === 'O') { ACTIONS.edOut(); e.preventDefault(); }
  else if (k === 'Enter' && S.ed.markIn != null) { ACTIONS.edOut(); e.preventDefault(); }
  else if (k === 'Home') { edSeek(0); e.preventDefault(); }
  else if (k === 'End') { edSeek(srcDur()); e.preventDefault(); }
});
document.addEventListener('mousedown', (e) => {
  const tl = e.target.closest('#timeline');
  if (!tl) return;
  const r = tl.getBoundingClientRect();
  const go = (x) => edSeek(((x - r.left) / r.width) * srcDur());
  go(e.clientX);
  const mv = (ev) => go(ev.clientX);
  const up = () => { document.removeEventListener('mousemove', mv); document.removeEventListener('mouseup', up); };
  document.addEventListener('mousemove', mv);
  document.addEventListener('mouseup', up);
});

// ─────────────────────────── CRF automatico ───────────────────────────

var autoQRunning = false;
const AQ = { log: [], result: null, request: null, error: '' };
function renderAQResult() {
  const box = $('#aqResult');
  if (!box) return;
  if (AQ.error) { box.innerHTML = `<div class="warn err" style="margin-top:10px">${esc(AQ.error)}</div>`; return; }
  const r = AQ.result;
  if (!r) { box.innerHTML = ''; return; }
  const m = r.metric.toUpperCase();
  const dec = r.metric === 'vmaf' ? 2 : 4;
  box.innerHTML = `<div class="card" style="margin-top:12px"><h3>Risultato</h3>
    <div class="stat-grid" style="grid-template-columns:repeat(3,minmax(0,1fr))">
      <div class="stat"><div class="l">${esc(ENC[S.project.video.encoder]?.qlabel || 'Qualità')} consigliato</div><div class="n c">${r.quality}</div></div>
      <div class="stat"><div class="l">${m}</div><div class="n">${r.score.toFixed(dec)}</div></div>
      <div class="stat"><div class="l">Peso stimato</div><div class="n">${fmtBytes(r.est_size_mb * 1048576)}</div></div>
    </div>
    ${r.note ? `<div class="warn">${esc(r.note)}</div>` : ''}
    <table class="t"><thead><tr><th>Valore</th><th>${m}</th><th>kbps video</th></tr></thead><tbody>${r.tries.map((t) => `<tr><td class="mono">${t.quality}</td><td class="mono" style="color:${t.score >= AQ.request.target ? 'var(--lime)' : 'var(--amber)'}">${t.score.toFixed(dec)}</td><td class="mono">${Math.round(t.kbps)}</td></tr>`).join('')}</tbody></table>
    <div class="foot"><button class="btn neon" data-act="autoQApply">Usa ${r.quality}</button></div></div>`;
}
async function openAutoQ() {
  if (!S.project.media) { toast('Carica prima un video', 'err'); return; }
  if (S.vmaf == null) { try { S.vmaf = await invoke('vmaf_available'); } catch { S.vmaf = false; } }
  const e = ENC[S.project.video.encoder];
  modal(`<h2>🎯 CRF automatico · ${esc(e.label)}</h2>
    <p class="muted">Codifico alcuni brevi campioni del film a qualità diverse, misuro quanto assomigliano all'originale e scelgo il valore più alto (file più piccolo) che raggiunge l'obiettivo. Usa le impostazioni attuali: encoder, preset, filtri.</p>
    <div class="grid">
      ${field('Metrica', `<select id="aqMetric">${S.vmaf ? opt('vmaf', 'VMAF (consigliata)', 'vmaf') : ''}${opt('ssim', 'SSIM', S.vmaf ? '' : 'ssim')}</select>`)}
      ${field('Obiettivo', `<input id="aqTarget" type="number" step="0.1" value="${S.vmaf ? 95 : 0.985}">` + '<span class="hint">VMAF: 93 buona · 95 ottima · 97 trasparente — SSIM: 0.98–0.99</span>')}
      ${field('Campioni', '<input id="aqSamples" type="number" min="1" max="10" value="4">')}
      ${field('Secondi per campione', '<input id="aqLen" type="number" min="2" max="60" value="8">')}
    </div>
    <div class="live-log" id="aqLog" style="height:180px;margin-top:12px">${esc(AQ.log.join('\n'))}</div>
    <div id="aqResult"></div>
    <div class="foot"><button class="btn ghost" data-act="autoQCancel">${autoQRunning ? 'Annulla analisi' : 'Chiudi'}</button><button class="btn neon" id="aqStart" data-act="autoQStart" ${autoQRunning ? 'disabled' : ''}>${autoQRunning ? 'Analisi in corso…' : 'Avvia analisi'}</button></div>`);
  if (AQ.request) { $('#aqMetric').value = AQ.request.metric; $('#aqTarget').value = AQ.request.target; $('#aqSamples').value = AQ.request.samples; $('#aqLen').value = AQ.request.sample_len; }
  renderAQResult();
  $('#aqMetric').onchange = (ev) => { $('#aqTarget').value = ev.target.value === 'vmaf' ? 95 : 0.985; };
}
listen('autoq', (ev) => {
  AQ.log.push(ev.payload);
  renderStatus(ev.payload);
  const l = $('#aqLog');
  if (l) { l.textContent += (l.textContent ? '\n' : '') + ev.payload; l.scrollTop = l.scrollHeight; }
});

const ACTIONS = {

  optTab(a) { S.optTab = +a.dataset.i; renderPage(); },
  optReset() { S.project.video.options = {}; renderPage(); schedulePlan(); toast('Opzioni avanzate ripristinate'); },
  edMode(a) { S.ed.filtered = a.dataset.v === '1'; edSeek(S.ed.t, true); renderPage(); },
  edStep(a) {
    const d = a.dataset.d;
    const fr = 1 / srcFps();
    edSeek(S.ed.t + (d === 'f' ? fr : d === '-f' ? -fr : +d));
  },
  edGo(a) { edSeek(+a.dataset.t, true); },
  edIn() { S.ed.markIn = S.ed.t; renderPage(); toast('Inizio: ' + fmtTime(S.ed.t)); },
  edOut() {
    if (S.ed.markIn == null) { toast('Segna prima l\'inizio (I)', 'err'); return; }
    addSegment(S.ed.markIn, S.ed.t);
  },
  edCutOut() {
    if (S.ed.markIn == null) { toast('Segna prima l\'inizio del tratto da eliminare (I)', 'err'); return; }
    cutOut(S.ed.markIn, S.ed.t);
  },
  segDel(a) {
    const segs = (S.project.segments || []).slice().sort((x, y) => x.start - y.start);
    segs.splice(+a.dataset.i, 1);
    S.project.segments = segs;
    renderPage(); schedulePlan();
  },
  segClear() { S.project.segments = []; S.ed.markIn = null; renderPage(); schedulePlan(); },
  autoQ() { openAutoQ(); },
  async autoQStart() {
    if (autoQRunning) return;
    autoQRunning = true;
    AQ.log = []; AQ.result = null; AQ.error = '';
    const btn = $('#aqStart'); if (btn) { btn.disabled = true; btn.textContent = 'Analisi in corso…'; }
    const cb = $('[data-act=autoQCancel]'); if (cb) cb.textContent = 'Annulla analisi';
    const l = $('#aqLog'); if (l) l.textContent = '';
    renderAQResult();
    const request = { metric: $('#aqMetric').value, target: +$('#aqTarget').value, samples: +$('#aqSamples').value, sample_len: +$('#aqLen').value };
    AQ.request = request;
    try {
      AQ.result = await invoke('auto_quality', { project: S.project, request });
      if (!$('#aqResult')) toast(`CRF automatico: ${AQ.result.quality} (${AQ.result.metric.toUpperCase()} ${AQ.result.score.toFixed(2)}). Premi 🎯 per i dettagli.`, 'ok');
    } catch (err) {
      AQ.error = errMsg(err);
      if (!$('#aqResult')) toast('CRF automatico: ' + AQ.error, 'err');
    }
    autoQRunning = false;
    renderAQResult();
    const b2 = $('#aqStart'); if (b2) { b2.disabled = false; b2.textContent = 'Avvia analisi'; }
    const c2 = $('[data-act=autoQCancel]'); if (c2) c2.textContent = 'Chiudi';
    renderStatus();
  },
  autoQApply() {
    const r = AQ.result; if (!r) return;
    const v = S.project.video;
    if (!['crf', 'cqp', 'qvbr', 'icq'].includes(v.rate)) v.rate = 'crf';
    v.quality = r.quality; v.target_size_mb = 0;
    closeModal(); renderPage(); schedulePlan();
    toast(`Qualità impostata a ${r.quality}`, 'ok');
  },
  async autoQCancel() {
    if (autoQRunning) { await invoke('auto_quality_cancel'); toast('Annullamento in corso…'); return; }
    closeModal();
  },
  async open() {
    const r = await dlgOpen({ multiple: true, title: 'Apri video', filters: [{ name: 'Video', extensions: VIDEO_EXT }, { name: 'Tutti i file', extensions: ['*'] }] });
    if (!r) return;
    const list = Array.isArray(r) ? r : [r];
    if (list.length === 1) await openSource(list[0]); else await batchAdd(list);
  },
  async batch() {
    const r = await dlgOpen({ multiple: true, title: 'Batch: scegli i video', filters: [{ name: 'Video', extensions: VIDEO_EXT }] });
    if (r) await batchAdd(Array.isArray(r) ? r : [r]);
  },
  async profNew() { await ACTIONS.saveTemplate(); },
  async profApply(a) {
    const t = findTpl(a.dataset.name); if (!t) return;
    S.project = await invoke('apply_template', { project: S.project, template: t });
    renderTop(); schedulePlan();
    toast('Profilo applicato: ' + t.name, 'ok');
    if (await maybeAutoCrop(S.project)) { renderPage(); schedulePlan(); }
  },
  async profDefault(a) {
    const n = a.dataset.name;
    S.settings.default_template = S.settings.default_template === n ? '' : n;
    await invoke('save_settings', { settings: S.settings });
    renderTop(); renderPage();
    toast(S.settings.default_template ? 'Profilo predefinito: ' + n : 'Profilo predefinito rimosso', 'ok');
  },
  async profDup(a) {
    const t = findTpl(a.dataset.name); if (!t) return;
    const name = await invoke('free_template_name', { name: t.name + ' (copia)' });
    await invoke('put_template', { template: { ...t, name, builtin: false }, oldName: null });
    await reloadTemplates();
    toast('Duplicato come: ' + name, 'ok');
  },
  async profEdit(a) { const t = findTpl(a.dataset.name); if (t) await profEditModal(t.name, t.name, t.description || ''); },
  async profUpdate(a) {
    const t = findTpl(a.dataset.name); if (!t) return;
    if (!(await confirmBox('Aggiorna profilo', `Sovrascrivere <b>${esc(t.name)}</b> con le impostazioni attuali (video, filtri, contenitore, audio)?`))) return;
    const nt = await invoke('template_from_project', { name: '__tmp__', project: S.project });
    nt.name = t.name; nt.description = t.description;
    // le regole audio non stanno nel progetto: si conservano quelle del profilo
    nt.audio_languages = t.audio_languages || ''; nt.audio_one_per_language = !!t.audio_one_per_language; nt.audio_keep_lossy = !!t.audio_keep_lossy;
    await invoke('put_template', { template: nt, oldName: t.name });
    await reloadTemplates();
    toast('Profilo aggiornato: ' + t.name, 'ok');
  },
  async profExport(a) {
    const t = findTpl(a.dataset.name); if (!t) return;
    const path = await dlgSave({ title: 'Esporta profilo', defaultPath: t.name.replace(/[\\/:*?"<>|]/g, '_') + '.orprofile.json', filters: [{ name: 'Profilo Steflix Studio', extensions: ['json'] }] });
    if (!path) return;
    await invoke('export_template', { template: t, path });
    toast('Profilo esportato', 'ok');
  },
  async forcedScan() {
    if (S.forcedBusy) return;
    S.forcedBusy = true; renderPage();
    toast('Analisi dei sottotitoli: viene letto tutto il file, con un film su NAS può richiedere qualche minuto…');
    try {
      const r = await invoke('forced_scan', { project: S.project });
      S.project = r.project;
      if (r.found.length) modal(`<h2>🔍 Sottotitoli forzati</h2><ul class="anom-list">${r.found.map((x) => `<li>${esc(x)}</li>`).join('')}</ul><div class="foot"><button class="btn neon" data-act="closeModal">OK</button></div>`);
      else toast('Nessuna traccia di sottotitoli forzati trovata.', 'ok');
    } catch (e) { toast(errMsg(e), 'err'); }
    S.forcedBusy = false; renderPage(); schedulePlan();
  },
  tplToken(a) {
    const i = $('#setTpl'); if (!i) return;
    const pos = i.selectionStart ?? i.value.length;
    const add = (pos > 0 && i.value[pos - 1] !== ' ' && i.value[pos - 1] !== '/' ? ' ' : '') + a.dataset.v;
    i.value = i.value.slice(0, pos) + add + i.value.slice(pos);
    i.focus(); i.setSelectionRange(pos + add.length, pos + add.length);
    tplPreviewRefresh();
  },
  tplPreset(a) { const i = $('#setTpl'); if (i) { i.value = a.dataset.v; tplPreviewRefresh(); } },
  jobQuality(a) { const j = S.jobs.find((x) => x.id === +a.dataset.id); if (j?.quality) modal(qualityModalHtml(j)); },
  jobAnom(a) { const j = S.jobs.find((x) => x.id === +a.dataset.id); if (j) modal(anomModalHtml(j)); },
  async setTheme(a) {
    const id = a.dataset.themeId;
    applyTheme(id);
    document.querySelectorAll('.theme-card').forEach((c) => c.classList.toggle('on', c.dataset.themeId === id));
    if (S.settings) { S.settings.theme = id; try { await invoke('save_settings', { settings: S.settings }); } catch (_) {} }
  },
  async setLang(a) {
    const l = a.dataset.l;
    if (S.settings) { S.settings.language = l; try { await invoke('save_settings', { settings: S.settings }); } catch (_) {} }
    i18nSetLang(l);
    renderNav(); renderTop(); renderPage(); renderSummary(); renderStatus();
  },
  async updCheck() { await updCheck(false); },
  async appUpdCheck() { await appUpdCheck(false); },
  appUpdGo() { S.tab = 'updates'; renderNav(); renderPage(); },
  async appUpdInstall() {
    const i = APPUPD.info; if (!i) return;
    if (!(await confirmBox('Aggiorna Steflix Studio', `Scaricare e installare la versione <b>${esc(i.latest)}</b>?<br><span class="muted">${i.kind === 'setup' ? 'Verrà avviato l\'installer completo: il programma si chiude e si riapre alla fine.' : 'Il programma attuale viene conservato come copia (.old) finché non riavvii; profili, impostazioni e coda restano.'}</span>`))) return;
    APPUPD.installing = true; APPUPD.error = ''; APPUPD.prog = null; renderPage();
    try {
      APPUPD.done = await invoke('app_update_install', { update: i });
    } catch (e) {
      APPUPD.error = errMsg(e);
    } finally {
      APPUPD.installing = false; renderPage();
    }
  },
  async appRestart() { await invoke('app_restart'); },
  async updOpen(a) { if (a.dataset.url) await invoke('open_path', { path: a.dataset.url, select: false }); },
  async updRun() {
    const ids = (UPD.list || []).filter((u) => UPD.sel[u.id]).map((u) => u.id);
    if (!ids.length) return;
    const names = (UPD.list || []).filter((u) => UPD.sel[u.id]).map((u) => `<b>${esc(u.label)}</b> ${esc(u.installed || '—')} → ${esc(u.latest)}`).join('<br>');
    if (!(await confirmBox('Aggiorna strumenti', `${names}<br><br><span class="muted">Viene salvata una copia delle versioni attuali; se una nuova versione non funziona, viene rimessa subito quella vecchia.</span>`))) return;
    UPD.running = true; UPD.prog = {}; renderPage();
    try {
      const res = await invoke('updates_run', { ids });
      const ok = res.filter((r) => r.ok).length, ko = res.length - ok;
      toast(ko ? `${ok} aggiornati, ${ko} non riusciti (vedi dettagli)` : `${ok} strumenti aggiornati`, ko ? 'err' : 'ok');
    } finally {
      UPD.running = false;
      S.tools = await invoke('detect_tools').catch(() => S.tools);
      await updCheck(true);
    }
  },
  async updRestore(a) {
    const b = UPD.backups.find((x) => x.name === a.dataset.name); if (!b) return;
    if (!(await confirmBox('Ripristina versione', `Rimettere <b>${esc(b.label)}</b> alla versione <b>${esc(b.version)}</b>?<br><span class="muted">La versione attuale viene a sua volta salvata tra le copie di sicurezza.</span>`))) return;
    const v = await invoke('updates_restore', { name: b.name });
    toast(`${b.label} ripristinato${v ? ' (' + v + ')' : ''}`, 'ok');
    S.tools = await invoke('detect_tools').catch(() => S.tools);
    await updCheck(true);
  },
  async profExportAll() {
    const path = await dlgSave({ title: 'Esporta tutti i profili', defaultPath: 'SteflixStudio-profili.json', filters: [{ name: 'Profili Steflix Studio', extensions: ['json'] }] });
    if (!path) return;
    const n = await invoke('export_all_templates', { path });
    toast(`${n} profili esportati`, 'ok');
  },
  async profImport() {
    const r = await dlgOpen({ multiple: true, title: 'Importa profili', filters: [{ name: 'Profili Steflix Studio', extensions: ['json'] }] });
    if (!r) return;
    const replace = S.templates.some((t) => !t.builtin)
      ? await confirmBox('Importa profili', 'Se esiste già un tuo profilo con lo stesso nome, vuoi <b>sostituirlo</b>?<br><span class="muted">Annulla = importa come copia (es. "Steflix (2)").</span>')
      : false;
    let names = [];
    for (const p of (Array.isArray(r) ? r : [r])) {
      try { names = names.concat(await invoke('import_templates', { path: p, replace })); } catch (e) { toast(baseName(p) + ': ' + errMsg(e), 'err'); }
    }
    await reloadTemplates();
    if (names.length) toast(`Importati: ${names.join(', ')}`, 'ok');
  },
  async profDelete(a) {
    const n = a.dataset.name;
    if (!(await confirmBox('Elimina profilo', `Eliminare il profilo <b>${esc(n)}</b>? L'operazione non si può annullare (se l'hai esportato puoi reimportarlo).`))) return;
    await invoke('delete_template', { name: n });
    let ch = false;
    if (S.settings.default_template === n) { S.settings.default_template = ''; ch = true; }
    if (S.settings.batch_template === n) { S.settings.batch_template = ''; ch = true; }
    if (ch) await invoke('save_settings', { settings: S.settings });
    await reloadTemplates();
    toast('Profilo eliminato', 'ok');
  },
  async openBluray() {
    const r = await dlgOpen({ directory: true, multiple: false, title: 'Scegli la cartella del Blu-ray (quella che contiene BDMV)' });
    if (r) await openSource(Array.isArray(r) ? r[0] : r);
  },
  vsAdd() {
    const k = $('#vsPreset')?.value;
    const p = VS_PRESETS.find((x) => x[0] === k);
    if (!p) { toast('Scegli prima un preset'); return; }
    const f = S.project.filters;
    f.vs_enabled = true;
    f.vs_script = ((f.vs_script || '').replace(/\s+$/, '') + '\n' + p[2] + '\n').replace(/^\n+/, '');
    renderPage(); schedulePlan();
  },
  async vsView() {
    try {
      const t = await invoke('vs_script_text', { project: S.project });
      modal(`<h2>Script VapourSynth generato</h2><pre class="mono vs-view">${esc(t)}</pre><div class="foot"><button class="btn" data-act="closeModal">Chiudi</button></div>`);
    } catch (e) { toast(errMsg(e), 'err'); }
  },
  async reprobe() { if (S.project.source) await openSource(S.project.source); },
  async loadProject() {
    const r = await dlgOpen({ multiple: false, filters: [{ name: 'Progetto Steflix Studio', extensions: ['orip', 'json'] }] });
    if (!r) return;
    S.project = await invoke('load_project', { path: r });
    S.autoOutSrc = S.project.source; S.autoOut = null;
    S.pv.img = null;
    renderTop(); renderPage(); schedulePlan();
    toast('Progetto caricato', 'ok');
  },
  async saveProject() {
    const r = await dlgSave({ defaultPath: (S.project.name || 'progetto') + '.orip', filters: [{ name: 'Progetto Steflix Studio', extensions: ['orip'] }] });
    if (!r) return;
    await invoke('save_project', { path: r, project: S.project });
    toast('Progetto salvato', 'ok');
  },
  async saveTemplate() {
    const sug = await invoke('free_template_name', { name: ENC[S.project.video.encoder].label + ' ' + S.project.video.codec.toUpperCase() + (S.project.video.encoder !== 'copy' && ENC[S.project.video.encoder]?.q ? ' ' + (ENC[S.project.video.encoder].qlabel || 'Q') + ' ' + S.project.video.quality : '') });
    await profEditModal(null, sug, '');
  },
  async enqueue() {
    if (!S.project.source) { toast('Carica prima un sorgente', 'err'); return; }
    const errs = (S.plan?.warnings || []).filter((w) => /non trovato|Nessun/i.test(w));
    if (errs.length) { toast(errs[0], 'err'); return; }
    if (await invoke('file_exists', { path: S.project.output }) && !(S.settings?.overwrite)) {
      if (!(await confirmBox('File esistente', 'Il file di output esiste già. Accodare comunque?'))) return;
    }
    await invoke('queue_add', { project: S.project });
    toast('Aggiunto alla coda: ' + baseName(S.project.output), 'ok');
  },
  async startQueue() {
    if (!S.jobs.some((j) => j.status === 'waiting')) {
      // coda vuota: accoda automaticamente il progetto corrente
      if (!S.project.source) { toast('Carica prima un video', 'err'); return; }
      const before = S.jobs.length;
      await ACTIONS.enqueue();
      const q = await invoke('queue_get');
      S.jobs = q.jobs;
      if (S.jobs.length === before) return; // accodamento annullato o fallito
    }
    await invoke('queue_start');
    toast('Codifica avviata', 'ok');
  },
  async pauseQueue() { await invoke('queue_pause', { pause: !S.paused }); },
  async stopQueue() { if (await confirmBox('Interrompi', 'Interrompere il job in corso e fermare la coda?')) await invoke('queue_stop'); },
  async stopAfter() { await invoke('queue_stop_after', { value: true }); toast('La coda si fermerà dopo il job corrente'); },
  async clearDone() { await invoke('queue_clear'); },
  async jobUp(a) { await invoke('queue_move', { id: +a.dataset.id, delta: -1 }); },
  async jobDown(a) { await invoke('queue_move', { id: +a.dataset.id, delta: 1 }); },
  async jobRemove(a) {
    const j = S.jobs.find((x) => x.id === +a.dataset.id);
    await invoke('queue_remove', { id: +a.dataset.id });
    if (j && j.status === 'done') toast(`Tolto dalla lista. Il file non è stato toccato: ${j.project.output}`, 'ok');
  },
  async jobReset(a) { await invoke('queue_reset', { id: +a.dataset.id }); },
  async jobOpen(a) { const j = S.jobs.find((x) => x.id === +a.dataset.id); if (j) await invoke('open_path', { path: j.project.output, select: true }); },
  async muxSync(a) {
    const key = a.dataset.k;
    const x = muxTrack(key); if (!x) return;
    const ref = $('#mxSyncRef')?.value; if (!ref) return;
    const [rf, rid] = ref.split(':').map(Number);
    M.sync = { key, ref, running: true, percent: 0, message: 'Preparazione…' };
    const pr = () => { const el = $('#mxProps'); if (el) el.innerHTML = muxPropsHtml(); };
    pr();
    try {
      const res = await invoke('mux_autosync', { reference: muxSyncTrack(rf, rid), target: muxSyncTrack(x.f, x.t.id) });
      M.sync.prev = { delay_ms: x.t.delay_ms || 0, stretch: x.t.stretch || '' };
      x.t.delay_ms = res.delay_ms;
      x.t.stretch = res.stretch || '';
      M.sync.result = res;
      toast(`🎯 Ritardo ${res.delay_ms > 0 ? '+' : ''}${res.delay_ms} ms applicato (affidabilità ${res.level})`, res.level === 'bassa' ? 'err' : 'ok');
    } catch (e) {
      M.sync.error = errMsg(e);
    } finally {
      M.sync.running = false;
      renderPage();
    }
  },
  muxSyncUndo(a) {
    const x = muxTrack(a.dataset.k); if (!x || !M.sync?.prev) return;
    x.t.delay_ms = M.sync.prev.delay_ms; x.t.stretch = M.sync.prev.stretch;
    M.sync = null; renderPage();
  },
  async muxAddFiles() {
    const r = await dlgOpen({ multiple: true, title: 'File da unire', filters: [{ name: 'Video, audio e sottotitoli', extensions: ['mkv', 'mka', 'mks', 'mp4', 'm4v', 'm4a', 'mov', 'm2ts', 'mts', 'ts', 'avi', 'webm', 'ac3', 'eac3', 'dts', 'thd', 'flac', 'aac', 'mp3', 'opus', 'wav', 'srt', 'ass', 'ssa', 'sup', 'idx', 'vtt', 'h264', 'h265', 'hevc', 'avc'] }, { name: 'Tutti i file', extensions: ['*'] }] });
    if (!r) return;
    for (const p of (Array.isArray(r) ? r : [r])) await muxAdd(p, false);
  },
  async muxAppend() {
    const r = await dlgOpen({ multiple: false, title: 'Parte da accodare (stesse tracce del file precedente)' });
    if (r) await muxAdd(Array.isArray(r) ? r[0] : r, true);
  },
  async muxNew() { if (await confirmBox('Svuota il multiplexer', 'Togliere tutti i file e ricominciare?')) { M.job = muxEmpty(); M.sel = ''; M.editId = null; renderPage(); } },
  muxRemove(a) { muxRemoveSource(+a.dataset.f); renderPage(); },
  muxMove(a) {
    const o = M.job.order, i = o.indexOf(a.dataset.k), j2 = i + +a.dataset.d;
    if (i < 0 || j2 < 0 || j2 >= o.length) return;
    [o[i], o[j2]] = [o[j2], o[i]];
    renderPage();
  },
  async muxPickOut() {
    const p = await dlgSave({ title: 'File di destinazione', defaultPath: M.job.output || 'film_mux.mkv', filters: [{ name: 'Matroska', extensions: ['mkv', 'mka', 'mks', 'webm'] }] });
    if (p) { M.job.output = p; renderPage(); }
  },
  async muxPickChap() {
    const p = await dlgOpen({ multiple: false, title: 'File dei capitoli', filters: [{ name: 'Capitoli', extensions: ['xml', 'txt'] }] });
    if (p) { M.job.chapters_file = Array.isArray(p) ? p[0] : p; renderPage(); }
  },
  async muxAttAdd() {
    const r = await dlgOpen({ multiple: true, title: 'File da allegare' });
    if (!r) return;
    for (const p of (Array.isArray(r) ? r : [r])) M.job.attachments.push({ path: p, name: '', mime: '', description: '' });
    renderPage();
  },
  muxAttDel(a) { M.job.attachments.splice(+a.dataset.i, 1); renderPage(); },
  async muxEnqueue() {
    if (!(await muxCheckBeforeQueue())) return false;
    await invoke('queue_add', { project: muxProject() });
    toast('Aggiunto alla coda: ' + baseName(M.job.output), 'ok');
    return true;
  },
  async muxEnqueueStart() {
    if (!(await ACTIONS.muxEnqueue())) return;
    if (!S.running) await invoke('queue_start');
    S.tab = 'queue'; renderNav(); renderPage();
  },
  async muxUpdateJob() {
    if (!(await muxCheckBeforeQueue())) return;
    await invoke('queue_update', { id: M.editId, project: muxProject() });
    toast('Job #' + M.editId + ' aggiornato', 'ok');
    M.editId = null; renderPage();
  },
  async jobEdit(a) {
    const j = S.jobs.find((x) => x.id === +a.dataset.id);
    if (!j) return;
    if (j.project.mux) {
      M.job = JSON.parse(JSON.stringify(j.project.mux)); M.editId = j.id; M.sel = '';
      S.tab = 'mux'; renderNav(); renderPage();
      return;
    }
    S.project = JSON.parse(JSON.stringify(j.project));
    S.editingJob = j.id;
    S.tab = 'video';
    renderNav(); renderTop(); renderPage(); schedulePlan();
    toast('Progetto del job caricato nell\'editor. Modifica e premi “Aggiungi alla coda” per un nuovo job.');
  },
  async jobLog(a) {
    const id = +a.dataset.id;
    const txt = await invoke('job_log', { id });
    S.logModal = id;
    modal(`<h2>Log job #${id}</h2><div class="live-log" id="modalLog" style="height:60vh">${esc(txt || (S.logs[id] || []).join('\n') || 'Nessun log')}</div><div class="foot"><button class="btn" data-act="closeModal">Chiudi</button></div>`);
    const l = $('#modalLog'); l.scrollTop = l.scrollHeight;
  },
  async jobCmds(a) {
    const j = S.jobs.find((x) => x.id === +a.dataset.id);
    modal(`<h2>Comandi · ${esc(j.name)}</h2>${j.warnings.map((w) => `<div class="warn">⚠ ${esc(w)}</div>`).join('')}${j.commands.map((c) => `<div class="cmd">${esc(c)}</div>`).join('')}<div class="foot"><button class="btn" data-act="closeModal">Chiudi</button></div>`);
  },
  closeModal() { closeModal(); },
  async copyCmds() { await navigator.clipboard.writeText((S.plan?.commands || []).join('\n\n')); toast('Comandi copiati'); },
  pvMode(a) { S.pv.filtered = a.dataset.v === '1'; loadPreview(); },
  pvRefresh() { loadPreview(); },
  async autocrop() {
    toast('Autocrop in corso…');
    const c = await invoke('autocrop', { project: S.project });
    Object.assign(S.project.filters.crop, c, { enabled: c.left + c.right + c.top + c.bottom > 0 });
    toast(S.project.filters.crop.enabled ? `Bordi trovati: ${c.left}/${c.top}/${c.right}/${c.bottom}` : 'Nessun bordo nero trovato', 'ok');
    S.pv.filtered = false;
    renderPage(); schedulePlan(); loadPreview();
  },
  setGrain(a) {
    const v = S.project.video; v.options = v.options || {};
    const val = a.dataset.v;
    if (val) { v.options['film-grain'] = val; v.options['film-grain-denoise'] = '1'; } else { delete v.options['film-grain']; delete v.options['film-grain-denoise']; }
    renderPage(); schedulePlan();
  },
  rtxUpscale(a) {
    const f = S.project.filters, w = +a.dataset.w;
    if (w) { f.resize = true; f.width = w; f.height = 0; f.keep_aspect = true; f.resize_algo = 'ngx-vsr'; f.gpu_filters = true; } else { f.resize = false; f.resize_algo = 'lanczos'; }
    renderPage(); schedulePlan();
  },
  rtxHdr(a) {
    const p = S.project; p.video.options = p.video.options || {};
    if (a.dataset.v) { p.video.options['vpp-ngx-truehdr'] = 'true'; p.filters.gpu_filters = true; p.filters.tonemap = false; if ((p.video.bit_depth || 8) < 10) p.video.bit_depth = 10; } else delete p.video.options['vpp-ngx-truehdr'];
    renderPage(); schedulePlan();
  },
  resizePreset(a) {
    const f = S.project.filters;
    f.resize = true; f.width = +a.dataset.w; f.height = 0; f.keep_aspect = true;
    renderPage(); schedulePlan();
  },
  sizePreset(a) {
    const mb = +a.dataset.mb;
    const v = S.project.video, e = ENC[v.encoder];
    v.target_size_mb = mb;
    if (mb > 0 && !['vbr', 'twopass', 'cbr'].includes(v.rate)) v.rate = e.rates.includes('twopass') ? 'twopass' : (e.rates.includes('vbr') ? 'vbr' : v.rate);
    renderPage(); schedulePlan();
    toast(mb ? `Obiettivo ${mb} MB` : 'Dimensione obiettivo disattivata');
  },
  async pickOutput() {
    const ext = S.project.container;
    const r = await dlgSave({ defaultPath: S.project.output || 'output.' + ext, filters: [{ name: ext.toUpperCase(), extensions: [ext] }] });
    if (r) { S.project.output = r; renderPage(); schedulePlan(); }
  },
  async resetOutput() { S.project.output = await invoke('default_output', { project: S.project }); S.autoOut = S.project.output; S.autoOutSrc = S.project.source; renderPage(); schedulePlan(); },
  async addAudio() {
    const r = await dlgOpen({ multiple: true, filters: [{ name: 'Audio', extensions: AUDIO_EXT }] });
    if (!r) return;
    for (const path of Array.isArray(r) ? r : [r]) {
      S.project.audio.push({ enabled: true, stream_index: 0, order: 0, external_path: path, codec: 'copy', bitrate: 192, channels: 0, sample_rate: 0, language: S.settings?.default_language || 'und', title: '', delay_ms: 0, normalize: false, default: false, info: 'Esterno ' + baseName(path), src_codec: extOf(path) });
    }
    renderPage(); schedulePlan();
  },
  rmAudio(a) { S.project.audio.splice(+a.dataset.i, 1); renderPage(); schedulePlan(); },
  async addSub() {
    const r = await dlgOpen({ multiple: true, filters: [{ name: 'Sottotitoli', extensions: SUB_EXT }] });
    if (!r) return;
    for (const path of Array.isArray(r) ? r : [r]) {
      const ext = extOf(path);
      S.project.subtitles.push({ enabled: true, stream_index: 0, order: 0, external_path: path, language: S.settings?.default_language || 'und', title: '', default: false, forced: false, codec: ext, text: !['sup', 'sub', 'idx'].includes(ext), info: baseName(path) });
    }
    renderPage(); schedulePlan();
  },
  rmSub(a) { S.project.subtitles.splice(+a.dataset.i, 1); renderPage(); schedulePlan(); },
  async detectHw() {
    S.hwLoading = true; renderPage();
    try { S.hw = await invoke('detect_hw'); } finally { S.hwLoading = false; }
    renderNav(); renderPage();
  },
  async detectTools() {
    S.tools = await invoke('detect_tools');
    renderNav(); renderPage(); schedulePlan();
    toast('Strumenti rilevati', 'ok');
  },
  async pickTool(a) {
    const r = await dlgOpen({ multiple: false, filters: [{ name: 'Eseguibile', extensions: ['exe'] }, { name: 'Tutti', extensions: ['*'] }] });
    if (r) { const i = $(`[data-tool="${a.dataset.id}"]`); i.value = r; }
  },
  async pickDir(a) {
    const r = await dlgOpen({ directory: true, multiple: false });
    if (r) $('#' + a.dataset.target).value = r;
  },
  async openUrl(a) { await invoke('open_path', { path: a.dataset.url, select: false }); },
  async saveSettings() {
    const s = S.settings;
    s.tools_dir = $('#setToolsDir').value.trim();
    s.output_dir = $('#setOutDir').value.trim();
    s.temp_dir = $('#setTmpDir').value.trim();
    s.output_suffix = $('#setSuffix').value;
    s.output_template = $('#setTpl').value.trim();
    s.default_container = $('#setCont').value;
    s.priority = $('#setPrio').value;
    s.default_language = $('#setLang').value.trim() || 'und';
    s.keep_temp = $('#setKeep').checked;
    s.quality_report = $('#setQReport').checked;
    s.overwrite = $('#setOver').checked;
    s.parallel_jobs = Math.max(1, Math.min(8, parseInt($('#setPar').value, 10) || 1));
    s.nvenc_safe_mode = $('#setSafe').checked;
    if ($('#setUiLang')) { s.language = $('#setUiLang').value; i18nSetLang(s.language); }
    if ($('#setUpdRepo')) {
      s.update_repo = $('#setUpdRepo').value.trim();
      s.update_token = $('#setUpdToken').value.trim();
      s.update_auto = $('#setUpdAuto').checked;
    }
    if ($('#setAiOn')) {
      s.ai_enabled = $('#setAiOn').checked;
      s.ai_llm_url = $('#setAiUrl').value.trim();
      s.ai_llm_model = $('#setAiModel').value.trim();
      s.ai_audio_url = $('#setAiAudioUrl').value.trim();
      s.ai_audio_model = $('#setAiAudioModel').value.trim();
    }
    s.tool_paths = {};
    $$('[data-tool]').forEach((i) => { if (i.value.trim()) s.tool_paths[i.dataset.tool] = i.value.trim(); });
    await invoke('save_settings', { settings: s });
    S.tools = await invoke('detect_tools');
    renderNav(); renderPage(); schedulePlan();
    toast('Impostazioni salvate', 'ok');
    aiRefresh();
  },
  aiScan() { aiRefresh(true); },
  async aiTest() {
    toast(tr('Domanda di prova all\'IA…'));
    try { toast('✔ ' + await invoke('ai_test'), 'ok'); } catch (e) { toast(String(e), 'err'); }
  },
  async aiExplain(a) {
    const id = +a.dataset.id;
    const j = S.jobs.find((x) => x.id === id);
    modal(`<h2>🤖 ${tr('Spiega con IA')} · <span data-noi18n>${esc(j?.name || '#' + id)}</span></h2><div class="ai-answer" id="aiAns"><span class="muted">${tr('L\'IA sta leggendo il log… (può richiedere qualche decina di secondi)')}</span></div><div class="foot"><button class="btn ghost" data-act="jobLog" data-id="${id}">Apri il log</button><button class="btn neon" data-act="closeModal">Chiudi</button></div>`);
    try {
      const r = await invoke('ai_explain_job', { id, uiLang: I18N.lang || 'it' });
      const el = $('#aiAns'); if (el) el.innerHTML = `<div data-noi18n style="white-space:pre-wrap">${esc(r)}</div><p class="hint">${tr('Risposta di')} <span data-noi18n>${esc(S.ai?.llm?.name || '')} · ${esc(S.ai?.llm?.model || '')}</span> — ${tr('è un suggerimento, controllalo.')}</p>`;
    } catch (e) { const el = $('#aiAns'); if (el) el.innerHTML = `<div class="err">${esc(String(e))}</div>`; }
  },
  async aiLang(a) {
    const i = +a.dataset.i;
    const p = S.project, t = p.audio[i];
    S.aiLangBusy = i; renderPage();
    try {
      const r = await invoke('ai_track_language', { path: p.source, audioOrder: t.order, duration: p.media?.duration || 0 });
      if (r.language) {
        t.language = r.language;
        toast(`Traccia ${i + 1}: lingua ${r.language}${r.sample ? ' · «' + r.sample.slice(0, 60) + '…»' : ''}`, 'ok');
      } else toast(`Traccia ${i + 1}: lingua non riconosciuta${r.sample ? ' · «' + r.sample.slice(0, 60) + '»' : ''}`);
    } catch (e) { toast(String(e), 'err'); }
    S.aiLangBusy = null; renderPage(); schedulePlan();
  },
};

$('#tplSelect').addEventListener('change', async (e) => {
  const i = e.target.value;
  if (i === '') return;
  if (i === 'manage') { e.target.value = ''; S.tab = 'profiles'; renderNav(); renderPage(); return; }
  const t = S.templates[+i];
  S.project = await invoke('apply_template', { project: S.project, template: t });
  e.target.value = '';
  renderTop(); renderPage(); schedulePlan();
  toast('Profilo applicato: ' + t.name, 'ok');
  if (await maybeAutoCrop(S.project)) { renderPage(); schedulePlan(); }
});



// ─────────────────────────── multiplexer (mkvmerge) ───────────────────────────

const M = { job: null, sel: '', preview: null, editId: null, loading: 0, sync: null };
function muxEmpty() { return { sources: [], order: [], output: '', title: '', chapters_file: '', chapter_language: '', attachments: [], split: '', split_value: '', extra: '' }; }
const MUX_COLORS = ['var(--cyan)', 'var(--mag)', 'var(--lime)', 'var(--amber)', 'var(--vio)', 'var(--red)'];
const muxLetter = (i) => String.fromCharCode(65 + (i % 26));
const muxBadge = (i) => `<span class="mx-badge" style="--c:${MUX_COLORS[i % MUX_COLORS.length]}">${muxLetter(i)}</span>`;
const KIND_IC = { video: '▣', audio: '♪', subtitles: '✎' };
const KIND_LBL = { video: 'Video', audio: 'Audio', subtitles: 'Sottotitoli' };

function muxTrack(key) {
  const [f, id] = key.split(':').map(Number);
  const src = M.job.sources[f];
  const ti = src ? src.tracks.findIndex((t) => t.id === id) : -1;
  return ti < 0 ? null : { f, ti, t: src.tracks[ti], src };
}

/// l'ordine contiene tutte e sole le tracce dei file non accodati
function muxFixOrder() {
  const keys = [];
  M.job.sources.forEach((s, f) => { if (!s.append) s.tracks.forEach((t) => keys.push(f + ':' + t.id)); });
  M.job.order = M.job.order.filter((k) => keys.includes(k));
  keys.forEach((k) => { if (!M.job.order.includes(k)) M.job.order.push(k); });
}

async function muxAdd(path, append) {
  M.job = M.job || muxEmpty();
  if (M.job.sources.some((s) => s.path === path)) { toast('File già presente: ' + baseName(path)); return; }
  if (append && !M.job.sources.length) append = false;
  M.loading++; if (S.tab === 'mux') renderPage();
  try {
    const src = await invoke('mux_identify', { path, first: !M.job.sources.length });
    src.append = !!append;
    M.job.sources.push(src);
    const f = M.job.sources.length - 1;
    if (!append) {
      // un solo "predefinito" per tipo: se esiste già, le nuove tracce non lo sono
      for (const t of src.tracks) {
        if (t.default && f > 0 && M.job.sources.slice(0, f).some((x) => !x.append && x.tracks.some((y) => y.copy && y.kind === t.kind && y.default))) t.default = false;
      }
      if (!M.sel && src.tracks.length) M.sel = f + ':' + src.tracks[0].id;
    }
    if (!M.job.output) {
      const dir = path.slice(0, Math.max(path.lastIndexOf('\\'), path.lastIndexOf('/')) + 1);
      const stem = baseName(path).replace(/\.[^.]+$/, '');
      M.job.output = (S.settings?.output_dir ? S.settings.output_dir.replace(/[\\/]$/, '') + '\\' : dir) + stem + '_mux.mkv';
    }
    if (!M.job.title && src.title) M.job.title = src.title;
    muxFixOrder();
  } catch (err) {
    toast(baseName(path) + ': ' + errMsg(err), 'err');
  } finally {
    M.loading--;
    if (S.tab === 'mux') renderPage();
  }
}

function muxRemoveSource(f) {
  M.job.sources.splice(f, 1);
  if (M.job.sources[0]) M.job.sources[0].append = false;
  M.job.order = M.job.order.filter((k) => +k.split(':')[0] !== f).map((k) => { const [a, b] = k.split(':').map(Number); return (a > f ? a - 1 : a) + ':' + b; });
  if (M.sel && +M.sel.split(':')[0] === f) M.sel = '';
  muxFixOrder();
}

function muxRowHtml(key, i) {
  const x = muxTrack(key); if (!x) return '';
  const { f, ti, t } = x;
  const P = `sources.${f}.tracks.${ti}`;
  return `<tr class="${t.copy ? '' : 'off'} ${M.sel === key ? 'sel' : ''}" data-mxsel="${key}">
    <td style="width:28px"><input type="checkbox" data-mx="${P}.copy" ${t.copy ? 'checked' : ''}></td>
    <td style="width:52px;white-space:nowrap"><button class="btn sm ghost mx-mv" data-act="muxMove" data-k="${key}" data-d="-1" ${i ? '' : 'disabled'}>▲</button><button class="btn sm ghost mx-mv" data-act="muxMove" data-k="${key}" data-d="1" ${i < M.job.order.length - 1 ? '' : 'disabled'}>▼</button></td>
    <td style="width:30px">${muxBadge(f)}</td>
    <td><span class="mx-kind ${t.kind}">${KIND_IC[t.kind]} ${KIND_LBL[t.kind]}</span><div class="muted" style="font-size:10.5px">ID ${t.id}</div></td>
    <td><b>${esc(t.codec)}</b><div class="muted" style="font-size:11px">${esc(t.info)}</div></td>
    <td style="width:86px"><input data-mx="${P}.language" value="${esc(t.language)}" list="mxLangs" class="mono"></td>
    <td><input data-mx="${P}.name" value="${esc(t.name)}" placeholder="nome traccia"></td>
    <td style="width:52px;text-align:center"><input type="checkbox" data-mx="${P}.default" ${t.default ? 'checked' : ''} title="Traccia predefinita"></td>
    <td style="width:52px;text-align:center"><input type="checkbox" data-mx="${P}.forced" ${t.forced ? 'checked' : ''} title="Visualizzazione forzata"></td>
    <td style="width:90px"><input type="number" step="1" data-mx="${P}.delay_ms" data-t="int" value="${t.delay_ms || 0}" title="Ritardo in ms (negativo = anticipa)"></td>
  </tr>`;
}

function muxPropsHtml() {
  const x = M.sel && muxTrack(M.sel);
  if (!x || x.src.append) return '<p class="muted">Clicca una traccia per vederne tutte le proprietà.</p>';
  const { f, ti, t } = x;
  const P = `sources.${f}.tracks.${ti}`;
  const chk = (k, l) => `<label class="inline mx-flag"><input type="checkbox" data-mx="${P}.${k}" ${t[k] ? 'checked' : ''}> ${l}</label>`;
  return `<div class="mx-props-h">${muxBadge(f)} <b>${KIND_LBL[t.kind]} · ${esc(t.codec)}</b> <span class="muted">ID ${t.id} · ${esc(t.codec_id)} · originale: ${esc(t.orig_language)}${t.orig_name ? ' «' + esc(t.orig_name) + '»' : ''}</span></div>
    <div class="mx-flags">${chk('enabled', 'Traccia abilitata')}${chk('hearing_impaired', 'Non udenti')}${chk('visual_impaired', 'Ipovedenti')}${chk('text_descriptions', 'Descrizione testo')}${chk('original', 'Lingua originale')}${chk('commentary', 'Commento')}</div>
    ${t.kind === 'audio' ? muxSyncHtml(f, t) : ''}
    <div class="grid g3" style="margin-top:10px">
      ${field('Ritardo (ms)', `<input type="number" data-mx="${P}.delay_ms" data-t="int" value="${t.delay_ms || 0}"><span class="hint">positivo = la traccia parte dopo, negativo = prima</span>`)}
      ${field('Ridimensionamento tempo', `<input data-mx="${P}.stretch" value="${esc(t.stretch)}" placeholder="es. 25/23.976"><span class="hint">per audio PAL↔film; vuoto = nessuno</span>`)}
      ${field('Compressione', `<select data-mx="${P}.compression">${[['', 'Automatica'], ['none', 'Nessuna'], ['zlib', 'zlib']].map(([v, l]) => opt(v, l, t.compression)).join('')}</select>`)}
      ${t.kind === 'video' ? `
      ${field('FPS / durata predefinita', `<input data-mx="${P}.fps" value="${esc(t.fps)}" placeholder="es. 24000/1001"><span class="hint">vuoto = invariato</span>`)}
      ${field('Rapporto d\'aspetto', `<input data-mx="${P}.aspect" value="${esc(t.aspect)}" placeholder="es. 16/9 o 2.39"><span class="hint">solo visualizzazione</span>`)}
      ${field('Ritaglio (sin,alto,des,basso)', `<input data-mx="${P}.crop" value="${esc(t.crop)}" placeholder="es. 0,140,0,140"><span class="hint">indicato al lettore, non ricodifica</span>`)}` : ''}
    </div>`;
}


// ── sincronizzazione automatica dell'audio ──
/// tracce audio di riferimento possibili: quelle degli altri file (non accodati); prima quelle del file del video scelto
function muxSyncRefs(f) {
  const j = M.job, out = [];
  const vf = j.sources.findIndex((s) => !s.append && s.tracks.some((t) => t.kind === 'video' && t.copy));
  j.sources.forEach((s, i) => {
    if (i === f || s.append) return;
    s.tracks.filter((t) => t.kind === 'audio').forEach((t) => out.push({ key: i + ':' + t.id, f: i, t, video: i === vf }));
  });
  out.sort((a, b) => (b.video - a.video) || (b.t.copy - a.t.copy) || (a.f - b.f));
  return out;
}
function muxSyncTrack(f, id) {
  const s = M.job.sources[f];
  const audio = s.tracks.filter((t) => t.kind === 'audio');
  return { path: s.path, audio_index: Math.max(0, audio.findIndex((t) => t.id === id)), duration: s.duration || 0 };
}
function muxSyncHtml(f, t) {
  const key = f + ':' + t.id;
  const refs = muxSyncRefs(f);
  const st = M.sync && M.sync.key === key ? M.sync : null;
  if (!refs.length) return `<div class="mx-sync"><b>🎯 Sincronizzazione automatica</b> <span class="muted">· serve un altro file con una traccia audio da usare come riferimento.</span></div>`;
  const refSel = (st && st.ref) || refs[0].key;
  const res = st && st.result;
  const lvl = res ? { alta: 'g', media: 'a', bassa: 'r' }[res.level] || '' : '';
  return `<div class="mx-sync">
    <div class="mx-sync-h"><b>🎯 Sincronizzazione automatica</b>
      <span class="muted">confronta musica ed effetti con una traccia di riferimento e calcola ritardo e velocità</span></div>
    <div class="inline" style="gap:8px;margin-top:8px;flex-wrap:wrap">
      <label class="muted" style="font-size:12px">Riferimento</label>
      <select id="mxSyncRef" data-noi18n-value ${st && st.running ? 'disabled' : ''}>${refs.map((r) => `<option value="${r.key}" ${r.key === refSel ? 'selected' : ''}>${muxLetter(r.f)} · ID ${r.t.id} · ${esc(r.t.language)} · ${esc(r.t.codec)}${r.t.name ? ' · ' + esc(r.t.name) : ''}${r.video ? ' ★' : ''}</option>`).join('')}</select>
      <button class="btn sm neon" data-act="muxSync" data-k="${key}" ${st && st.running ? 'disabled' : ''}>${st && st.running ? '⟳ Analisi…' : '🎯 Sincronizza automaticamente'}</button>
      ${res && st.prev ? `<button class="btn sm ghost" data-act="muxSyncUndo" data-k="${key}">↺ Annulla</button>` : ''}
    </div>
    ${st && st.running ? `<div class="upd-prog" style="margin-top:8px"><div class="bar" style="flex-basis:220px"><i style="width:${Math.max(3, st.percent || 0)}%"></i></div><span>${esc(st.message || '')}</span></div>` : ''}
    ${st && st.error ? `<div class="err-line" style="margin:8px 0 0">✕ ${esc(st.error)}</div>` : ''}
    ${res ? `<div class="mx-sync-res">
      <div>✔ Ritardo applicato: <b class="mono">${res.delay_ms > 0 ? '+' : ''}${res.delay_ms} ms</b>${res.stretch ? ` · ridimensionamento tempo <b class="mono">${esc(res.stretch)}</b>` : ''} · affidabilità <span class="chip ${lvl}">${esc(res.level)}</span></div>
      ${res.note ? `<div class="muted" style="margin-top:3px">${esc(res.note)}</div>` : ''}
      <div class="mx-sync-pts">${res.points.map((p) => `<span class="${p.ok ? '' : 'off'}">${fmtDur(p.at)} → ${p.ok ? (p.offset_ms > 0 ? '+' : '') + Math.round(p.offset_ms) + ' ms' : '—'}</span>`).join('')}</div>
    </div>` : ''}
  </div>`;
}
listen('muxsync', (ev) => {
  if (!M.sync || !M.sync.running) return;
  M.sync.percent = ev.payload.percent; M.sync.message = ev.payload.message;
  const pr = $('#mxProps'); if (pr && S.tab === 'mux') pr.innerHTML = muxPropsHtml();
});

function pgMux() {
  M.job = M.job || muxEmpty();
  const j = M.job;
  const srcRows = j.sources.map((s, f) => `<tr>
      <td style="width:30px">${muxBadge(f)}</td>
      <td><b>${esc(baseName(s.path))}</b>${s.append ? ' <span class="chip a">accodato a ' + muxLetter(f - 1) + '</span>' : ''}<div class="muted mono" style="font-size:10.5px">${esc(s.path)}</div></td>
      <td>${esc(s.container)}</td><td class="mono">${fmtDur(s.duration)}</td><td>${fmtBytes(s.size)}</td>
      <td style="font-size:11.5px">${s.tracks.filter((t) => t.kind === 'video').length} V · ${s.tracks.filter((t) => t.kind === 'audio').length} A · ${s.tracks.filter((t) => t.kind === 'subtitles').length} S</td>
      <td style="white-space:nowrap;font-size:12px">
        <label class="inline" title="${s.chapters} capitoli"><input type="checkbox" data-mx="sources.${f}.keep_chapters" ${s.keep_chapters ? 'checked' : ''} ${s.chapters ? '' : 'disabled'}> Capitoli (${s.chapters})</label>
        <label class="inline" title="tag globali"><input type="checkbox" data-mx="sources.${f}.keep_tags" ${s.keep_tags ? 'checked' : ''} ${s.global_tags ? '' : 'disabled'}> Tag</label></td>
      <td style="width:36px"><button class="btn sm danger" data-act="muxRemove" data-f="${f}">✕</button></td></tr>`).join('');
  const srcAtt = j.sources.flatMap((s, f) => s.attachments.map((a, ai) => `<tr class="${a.copy ? '' : 'off'}"><td style="width:28px"><input type="checkbox" data-mx="sources.${f}.attachments.${ai}.copy" ${a.copy ? 'checked' : ''}></td><td style="width:30px">${muxBadge(f)}</td><td>${esc(a.file_name)}</td><td class="muted">${esc(a.mime)}</td><td>${fmtBytes(a.size)}</td><td></td></tr>`)).join('');
  const extAtt = j.attachments.map((a, i) => `<tr><td></td><td style="width:30px"><span class="mx-badge" style="--c:#aaa">+</span></td><td><input data-mx="attachments.${i}.name" value="${esc(a.name)}" placeholder="${esc(baseName(a.path))}"></td><td><input data-mx="attachments.${i}.mime" value="${esc(a.mime)}" placeholder="automatico"></td><td><input data-mx="attachments.${i}.description" value="${esc(a.description)}" placeholder="descrizione"></td><td style="width:36px"><button class="btn sm danger" data-act="muxAttDel" data-i="${i}">✕</button></td></tr>`).join('');
  const nSel = j.sources.filter((s) => !s.append).reduce((n, s) => n + s.tracks.filter((t) => t.copy).length, 0);
  return `<h1 class="ptitle">Multi<span class="acc">plexer</span></h1>
  <p class="psub">Unisce in un unico MKV tracce prese da file diversi, senza ricodificare (mkvmerge di MKVToolNix). Esempio: il video migliore da un file e l'audio italiano da un altro. Trascina qui i file o usa i pulsanti.</p>
  ${M.editId ? `<div class="warn-line">✎ Stai modificando il job #${M.editId} della coda.</div>` : ''}
  <div class="card"><h3>File sorgenti <span class="muted" style="font-weight:400">(${j.sources.length})</span>
    <span class="right"><button class="btn sm neon" data-act="muxAddFiles">＋ Aggiungi file</button> <button class="btn sm" data-act="muxAppend" ${j.sources.length ? '' : 'disabled'} title="Seconda parte dello stesso film (es. CD2): le tracce vengono messe in coda a quelle del file precedente">⊕ Accoda una parte</button> <button class="btn sm ghost" data-act="muxNew" ${j.sources.length ? '' : 'disabled'}>🗑 Svuota</button></span></h3>
    ${M.loading ? '<div class="spinner"></div>' : ''}
    ${j.sources.length ? `<table class="t"><tr><th></th><th>File</th><th>Contenitore</th><th>Durata</th><th>Dimensione</th><th>Tracce</th><th>Mantieni</th><th></th></tr>${srcRows}</table>`
      : '<div class="dropzone" data-act="muxAddFiles"><div class="big">⧉</div><h2>Trascina qui i file da unire</h2><p>MKV, MP4, M2TS, AVI, file audio e sottotitoli · il primo file è la base</p></div>'}
  </div>
  ${j.sources.length ? `
  <div class="card"><h3>Tracce, capitoli e tag <span class="muted" style="font-weight:400">(${nSel} selezionate · l'ordine qui è quello del file finale)</span></h3>
    <datalist id="mxLangs">${LANGS.map((l) => `<option value="${l}">`).join('')}</datalist>
    <table class="t mx-tracks"><tr><th></th><th>Ordine</th><th>File</th><th>Tipo</th><th>Codec</th><th>Lingua</th><th>Nome</th><th>Pred.</th><th>Forz.</th><th>Ritardo ms</th></tr>
      ${j.order.map(muxRowHtml).join('')}</table>
  </div>
  <div class="card"><h3>Proprietà della traccia</h3><div id="mxProps">${muxPropsHtml()}</div></div>
  <div class="card"><h3>Destinazione</h3>
    <div class="grid g2">
      ${field('File di destinazione', `<div class="inline"><input data-mx="output" value="${esc(j.output)}" class="mono"><button class="btn" data-act="muxPickOut">…</button></div>`)}
      ${field('Titolo del file', `<input data-mx="title" value="${esc(j.title)}" placeholder="titolo mostrato dai lettori">`)}
      ${field('Capitoli da file esterno (XML/OGM)', `<div class="inline"><input data-mx="chapters_file" value="${esc(j.chapters_file)}" class="mono" placeholder="nessuno"><button class="btn" data-act="muxPickChap">…</button></div><span class="hint">se lo usi, togli la spunta "Capitoli" ai file sorgenti</span>`)}
      ${field('Lingua dei capitoli', `<input data-mx="chapter_language" value="${esc(j.chapter_language)}" list="mxLangs" placeholder="automatica">`)}
      ${field('Dividi il file', `<select data-mx="split">${[['', 'No'], ['size', 'Per dimensione'], ['duration', 'Per durata'], ['chapters', 'Ai capitoli']].map(([v, l]) => opt(v, l, j.split)).join('')}</select>`)}
      ${j.split ? field(j.split === 'size' ? 'Dimensione di ogni parte' : j.split === 'duration' ? 'Durata di ogni parte' : 'Capitoli (es. all oppure 3,7)', `<input data-mx="split_value" value="${esc(j.split_value)}" placeholder="${j.split === 'size' ? 'es. 4G' : j.split === 'duration' ? 'es. 01:30:00' : 'all'}">`) : '<div></div>'}
      ${field('Opzioni aggiuntive di mkvmerge', `<input data-mx="extra" value="${esc(j.extra)}" class="mono" placeholder="per esperti">`, 'span2')}
    </div>
  </div>
  <div class="card"><h3>Allegati <span class="right"><button class="btn sm" data-act="muxAttAdd">＋ Aggiungi allegato</button></span></h3>
    ${srcAtt || extAtt ? `<table class="t"><tr><th></th><th></th><th>Nome</th><th>Tipo</th><th></th><th></th></tr>${srcAtt}${extAtt}</table>` : '<p class="muted">Nessun allegato (font dei sottotitoli, copertine…).</p>'}
  </div>
  <div class="card"><h3>Riga di comando</h3><div id="mxPrev"></div>
    <div class="inline" style="justify-content:flex-end;margin-top:12px;gap:8px">
      ${M.editId ? `<button class="btn" data-act="muxUpdateJob">✎ Aggiorna job #${M.editId}</button>` : ''}
      <button class="btn neon" data-act="muxEnqueue">⚡ Aggiungi alla coda</button>
      <button class="btn neon-m" data-act="muxEnqueueStart">▶ Accoda e avvia</button>
    </div>
  </div>` : ''}`;
}

let muxPrevT = null;
function muxPreviewSoon() {
  clearTimeout(muxPrevT);
  muxPrevT = setTimeout(async () => {
    if (S.tab !== 'mux' || !M.job?.sources.length) return;
    try { M.preview = await invoke('mux_preview', { job: M.job }); } catch (e) { M.preview = { command: '', warnings: [], error: errMsg(e) }; }
    const el = $('#mxPrev'); if (!el) return;
    const p = M.preview;
    el.innerHTML = `${p.error ? `<div class="err-line">✕ ${esc(p.error)}</div>` : ''}${(p.warnings || []).map((w) => `<div class="warn-line">⚠ ${esc(w)}</div>`).join('')}
      ${p.command ? `<pre class="out mx-cmd">${esc(p.command)}</pre>` : ''}`;
  }, 250);
}

function muxProject() {
  const j = M.job;
  const np = defaultProject();
  np.name = (j.title || baseName(j.output).replace(/\.[^.]+$/, '')).trim();
  np.source = j.sources[0]?.path || '';
  np.output = j.output;
  np.container = 'mkv';
  np.mux = JSON.parse(JSON.stringify(j));
  return np;
}

async function muxCheckBeforeQueue() {
  await new Promise((r) => { clearTimeout(muxPrevT); r(); });
  const p = await invoke('mux_preview', { job: M.job });
  M.preview = p;
  if (p.error) { toast(p.error, 'err'); muxPreviewSoon(); return false; }
  const serious = (p.warnings || []).filter((w) => !/sovrascritto/.test(w));
  if (serious.length && !(await confirmBox('Controlla prima di procedere', serious.map(esc).join('<br><br>') + '<br><br>Procedere comunque?'))) return false;
  return true;
}

// clic su una riga di traccia = la seleziona (senza disturbare i campi)
document.addEventListener('click', (e) => {
  const tr = e.target.closest?.('[data-mxsel]');
  if (!tr || e.target.closest('input,select,button')) return;
  M.sel = tr.dataset.mxsel;
  $$('[data-mxsel]').forEach((r) => r.classList.toggle('sel', r.dataset.mxsel === M.sel));
  const pr = $('#mxProps'); if (pr) pr.innerHTML = muxPropsHtml();
});

function muxSetFromInput(el, rerender) {
  if (!M.job) return;
  let v = el.type === 'checkbox' ? el.checked : el.value;
  if (el.dataset.t === 'int') v = parseInt(v, 10) || 0;
  set(M.job, el.dataset.mx, v);
  // una sola traccia predefinita per tipo
  const m = el.dataset.mx.match(/^sources\.(\d+)\.tracks\.(\d+)\.default$/);
  if (m && v) {
    const kind = M.job.sources[+m[1]].tracks[+m[2]].kind;
    M.job.sources.forEach((s, f) => s.tracks.forEach((t, ti) => { if (t.kind === kind && !(f === +m[1] && ti === +m[2])) t.default = false; }));
  }
  if (el.dataset.mx === 'split' && !v) M.job.split_value = '';
  if (rerender) renderPage(); else muxPreviewSoon();
}
document.addEventListener('input', (e) => { if (e.target?.dataset?.mx && e.target.type !== 'checkbox' && e.target.tagName !== 'SELECT') muxSetFromInput(e.target, false); });
document.addEventListener('change', (e) => { if (e.target?.dataset?.mx && (e.target.type === 'checkbox' || e.target.tagName === 'SELECT')) muxSetFromInput(e.target, true); });

// ─────────────────────────── aggiornamenti codec e plugin ───────────────────────────

const UPD = { list: null, checking: false, running: false, sel: {}, prog: {}, backups: [], checked: 0 };
const UPD_STATUS = {
  aggiornato: ['g', '✓ aggiornato'],
  disponibile: ['m', '⬆ nuova versione'],
  assente: ['a', '＋ non installato'],
  manuale: ['v', '✋ manuale'],
  errore: ['r', '⚠ errore'],
};
function updCount() { return (UPD.list || []).filter((u) => u.status === 'disponibile').length + (APPUPD.info?.newer ? 1 : 0); }

// ── aggiornamento del programma ──
const APPUPD = { info: null, checking: false, installing: false, prog: null, error: '', done: '' };
function appUpdCard() {
  const a = APPUPD, i = a.info;
  const cur = S.info?.version || '';
  let body;
  if (a.done === 'riavvia') {
    body = `<div class="appupd-ok">✔ Steflix Studio ${esc(i?.latest || '')} è installato. Riavvia per usare la nuova versione.</div>
      <div class="inline" style="justify-content:flex-end;margin-top:10px"><button class="btn neon-m" data-act="appRestart" ${S.running ? 'disabled' : ''}>↻ Riavvia ora</button></div>`;
  } else if (a.installing) {
    const p = a.prog || { percent: -1, message: 'Preparazione…' };
    body = `<div class="upd-prog" style="margin-top:4px"><div class="bar" style="flex-basis:260px"><i style="width:${p.percent >= 0 ? p.percent : 100}%" class="${p.percent < 0 ? 'indet' : ''}"></i></div><span>${esc(p.message)}</span></div>`;
  } else if (i && i.newer) {
    body = `<div class="appupd-new">⬆ È disponibile la versione <b>${esc(i.latest)}</b>${i.published ? ' del ' + esc(i.published) : ''} (in uso: ${esc(cur)}).</div>
      ${i.notes ? `<div class="appupd-notes">${esc(i.notes)}</div>` : ''}
      ${i.asset ? `<p class="muted" style="margin:8px 0 0">Pacchetto: <span class="mono">${esc(i.asset)}</span>${i.size ? ' · ' + fmtBytes(i.size) : ''}${i.kind === 'setup' ? ' · installer completo: il programma si chiuderà e si riaprirà alla fine' : ''}${i.sha256 ? ' · controllo SHA-256' : ''}</p>` : '<p class="warn-line">Questa versione non ha il pacchetto di aggiornamento allegato.</p>'}
      <div class="inline" style="justify-content:flex-end;margin-top:10px;gap:8px">${i.html_url ? `<button class="btn ghost" data-act="openUrl" data-url="${esc(i.html_url)}">Apri su GitHub ↗</button>` : ''}<button class="btn neon" data-act="appUpdInstall" ${i.asset && !S.running ? '' : 'disabled'}>⬆ Scarica e installa</button></div>
      ${S.running ? '<p class="warn-line" style="margin-top:8px">⚠ Si può aggiornare solo a coda ferma.</p>' : ''}`;
  } else if (i) {
    body = `<div class="appupd-ok">✔ Stai usando l'ultima versione (${esc(cur)}).</div>`;
  } else {
    body = `<p class="muted" style="margin:0">Versione in uso: <b>${esc(cur)}</b>. Premi <b>Controlla</b> per cercare una nuova versione su GitHub (${esc(S.settings?.update_repo || '')}).</p>`;
  }
  return `<div class="card appupd"><h3><span class="mx-badge" style="--c:var(--gold, #e8b64c)">S</span>&nbsp; Steflix Studio <span class="right"><button class="btn sm" data-act="appUpdCheck" ${a.checking || a.installing ? 'disabled' : ''}>${a.checking ? '⟳ Controllo…' : '⟳ Controlla'}</button></span></h3>
    ${a.error ? `<div class="err-line">✕ ${esc(a.error)}</div>` : ''}${body}</div>`;
}
async function appUpdCheck(quiet) {
  if (APPUPD.checking || APPUPD.installing) return;
  APPUPD.checking = true; APPUPD.error = ''; if (S.tab === 'updates') renderPage();
  try {
    APPUPD.info = await invoke('app_update_check');
    if (APPUPD.info.newer) toast(`⬆ Steflix Studio ${APPUPD.info.latest} è disponibile (pagina Aggiornamenti)`, 'ok');
    else if (!quiet) toast('Steflix Studio è aggiornato', 'ok');
  } catch (e) {
    if (!quiet) APPUPD.error = errMsg(e);
  } finally {
    APPUPD.checking = false; renderNav(); if (S.tab === 'updates') renderPage();
  }
}
listen('appupdate', (ev) => { APPUPD.prog = ev.payload; if (S.tab === 'updates') renderPage(); });

function pgUpdates() {
  const busy = UPD.checking || UPD.running;
  const auto = (UPD.list || []).filter((u) => u.status !== 'manuale');
  const man = (UPD.list || []).filter((u) => u.status === 'manuale');
  const nsel = auto.filter((u) => UPD.sel[u.id]).length;
  const row = (u) => {
    const [cls, txt] = UPD_STATUS[u.status] || ['', u.status];
    const pr = UPD.prog[u.id];
    const canSel = ['disponibile', 'assente', 'aggiornato'].includes(u.status) && u.url;
    return `<tr>
      <td style="width:34px">${canSel ? `<input type="checkbox" data-upd="${esc(u.id)}" ${UPD.sel[u.id] ? 'checked' : ''} ${busy ? 'disabled' : ''}>` : ''}</td>
      <td><b>${esc(u.label)}</b>${u.asset ? `<div class="muted" style="font-size:11px">${esc(u.asset)}${u.size ? ' · ' + fmtBytes(u.size) : ''}</div>` : ''}</td>
      <td class="mono">${esc(u.installed || '—')}</td>
      <td class="mono">${esc(u.latest || '—')}</td>
      <td><span class="chip ${cls}">${txt}</span>${u.note ? `<div class="muted" style="font-size:11px;margin-top:3px">${esc(u.note)}</div>` : ''}
        ${pr ? `<div class="upd-prog"><div class="bar"><i style="width:${pr.percent >= 0 ? pr.percent : 100}%" class="${pr.percent < 0 ? 'indet' : ''}"></i></div><span class="${pr.phase === 'errore' ? 'err' : ''}">${esc(pr.message)}</span></div>` : ''}</td>
      <td style="width:40px"><button class="btn sm ghost" data-act="updOpen" data-url="${esc(u.homepage)}" title="Pagina delle versioni">↗</button></td>
    </tr>`;
  };
  return `<h1 class="ptitle">Aggiorna<span class="acc">menti</span></h1>
  ${appUpdCard()}
  <p class="psub">Controlla le nuove versioni degli encoder e degli strumenti nella cartella <b>tools</b> e li aggiorna con un clic. Prima di sostituire uno strumento ne conserva una copia di sicurezza; se la nuova versione non funziona, rimette subito quella vecchia.</p>
  <div class="card"><h3>Strumenti
    <span class="right">${UPD.checked ? `<span class="muted" style="font-weight:400;font-size:12px">controllato alle ${new Date(UPD.checked).toLocaleTimeString('it-IT', { hour: '2-digit', minute: '2-digit' })}</span> ` : ''}
    <button class="btn sm" data-act="updCheck" ${busy ? 'disabled' : ''}>${UPD.checking ? '⟳ Controllo…' : '⟳ Controlla aggiornamenti'}</button>
    <button class="btn sm neon" data-act="updRun" ${busy || !nsel || S.running ? 'disabled' : ''}>${UPD.running ? 'Aggiornamento in corso…' : `⬆ Aggiorna selezionati${nsel ? ' (' + nsel + ')' : ''}`}</button></span></h3>
    ${S.running ? '<p class="warn-line">⚠ La coda è in esecuzione: gli aggiornamenti si possono fare solo a coda ferma.</p>' : ''}
    ${UPD.list == null
      ? `<p class="muted">${UPD.checking ? 'Controllo delle versioni in corso (serve la connessione a internet)…' : 'Premi <b>⟳ Controlla aggiornamenti</b> per vedere quali strumenti hanno una nuova versione.'}</p>`
      : `<table class="t"><tr><th></th><th>Strumento</th><th>Installata</th><th>Disponibile</th><th>Stato</th><th></th></tr>${auto.map(row).join('')}</table>`}
  </div>
  ${man.length ? `<div class="card"><h3>Da aggiornare a mano</h3>
    <p class="muted" style="margin-top:0">Questi componenti non hanno un canale ufficiale affidabile, oppure vanno aggiornati tutti insieme: aprendo ↗ trovi la pagina delle versioni. Basta sostituire i file nella cartella indicata.</p>
    <table class="t"><tr><th></th><th>Componente</th><th>Installata</th><th></th><th>Note</th><th></th></tr>${man.map(row).join('')}</table></div>` : ''}
  <div class="card"><h3>Copie di sicurezza <span class="muted" style="font-weight:400">(le ultime 2 per strumento)</span></h3>
    ${UPD.backups.length ? `<table class="t"><tr><th>Strumento</th><th>Versione</th><th>Salvata il</th><th></th></tr>${UPD.backups.map((b) => `<tr><td>${esc(b.label)}</td><td class="mono">${esc(b.version)}</td><td>${esc(b.date)}</td><td style="width:130px"><button class="btn sm ghost" data-act="updRestore" data-name="${esc(b.name)}" ${busy ? 'disabled' : ''}>↺ Ripristina</button></td></tr>`).join('')}</table>`
      : '<p class="muted">Nessuna copia: verrà creata automaticamente al primo aggiornamento.</p>'}
  </div>`;
}

async function updLoadBackups() {
  try { UPD.backups = await invoke('updates_backups'); } catch (_) { UPD.backups = []; }
}

async function updCheck(quiet) {
  if (UPD.checking || UPD.running) return;
  UPD.checking = true; if (S.tab === 'updates') renderPage();
  try {
    UPD.list = await invoke('updates_check');
    UPD.checked = Date.now();
    try { localStorage.setItem('steflix.updChecked', String(UPD.checked)); } catch (_) {}
    UPD.sel = {};
    UPD.list.forEach((u) => { if (u.status === 'disponibile') UPD.sel[u.id] = true; });
    await updLoadBackups();
    const n = updCount();
    if (!quiet) toast(n ? `${n} aggiornament${n === 1 ? 'o disponibile' : 'i disponibili'}` : 'Tutti gli strumenti sono aggiornati', 'ok');
    else if (n) toast(`⟳ ${n} aggiornament${n === 1 ? 'o' : 'i'} di codec/plugin disponibil${n === 1 ? 'e' : 'i'} (pagina Aggiornamenti)`);
  } catch (err) {
    if (!quiet) toast('Controllo non riuscito: ' + errMsg(err), 'err');
  } finally {
    UPD.checking = false;
    renderNav(); if (S.tab === 'updates') renderPage();
  }
}

listen('updates', (ev) => {
  const p = ev.payload;
  UPD.prog[p.id] = p;
  if (S.tab === 'updates') renderPage();
});

document.addEventListener('change', (e) => {
  const id = e.target?.dataset?.upd;
  if (!id) return;
  UPD.sel[id] = e.target.checked;
  if (S.tab === 'updates') renderPage();
});

// ─────────────────────────── eventi coda ───────────────────────────

listen('queue', (ev) => {
  const p = ev.payload;
  if (p.kind === 'jobs') {
    const prev = new Map(S.jobs.map((j) => [j.id, j]));
    const wasRunning = S.running;
    S.jobs = p.jobs; S.running = p.running; S.paused = p.paused;
    if (prev.size !== S.jobs.length || S.jobs.some((j) => prev.get(j.id)?.status !== j.status)) queueEstimatesRefresh(true);
    S.sessionJobs = S.sessionJobs || new Set();
    for (const j of S.jobs) {
      if (j.status === 'running') S.sessionJobs.add(j.id);
      const o = prev.get(j.id);
      if (o && o.status === 'running' && j.status === 'done' && (j.anomalies || []).length) toast(`⚠ ${j.name}: completato con ${j.anomalies.length === 1 ? '1 anomalia' : j.anomalies.length + ' anomalie'} (vedi Coda)`, 'err');
      if (o && (o.anomalies || []).length < (j.anomalies || []).length && j.status === 'running') {
        const nw = j.anomalies[j.anomalies.length - 1];
        if (/bloccato|crash/i.test(nw)) toast('⚠ ' + nw, 'err');
      }
    }
    if (wasRunning && !S.running) { queueSummary(S.sessionJobs); S.sessionJobs = new Set(); }
    renderNav(); renderStatus();
    if (S.tab === 'queue') renderPage();
  } else if (p.kind === 'progress') {
    const j = S.jobs.find((x) => x.id === p.id);
    if (j) Object.assign(j, { progress: p.progress, step: p.step, step_index: p.step_index, step_count: p.step_count, fps: p.fps, eta: p.eta, elapsed: p.elapsed });
    const bar = $('#jb-' + p.id);
    if (bar) bar.style.width = p.progress.toFixed(1) + '%';
    const meta = $('#jm-' + p.id);
    if (meta && j) meta.innerHTML = `${j.project.mux ? '⧉ Multiplexer' : esc(ENC[j.project.video.encoder]?.label || '')} · ${esc(j.project.container.toUpperCase())} · ${esc(baseName(j.project.output))} · <b>${p.progress.toFixed(1)}%</b> · step ${p.step_index + 1}/${p.step_count} ${esc(p.step)} · ${p.fps ? p.fps.toFixed(1) + ' fps · ' : ''}ETA ${esc(p.eta)} · trascorso ${esc(p.elapsed)}`;
    renderStatus(p.line);
  } else if (p.kind === 'notice') {
    toast('⚠ ' + p.msg, p.level || 'err', 12000);
  } else if (p.kind === 'log') {
    const arr = (S.logs[p.id] = S.logs[p.id] || []);
    arr.push(p.line);
    if (arr.length > 600) arr.splice(0, arr.length - 600);
    const live = $('#liveLog');
    if (live) { live.textContent += (live.textContent ? '\n' : '') + p.line; live.scrollTop = live.scrollHeight; }
    if (S.logModal === p.id) { const m = $('#modalLog'); if (m) { m.textContent += '\n' + p.line; m.scrollTop = m.scrollHeight; } }
  }
});

// ─────────────────────────── Fusione versioni ───────────────────────────

const FZ = { guide: '', hd: '', busy: '', prog: null, plan: null, err: '', done: '',
  opts: { output: '', encoder: 'nvencc', quality: 20, audio_delay_ms: 0, denoise: true, keep_temp: false, tracks: [] }, sync: null, ab: null };

/// Scelte per le tracce audio della guida, ricavate dall'analisi
function fzInitTracks() {
  const a = FZ.plan?.guide?.audio || [];
  FZ.opts.tracks = a.map((t, i) => ({ order: t.order, enabled: true, language: t.language && t.language !== 'und' ? t.language : '', delay_ms: 0, default: i === 0, title: t.title || '' }));
  FZ.sync = null; FZ.ab = null;
}

function fzReviewCard() {
  const r = FZ.review;
  if (!r) return '';
  const items = r.items.map((x, k) => `<div class="fz-rv ${x.same ? '' : 'diff'}">
      <div class="fz-rv-img"><img src="data:image/jpeg;base64,${x.guide_jpg}"><img src="data:image/jpeg;base64,${x.hd_jpg}"></div>
      <div class="fz-rv-t"><label class="inline"><input type="checkbox" data-rv="${k}" ${FZ.rvSel?.[k] ? 'checked' : ''}> <b data-noi18n>${fmtClock(x.start)}</b> · ${x.duration.toFixed(1)} s</label>
      <span class="chip ${x.same ? 'g' : 'r'}">${x.same ? tr('stessa scena') : tr('diversa')}</span>
      <div class="muted" data-noi18n style="font-size:11px">${esc(x.reason)}</div></div></div>`).join('');
  const nsel = (FZ.rvSel || []).filter(Boolean).length;
  return `<div class="card"><h3>${tr('Seconda opinione IA')} <span class="muted" style="font-weight:400" data-noi18n>· ${esc(r.service)}</span><span class="right"><button class="btn sm ghost" data-act="fzReviewClose">✕</button></span></h3>
    <p class="muted" style="margin-top:0">${r.checked} ${tr('tratti HD brevi ricontrollati')} · ${r.switched} ${tr('giudicati diversi')}. ${tr('A sinistra la guida, a destra la versione HD. Le scene selezionate torneranno al video della guida.')}</p>
    ${r.items.length ? `<div class="fz-rv-grid">${items}</div>` : `<div class="empty">${tr('Nessun tratto HD breve da ricontrollare')}</div>`}
    ${r.items.length ? `<div class="inline" style="margin-top:12px"><button class="btn neon" data-act="fzReviewApply" ${nsel ? '' : 'disabled'}>${tr('Riporta alla guida le scene selezionate')} (${nsel})</button></div>` : ''}
  </div>`;
}

function fzTracksCard() {
  const a = FZ.plan?.guide?.audio || [];
  if (!a.length) return '';
  const rows = a.map((t, i) => {
    const o = FZ.opts.tracks[i] || {};
    const m = (FZ.sync || []).find((x) => x.order === t.order);
    const lvl = m ? { alta: 'g', media: 'a', bassa: 'r' }[m.level] || '' : '';
    return `<tr class="${o.enabled ? '' : 'off'}">
      <td><input type="checkbox" data-fzt="${i}" data-f="enabled" ${o.enabled ? 'checked' : ''}></td>
      <td data-noi18n><b>${esc((t.codec || '').toUpperCase())}</b> ${t.channels ? t.channels + ' ch' : ''}<div class="muted" style="font-size:11px">${esc(t.title || '')}</div></td>
      <td><div class="inline" style="gap:4px"><input list="langs" data-fzt="${i}" data-f="language" value="${esc(o.language)}" style="width:62px" placeholder="und">${aiAudio() ? `<button class="btn sm ghost" data-act="fzLang" data-i="${i}" title="${tr('Riconosce la lingua con l\'IA locale')}" ${FZ.langBusy != null ? 'disabled' : ''}>${FZ.langBusy === i ? '⏳' : '🎧'}</button>` : ''}</div></td>
      <td><input type="number" data-fzt="${i}" data-f="delay_ms" step="5" value="${o.delay_ms || 0}" style="width:80px"></td>
      <td><input type="radio" name="fzdef" data-fzt="${i}" data-f="default" ${o.default ? 'checked' : ''}></td>
      <td>${m ? `<div><span class="chip ${lvl}" title="${tr('affidabilità')} ${m.confidence}/100 · ${m.agreeing}/${m.segments} ${tr('tratti concordi')} · ${m.minutes.toFixed(0)} min">${m.delay_ms > 0 ? '+' : ''}${m.delay_ms} ms · ${tr(m.level)}</span>
          ${m.delay_ms !== (o.delay_ms || 0) ? `<button class="btn sm" data-act="fzUseSync" data-i="${i}">${tr('Usa questo valore')}</button>` : '<span class="muted" style="font-size:11px">✔</span>'}
          <button class="btn sm ghost" data-act="fzAB" data-i="${i}" ${FZ.abBusy != null ? 'disabled' : ''}>${FZ.abBusy === i ? '⏳' : '▶'} ${tr('Prova A/B')}</button></div>
          ${m.note ? `<div class="muted" style="font-size:11px;max-width:380px">${esc(tr(m.note))}</div>` : ''}` : '<span class="muted">—</span>'}</td>
    </tr>`;
  }).join('');
  return `<div class="card"><h3>${tr('Tracce audio della guida')}<span class="right"><button class="btn sm" data-act="fzSync" ${FZ.busy ? 'disabled' : ''}>${FZ.busy === 'sync' ? '⏳ ' + tr('Misura in corso…') : '🎚 ' + tr('Misura il ritardo')}</button></span></h3>
    <p class="muted" style="margin-top:0">${tr('Il ritardo si misura confrontando musica ed effetti sonori con l\'audio della versione HD, che è a tempo con le sue immagini: funziona anche se la lingua è diversa. Valori negativi anticipano l\'audio.')}</p>
    <datalist id="langs">${LANGS.map((l) => `<option value="${l}">`).join('')}</datalist>
    <table class="t"><thead><tr><th></th><th>${tr('Traccia')}</th><th>${tr('Lingua')}</th><th>${tr('Ritardo ms')}</th><th>${tr('Default')}</th><th>${tr('Misura')}</th></tr></thead><tbody>${rows}</tbody></table>
    ${FZ.ab ? `<div class="ok-line" style="margin-top:10px">${tr('Spezzoni di prova pronti')}: <button class="btn sm" data-act="fzPlay" data-k="0">▶ A · ${tr('com\'è ora')}</button> <button class="btn sm" data-act="fzPlay" data-k="1">▶ B · ${FZ.ab.delay > 0 ? '+' : ''}${FZ.ab.delay} ms</button></div>` : ''}
  </div>`;
}
listen('hybrid', (ev) => { FZ.prog = ev.payload; if (S.tab === 'fusion') fzProgRefresh(); });

function fzProgRefresh() {
  const el = $('#fzProg'); if (!el || !FZ.prog) return;
  const m = FZ.prog.message.match(/^(.*): (fotogramma|scena) (\d+) di (\d+)$/);
  const msg = m ? `${tr(m[1])}: ${tr(m[2])} ${(+m[3]).toLocaleString(i18nLocale())} / ${(+m[4]).toLocaleString(i18nLocale())}` : tr(FZ.prog.message);
  el.innerHTML = `<div class="bar"><i style="width:${FZ.prog.percent.toFixed(1)}%"></i></div><div class="muted" style="margin-top:6px">${esc(msg)} · ${FZ.prog.percent.toFixed(0)}%</div>`;
}
function fzDrop(paths) {
  for (const p of paths) { if (!FZ.guide) FZ.guide = p; else if (!FZ.hd) FZ.hd = p; else FZ.hd = p; }
  FZ.plan = null; FZ.done = ''; renderPage();
}
function fzDefaultOutput() {
  if (!FZ.guide) return '';
  const dir = FZ.guide.replace(/[\\/][^\\/]*$/, ''), sep = FZ.guide.includes('\\') ? '\\' : '/';
  return dir + sep + baseName(FZ.guide).replace(/\.[^.]+$/, '') + ' - Fusione HD.mkv';
}
function fzFmt(min) { return (Math.round(min * 10) / 10).toLocaleString(i18nLocale()) + ' min'; }

function pgFusion() {
  const p = FZ.plan, st = p?.stats;
  const pick = (k, label, help) => `<div class="field row"><label>${label}<div class="hint">${help}</div></label>
    <div class="inline" style="flex:1"><input type="text" readonly value="${esc(FZ[k])}" placeholder="${tr('Nessun file')}" style="flex:1"><button class="btn sm" data-act="fzPick" data-k="${k}" ${FZ.busy ? 'disabled' : ''}>📂 ${tr('Scegli')}</button></div></div>`;
  let res = '';
  if (p) {
    const total = st.duration || 1;
    const segs = []; let t = 0;
    // barra: dai tratti della guida (il resto è HD)
    for (const sc of p.guide_scenes) { if (sc.start > t) segs.push([t, sc.start, 1]); segs.push([sc.start, sc.start + sc.duration, 0]); t = sc.start + sc.duration; }
    if (t < total) segs.push([t, total, 1]);
    res = `<div class="card"><h3>${tr('Risultato dell\'analisi')}<span class="right">${aiLlm() ? `<button class="btn sm" data-act="fzReview" ${FZ.busy ? 'disabled' : ''} title="${tr('Un modello che legge le immagini ricontrolla i tratti HD brevi, dove un errore si vedrebbe di più')}">${FZ.busy === 'review' ? '⏳' : '🤖'} ${tr('Seconda opinione IA')}</button> ` : ''}<button class="btn sm" data-act="fzReport">📄 ${tr('Apri il rapporto completo')}</button></span></h3>
      ${p.warnings.map((w) => `<div class="warn-line">⚠ ${esc(tr(w))}</div>`).join('')}
      <div class="fz-stats">
        <div><b>${st.hd_percent.toFixed(1)}%</b><span>${tr('del film in HD')}</span></div>
        <div><b>${fzFmt(st.hd_min)}</b><span>${tr('presi dall\'HD')}</span></div>
        <div><b>${fzFmt(st.guide_min)}</b><span>${tr('solo nella guida')}</span></div>
        <div><b>${fzFmt(st.hd_unused_min)}</b><span>${tr('dell\'HD non presenti nella guida')}</span></div>
        <div><b>${fmtDur(st.duration)}</b><span>${tr('durata (come la guida)')}</span></div>
      </div>
      <div class="fz-bar">${segs.map(([a, b, hd]) => `<span class="${hd ? 'hd' : 'gd'}" style="width:${((b - a) / total * 100).toFixed(4)}%"></span>`).join('')}</div>
      <div class="muted" style="font-size:12px"><span class="fz-key hd"></span>${tr('video HD')} <span class="fz-key gd"></span>${tr('video della guida (ingrandito e adattato)')}</div>
      <div class="muted" style="margin-top:10px;font-size:12.5px;line-height:1.6">
        ${tr('Velocità')}: ${Math.abs(p.ratio - 1) < 1e-4 ? tr('stessi fotogrammi di pellicola') : tr('rapporto') + ' ' + p.ratio.toFixed(5) + ' · ' + p.fps_out.toFixed(3) + ' fps'} ·
        ${tr('Colore delle scene della guida')}: ${p.colour_before.toFixed(1)} → ${p.colour_after.toFixed(1)} ·
        ${tr('Scene solo nella guida')}: ${p.guide_scenes.length}</div>
    </div>
    ${fzReviewCard()}
    ${fzTracksCard()}
    <div class="card"><h3>${tr('2. Creazione del film')}</h3>
      <div class="field row"><label>${tr('File da creare')}</label><div class="inline" style="flex:1"><input type="text" data-fz="output" value="${esc(FZ.opts.output)}" style="flex:1"><button class="btn sm" data-act="fzOut" ${FZ.busy ? 'disabled' : ''}>📂</button></div></div>
      ${row(tr('Encoder'), `<select data-fz="encoder"><option value="nvencc" ${FZ.opts.encoder === 'nvencc' ? 'selected' : ''}>NVEncC HEVC 10 bit (NVIDIA)</option><option value="x265" ${FZ.opts.encoder === 'x265' ? 'selected' : ''}>x265 10 bit (CPU, lento)</option></select>`)}
      ${row(tr('Qualità'), `<input type="number" data-fz="quality" data-t="num" step="0.5" min="10" max="35" value="${FZ.opts.quality}">`, tr('NVEncC: QVBR · x265: CRF · più basso = migliore (consigliato 18–22)'))}
      ${row(tr(FZ.opts.tracks.length ? 'Ritardo sottotitoli (ms)' : 'Ritardo audio e sottotitoli (ms)'), `<input type="number" data-fz="audio_delay_ms" data-t="num" step="10" value="${FZ.opts.audio_delay_ms}">`, tr(FZ.opts.tracks.length ? 'Di solito uguale al ritardo della traccia audio principale.' : 'Di solito 0. Se il labiale della guida era già in ritardo nel file originale, un valore negativo lo anticipa (es. −250).'))}
      ${row(tr('Pulizia delle scene della guida'), `<label class="inline"><input type="checkbox" data-fz="denoise" ${FZ.opts.denoise ? 'checked' : ''}> ${tr('Riduzione rumore BM3D (scheda video se disponibile)')}</label>`)}
      <div class="inline" style="margin-top:12px"><button class="btn neon" data-act="fzEncode" ${FZ.busy ? 'disabled' : ''}>⧓ ${tr('Crea il film ibrido')}</button>
        ${FZ.busy === 'encode' ? `<button class="btn ghost" data-act="fzCancel">✕ ${tr('Annulla')}</button>` : ''}</div>
      ${FZ.done ? `<div class="ok-line" style="margin-top:10px">✔ ${tr('Film creato')}: <b>${esc(FZ.done)}</b> <button class="btn sm" data-act="fzShow">📁 ${tr('Cartella')}</button></div>` : ''}
    </div>`;
  }
  return `<h1 class="ptitle">Fusione <span class="acc">versioni</span></h1>
  <p class="psub">${tr('Ricostruisce un film da due edizioni diverse: dalla guida si tengono montaggio, audio e sottotitoli; dove le scene coincidono si usa il video della versione HD, le scene presenti solo nella guida vengono ingrandite e adattate in colore e inquadratura. Tutto in automatico, con verifica fotogramma per fotogramma.')}</p>
  <div class="card"><h3>${tr('1. Le due versioni')}</h3>
    ${pick('guide', tr('Guida'), tr('montaggio, audio e sottotitoli da tenere (es. la versione italiana)'))}
    ${pick('hd', tr('Versione HD'), tr('qualità video migliore, anche con montaggio diverso'))}
    <div class="inline" style="margin-top:10px"><button class="btn neon" data-act="fzAnalyze" ${FZ.guide && FZ.hd && !FZ.busy ? '' : 'disabled'}>🔎 ${tr('Analizza')}</button>
      ${FZ.busy === 'analyze' ? `<button class="btn ghost" data-act="fzCancel">✕ ${tr('Annulla')}</button>` : ''}
      <span class="muted" style="font-size:12px">${tr('La prima analisi decodifica entrambi i film (qualche minuto); le successive usano le impronte salvate.')}</span></div>
    ${FZ.err ? `<div class="err-line" style="margin-top:10px">✕ ${esc(FZ.err)}</div>` : ''}
    <div id="fzProg" style="margin-top:12px">${FZ.busy && FZ.prog ? '' : ''}</div>
  </div>
  ${res}`;
}

Object.assign(ACTIONS, {
  async fzPick(a) {
    const r = await dlgOpen({ multiple: false, title: a.dataset.k === 'guide' ? 'Guida (montaggio e audio)' : 'Versione HD', filters: [{ name: 'Video', extensions: VIDEO_EXT }, { name: 'Tutti i file', extensions: ['*'] }] });
    if (!r) return;
    FZ[a.dataset.k] = Array.isArray(r) ? r[0] : r; FZ.plan = null; FZ.done = ''; FZ.err = ''; renderPage();
  },
  async fzAnalyze() {
    FZ.busy = 'analyze'; FZ.err = ''; FZ.plan = null; FZ.done = ''; FZ.prog = { percent: 0, message: 'Avvio' }; renderPage(); fzProgRefresh();
    try {
      FZ.plan = await invoke('hybrid_analyze', { guide: FZ.guide, hd: FZ.hd });
      if (!FZ.opts.output) FZ.opts.output = fzDefaultOutput();
      fzInitTracks();
    } catch (e) { FZ.err = errMsg(e); }
    FZ.busy = ''; FZ.prog = null; renderPage();
  },
  async fzOut() {
    const r = await dlgSave({ title: 'File da creare', defaultPath: FZ.opts.output || fzDefaultOutput(), filters: [{ name: 'MKV', extensions: ['mkv'] }] });
    if (r) { FZ.opts.output = r; renderPage(); }
  },
  async fzEncode() {
    if (!FZ.plan) return;
    FZ.busy = 'encode'; FZ.err = ''; FZ.done = ''; FZ.prog = { percent: 0, message: 'Avvio' }; renderPage();
    const box = $('#fzProg'); box?.scrollIntoView({ block: 'center' }); fzProgRefresh();
    try { FZ.done = await invoke('hybrid_encode', { workDir: FZ.plan.work_dir, options: FZ.opts }); toast(tr('Fusione completata'), 'ok'); }
    catch (e) { FZ.err = errMsg(e); }
    FZ.busy = ''; FZ.prog = null; renderPage();
  },
  async fzCancel() { await invoke('hybrid_cancel'); },
  async fzReview() {
    if (!FZ.plan) return;
    FZ.busy = 'review'; FZ.err = ''; FZ.prog = { percent: 0, message: 'Avvio' }; renderPage(); fzProgRefresh();
    try { FZ.review = await invoke('hybrid_ai_review', { workDir: FZ.plan.work_dir }); FZ.rvSel = FZ.review.items.map((x) => !x.same); }
    catch (e) { FZ.err = errMsg(e); }
    FZ.busy = ''; FZ.prog = null; renderPage();
  },
  fzReviewClose() { FZ.review = null; renderPage(); },
  async fzReviewApply() {
    const ranges = FZ.review.items.filter((x, k) => FZ.rvSel[k]).map((x) => [x.start, x.duration]);
    try { FZ.plan = await invoke('hybrid_use_guide', { workDir: FZ.plan.work_dir, ranges }); FZ.review = null; toast(`${ranges.length} ${tr('scene riportate alla guida')}`, 'ok'); }
    catch (e) { toast(errMsg(e), 'err'); }
    renderPage();
  },
  async fzSync() {
    if (!FZ.plan) return;
    FZ.busy = 'sync'; FZ.err = ''; FZ.prog = { percent: 0, message: 'Avvio' }; renderPage(); fzProgRefresh();
    try {
      FZ.sync = await invoke('hybrid_sync', { workDir: FZ.plan.work_dir });
      const main = FZ.sync.find((m) => m.order === (FZ.opts.tracks.find((t) => t.default) || {}).order);
      toast(main ? `${tr('Ritardo misurato')}: ${main.delay_ms} ms (${tr(main.level)})` : tr('Misura completata'), 'ok');
    } catch (e) { FZ.err = errMsg(e); }
    FZ.busy = ''; FZ.prog = null; renderPage();
  },
  fzUseSync(a) {
    const i = +a.dataset.i, t = FZ.opts.tracks[i];
    const m = (FZ.sync || []).find((x) => x.order === t.order);
    if (!m) return;
    t.delay_ms = m.delay_ms;
    if (t.default) FZ.opts.audio_delay_ms = m.delay_ms; // i sottotitoli seguono la traccia principale
    renderPage();
  },
  async fzAB(a) {
    const i = +a.dataset.i, t = FZ.opts.tracks[i];
    const m = (FZ.sync || []).find((x) => x.order === t.order);
    const d = m ? m.delay_ms : t.delay_ms;
    FZ.abBusy = i; renderPage();
    try { const [A, B] = await invoke('hybrid_ab', { workDir: FZ.plan.work_dir, order: t.order, delayMs: d }); FZ.ab = { a: A, b: B, delay: d }; }
    catch (e) { toast(errMsg(e), 'err'); }
    FZ.abBusy = null; renderPage();
  },
  async fzPlay(a) { if (FZ.ab) await invoke('open_path', { path: a.dataset.k === '0' ? FZ.ab.a : FZ.ab.b, select: false }); },
  async fzLang(a) {
    const i = +a.dataset.i, t = FZ.opts.tracks[i];
    FZ.langBusy = i; renderPage();
    try {
      const r = await invoke('ai_track_language', { path: FZ.plan.guide.path, audioOrder: t.order, duration: FZ.plan.guide.duration });
      if (r.language) { t.language = r.language; toast(`${tr('Lingua')}: ${r.language}`, 'ok'); } else toast(tr('Lingua non riconosciuta'));
    } catch (e) { toast(errMsg(e), 'err'); }
    FZ.langBusy = null; renderPage();
  },
  async fzReport() { if (FZ.plan) await invoke('open_path', { path: FZ.plan.report, select: false }); },
  async fzShow() { if (FZ.done) await invoke('open_path', { path: FZ.done, select: true }); },
});
function fzSet(el) {
  let v = el.type === 'checkbox' ? el.checked : el.value;
  if (el.dataset.t === 'num') v = parseFloat(v) || 0;
  FZ.opts[el.dataset.fz] = v;
}
document.addEventListener('change', (e) => { const k = e.target?.dataset?.rv; if (k != null && FZ.rvSel) { FZ.rvSel[+k] = e.target.checked; renderPage(); } });
function fztSet(el) {
  const t = FZ.opts.tracks[+el.dataset.fzt]; if (!t) return;
  const f = el.dataset.f;
  if (f === 'enabled') t.enabled = el.checked;
  else if (f === 'default') FZ.opts.tracks.forEach((x, k) => { x.default = k === +el.dataset.fzt; });
  else if (f === 'delay_ms') t.delay_ms = parseInt(el.value, 10) || 0;
  else t[f] = el.value.trim();
}
document.addEventListener('input', (e) => { if (e.target?.dataset?.fzt && e.target.type !== 'checkbox' && e.target.type !== 'radio') fztSet(e.target); });
document.addEventListener('change', (e) => { if (e.target?.dataset?.fzt) { fztSet(e.target); if (e.target.type === 'checkbox') renderPage(); } });
document.addEventListener('input', (e) => { if (e.target?.dataset?.fz && e.target.type !== 'checkbox' && e.target.tagName !== 'SELECT') fzSet(e.target); });
document.addEventListener('change', (e) => { if (e.target?.dataset?.fz) fzSet(e.target); });

// ─────────────────────────── drag & drop ───────────────────────────

listen('tauri://drag-enter', () => $('#dropOverlay').classList.add('show'));
listen('tauri://drag-leave', () => $('#dropOverlay').classList.remove('show'));
listen('tauri://drag-drop', async (ev) => {
  $('#dropOverlay').classList.remove('show');
  const paths = (ev.payload?.paths || []);
  if (!paths.length) return;
  if (S.tab === 'mux') { for (const p of paths) await muxAdd(p, false); return; }
  if (S.tab === 'fusion') { fzDrop(paths.filter((p) => VIDEO_EXT.includes(extOf(p)))); return; }
  const vids = paths.filter((p) => VIDEO_EXT.includes(extOf(p)));
  const auds = paths.filter((p) => AUDIO_EXT.includes(extOf(p)));
  const subs = paths.filter((p) => SUB_EXT.includes(extOf(p)));
  if (vids.length === 1) await openSource(vids[0]);
  else if (vids.length > 1) await batchAdd(vids);
  if (S.project.source && (auds.length || subs.length)) {
    auds.forEach((path) => S.project.audio.push({ enabled: true, stream_index: 0, order: 0, external_path: path, codec: 'copy', bitrate: 192, channels: 0, sample_rate: 0, language: S.settings?.default_language || 'und', title: '', delay_ms: 0, normalize: false, default: false, info: 'Esterno', src_codec: extOf(path) }));
    subs.forEach((path) => S.project.subtitles.push({ enabled: true, stream_index: 0, order: 0, external_path: path, language: S.settings?.default_language || 'und', title: '', default: false, forced: false, codec: extOf(path), text: !['sup', 'sub', 'idx'].includes(extOf(path)), info: baseName(path) }));
    toast(`Aggiunti ${auds.length} audio e ${subs.length} sottotitoli esterni`, 'ok');
    renderPage(); schedulePlan();
  }
});

// ─────────────────────────── avvio ───────────────────────────

// schermata di avvio: resta almeno ~2 secondi, poi sfuma; un clic la chiude subito
const SPLASH_T0 = Date.now();
function hideSplash(now) {
  const el = document.getElementById('splash');
  if (!el || el.classList.contains('hide')) return;
  const wait = now ? 0 : Math.max(0, 2300 - (Date.now() - SPLASH_T0));
  setTimeout(() => { el.classList.add('hide'); setTimeout(() => el.remove(), 800); }, wait);
}
document.getElementById('splash')?.addEventListener('click', () => hideSplash(true));

(async function init() {
  renderNav(); renderTop(); renderPage(); renderSummary(); renderStatus();
  try {
    [S.info, S.settings, S.templates] = await Promise.all([invoke('app_info'), invoke('get_settings'), invoke('list_templates')]);
    aiRefresh();
    applyTheme(S.settings?.theme || 'obsidian');
    i18nSetLang(S.settings.language || 'it');
    S.project.container = S.settings.default_container || 'mkv';
    const dt0 = findTpl(S.settings.default_template);
    if (dt0) { try { S.project = await invoke('apply_template', { project: S.project, template: dt0 }); } catch (_) {} }
    const q = await invoke('queue_get');
    S.jobs = q.jobs; S.running = q.running; S.paused = q.paused;
    renderNav(); renderTop(); renderStatus();
    hideSplash();
    // controllo automatico degli aggiornamenti al massimo una volta al giorno, in silenzio
    let last = 0; try { last = +localStorage.getItem('steflix.updChecked') || 0; } catch (_) {}
    if (Date.now() - last > 86400000) setTimeout(() => updCheck(true), 15000);
    if (S.settings.update_auto !== false) setTimeout(() => appUpdCheck(true), 8000);
    else updLoadBackups();
    S.tools = await invoke('detect_tools');
    renderNav(); renderPage(); schedulePlan();
    if (!S.tools.find((t) => t.id === 'ffmpeg')?.found) {
      toast('ffmpeg non trovato: mettilo nella cartella "tools" accanto a Steflix Studio.exe o indica il percorso in Impostazioni.', 'err');
    }
    // rilevamento hardware in background
    invoke('detect_hw').then((h) => { S.hw = h; renderNav(); if (S.tab === 'video' || S.tab === 'hardware') renderPage(); }).catch(() => {});
  } catch (err) {
    toast('Errore di inizializzazione: ' + errMsg(err), 'err');
  }
  hideSplash();
})();
