/* Steflix Studio — schema delle opzioni avanzate di ogni encoder (come le schede di StaxRip).
   Ogni opzione: k = nome dell'opzione (senza --), t = tipo, d = predefinito.
   Tipi: b = sì/no, i = intero, f = decimale, e = elenco, s = testo.
   nn = true → booleano senza forma "--no-" (si può solo attivare). */
'use strict';

const B = (k, l, d, h = '', nn = false) => ({ k, l, t: 'b', d, h, nn });
const I = (k, l, d, min, max, h = '') => ({ k, l, t: 'i', d, min, max, h });
const F = (k, l, d, min, max, step, h = '') => ({ k, l, t: 'f', d, min, max, step, h });
const E = (k, l, d, v, h = '') => ({ k, l, t: 'e', d, v, h });
const T = (k, l, d = '', h = '') => ({ k, l, t: 's', d, h });

const COLOR_PRIM = ['bt709', 'bt470m', 'bt470bg', 'smpte170m', 'smpte240m', 'film', 'bt2020', 'smpte428', 'smpte431', 'smpte432'];
const COLOR_TRC = ['bt709', 'bt470m', 'bt470bg', 'smpte170m', 'smpte240m', 'linear', 'log100', 'log316', 'iec61966-2-4', 'bt1361e', 'iec61966-2-1', 'bt2020-10', 'bt2020-12', 'smpte2084', 'smpte428', 'arib-std-b67'];
const COLOR_MTX = ['gbr', 'bt709', 'fcc', 'bt470bg', 'smpte170m', 'smpte240m', 'ycgco', 'bt2020nc', 'bt2020c', 'smpte2085', 'chroma-derived-nc', 'chroma-derived-c', 'ictcp'];

const X265 = [
  { g: 'Analisi', o: [
    E('ctu', 'Dimensione CTU', '64', ['64', '32', '16']),
    E('min-cu-size', 'CU minima', '8', ['8', '16', '32']),
    I('rd', 'RD level', 3, 1, 6, 'Livello di ottimizzazione rate-distortion'),
    I('rdoq-level', 'RDOQ level', 0, 0, 2),
    I('subme', 'Subpixel ME', 2, 0, 7),
    E('me', 'Motion estimation', 'hex', ['dia', 'hex', 'umh', 'star', 'sea', 'full']),
    I('merange', 'Range ME', 57, 0, 32768),
    I('max-merge', 'Max merge', 2, 1, 5),
    B('rect', 'Partizioni rettangolari', false),
    B('amp', 'Partizioni asimmetriche (AMP)', false),
    B('limit-modes', 'Limita modi', false),
    B('early-skip', 'Early skip', false),
    I('rskip', 'Recursion skip', 1, 0, 2),
    I('tu-intra-depth', 'Profondità TU intra', 1, 1, 4),
    I('tu-inter-depth', 'Profondità TU inter', 1, 1, 4),
    I('limit-tu', 'Limita TU', 0, 0, 4),
    B('weightp', 'Weighted P', true),
    B('weightb', 'Weighted B', false),
    B('strong-intra-smoothing', 'Strong intra smoothing', true),
    B('constrained-intra', 'Constrained intra', false),
    B('b-intra', 'Intra nei B-frame', false),
    B('tskip', 'Transform skip', false),
  ] },
  { g: 'GOP & frame', o: [
    I('min-keyint', 'Keyint minimo', 0, 0, 1000, '0 = automatico'),
    I('scenecut', 'Scene cut', 40, 0, 100),
    B('hist-scenecut', 'Scene cut a istogramma', false),
    B('open-gop', 'Open GOP', true),
    I('radl', 'RADL', 0, 0, 16),
    E('b-adapt', 'B-adapt', '2', ['0', '1', '2']),
    B('b-pyramid', 'B-pyramid', true),
    I('bframe-bias', 'Bias B-frame', 0, -90, 100),
    I('lookahead-slices', 'Lookahead slices', 8, 0, 16),
    I('slices', 'Slice', 1, 1, 16),
  ] },
  { g: 'Rate control', o: [
    E('aq-mode', 'AQ mode', '2', ['0', '1', '2', '3', '4', '5'], '3 = favorisce le scene scure, 4/5 = auto-variance con edge'),
    E('qg-size', 'Dimensione QG', '32', ['64', '32', '16', '8']),
    B('cutree', 'CU-tree', true),
    F('qcomp', 'qcomp', 0.6, 0.5, 1, 0.05),
    I('qpmin', 'QP minimo', 0, 0, 69),
    I('qpmax', 'QP massimo', 69, 0, 69),
    F('ipratio', 'IP ratio', 1.4, 1, 3, 0.05),
    F('pbratio', 'PB ratio', 1.3, 1, 3, 0.05),
    I('cbqpoffs', 'Offset QP Cb', 0, -12, 12),
    I('crqpoffs', 'Offset QP Cr', 0, -12, 12),
    I('vbv-bufsize', 'VBV buffer (kbit)', 0, 0, 1000000),
    I('vbv-maxrate', 'VBV max rate (kbps)', 0, 0, 1000000),
    F('vbv-init', 'VBV init', 0.9, 0, 1, 0.05),
    F('crf-max', 'CRF massimo', 0, 0, 51, 0.5),
    F('crf-min', 'CRF minimo', 0, 0, 51, 0.5),
  ] },
  { g: 'Psicovisivo & filtri', o: [
    F('psy-rd', 'Psy-RD', 2.0, 0, 5, 0.1, 'Conserva grana e dettaglio'),
    F('psy-rdoq', 'Psy-RDOQ', 0, 0, 50, 0.5),
    T('deblock', 'Deblock (forza:soglia)', '0:0', 'es. -1:-1'),
    B('sao', 'SAO', true, 'Disattivalo per conservare la grana'),
    B('sao-non-deblock', 'SAO non-deblock', false),
    I('selective-sao', 'SAO selettivo', 4, 0, 4),
    I('nr-intra', 'Noise reduction intra', 0, 0, 2000),
    I('nr-inter', 'Noise reduction inter', 0, 0, 2000),
  ] },
  { g: 'VUI & HDR', o: [
    E('colorprim', 'Color primaries', '', COLOR_PRIM),
    E('transfer', 'Transfer', '', COLOR_TRC),
    E('colormatrix', 'Color matrix', '', COLOR_MTX),
    E('range', 'Range', '', ['limited', 'full']),
    T('sar', 'SAR', '', 'es. 1:1'),
    I('chromaloc', 'Chroma location', 0, 0, 5),
    B('hdr10', 'HDR10', false),
    B('hdr10-opt', 'Ottimizzazione HDR10', false),
    T('master-display', 'Master display', '', 'G(x,y)B(x,y)R(x,y)WP(x,y)L(max,min)'),
    T('max-cll', 'MaxCLL,MaxFALL', '', 'es. 1000,400'),
    T('dhdr10-info', 'File JSON HDR10+', '', 'percorso del JSON'),
    E('dolby-vision-profile', 'Profilo Dolby Vision', '', ['5', '8.1', '8.2', '8.4']),
    T('dolby-vision-rpu', 'File RPU Dolby Vision', '', 'percorso del .bin'),
    B('repeat-headers', 'Ripeti header', false),
    B('aud', 'Access unit delimiter', false),
    B('hrd', 'HRD', false),
    B('info', 'SEI info encoder', true),
  ] },
  { g: 'Prestazioni', o: [
    I('frame-threads', 'Frame threads', 0, 0, 16, '0 = automatico'),
    T('pools', 'Thread pools', '', 'es. +,- oppure numero thread'),
    B('wpp', 'Wavefront', true),
    B('pmode', 'Parallel mode decision', false),
    B('pme', 'Parallel ME', false),
  ] },
];

const X264 = [
  { g: 'Analisi', o: [
    I('subme', 'Subpixel ME', 7, 0, 11),
    E('me', 'Motion estimation', 'hex', ['dia', 'hex', 'umh', 'esa', 'tesa']),
    I('merange', 'Range ME', 16, 4, 64),
    E('trellis', 'Trellis', '1', ['0', '1', '2']),
    T('partitions', 'Partizioni', 'p8x8,b8x8,i8x8,i4x4', 'all / none / elenco'),
    E('direct', 'Direct MV', 'spatial', ['none', 'spatial', 'temporal', 'auto']),
    E('weightp', 'Weighted P', '2', ['0', '1', '2']),
    B('weightb', 'Weighted B', true),
    B('8x8dct', 'Trasformata 8x8', true),
    B('cabac', 'CABAC', true),
    B('mixed-refs', 'Mixed refs', true),
    B('fast-pskip', 'Fast P-skip', true),
    B('dct-decimate', 'DCT decimate', true),
  ] },
  { g: 'GOP & frame', o: [
    I('min-keyint', 'Keyint minimo', 0, 0, 1000, '0 = automatico'),
    I('scenecut', 'Scene cut', 40, 0, 100),
    B('open-gop', 'Open GOP', false),
    E('b-adapt', 'B-adapt', '1', ['0', '1', '2']),
    E('b-pyramid', 'B-pyramid', 'normal', ['none', 'strict', 'normal']),
    I('slices', 'Slice', 0, 0, 32),
  ] },
  { g: 'Rate control', o: [
    E('aq-mode', 'AQ mode', '1', ['0', '1', '2', '3']),
    B('mbtree', 'MB-tree', true),
    F('qcomp', 'qcomp', 0.6, 0, 1, 0.05),
    I('qpmin', 'QP minimo', 0, 0, 81),
    I('qpmax', 'QP massimo', 81, 0, 81),
    F('ipratio', 'IP ratio', 1.4, 1, 3, 0.05),
    F('pbratio', 'PB ratio', 1.3, 1, 3, 0.05),
    I('chroma-qp-offset', 'Offset QP croma', 0, -12, 12),
    E('nal-hrd', 'NAL HRD', 'none', ['none', 'vbr', 'cbr']),
  ] },
  { g: 'Psicovisivo & filtri', o: [
    B('psy', 'Ottimizzazioni psicovisive', true),
    T('psy-rd', 'Psy-RD (rd:trellis)', '1.0:0.0', 'es. 1.0:0.15'),
    T('deblock', 'Deblock (forza:soglia)', '0:0', 'es. -1:-1'),
    I('nr', 'Noise reduction', 0, 0, 1000),
  ] },
  { g: 'VUI', o: [
    E('colorprim', 'Color primaries', '', COLOR_PRIM),
    E('transfer', 'Transfer', '', COLOR_TRC),
    E('colormatrix', 'Color matrix', '', COLOR_MTX),
    E('range', 'Range', '', ['auto', 'tv', 'pc']),
    T('sar', 'SAR', '', 'es. 1:1'),
    B('aud', 'Access unit delimiter', false),
    I('threads', 'Thread', 0, 0, 128, '0 = automatico'),
  ] },
];

const SVTAV1 = [
  { g: 'Qualità', o: [
    I('film-grain', 'Film grain sintetico', 0, 0, 50, 'Ricrea la grana: 8–12 per film'),
    E('film-grain-denoise', 'Denoise per film grain', '1', ['0', '1']),
    E('enable-variance-boost', 'Variance boost', '0', ['0', '1']),
    I('variance-boost-strength', 'Forza variance boost', 2, 1, 4),
    I('sharpness', 'Nitidezza', 0, -7, 7),
    E('enable-qm', 'Quantization matrices', '0', ['0', '1']),
    I('qm-min', 'QM minimo', 8, 0, 15),
    I('qm-max', 'QM massimo', 15, 0, 15),
    E('aq-mode', 'AQ mode', '2', ['0', '1', '2']),
    E('enable-tf', 'Temporal filtering', '1', ['0', '1', '2']),
    E('enable-overlays', 'Overlay frame', '0', ['0', '1']),
  ] },
  { g: 'Struttura', o: [
    E('hierarchical-levels', 'Livelli gerarchici', '', ['2', '3', '4', '5']),
    E('irefresh-type', 'Tipo intra refresh', '2', ['1', '2'], '1 = FWD, 2 = KF'),
    E('scd', 'Scene change detection', '0', ['0', '1']),
    E('scm', 'Screen content', '2', ['0', '1', '2']),
    E('enable-tpl-la', 'TPL lookahead', '1', ['0', '1']),
    E('fast-decode', 'Decodifica veloce', '0', ['0', '1', '2']),
    I('tile-rows', 'Tile rows (log2)', 0, 0, 6),
    I('tile-columns', 'Tile columns (log2)', 0, 0, 6),
  ] },
  { g: 'Filtri in-loop', o: [
    E('enable-dlf', 'Deblocking', '1', ['0', '1', '2']),
    E('enable-cdef', 'CDEF', '1', ['0', '1']),
    E('enable-restoration', 'Restoration', '1', ['0', '1']),
  ] },
  { g: 'Prestazioni', o: [
    I('lp', 'Thread (level of parallelism)', 0, 0, 128, '0 = automatico'),
  ] },
];

// Filtri e opzioni comuni ai tool di rigaya (NVEncC / QSVEncC / VCEEncC)
const RIGAYA_VPP = { g: 'Filtri GPU extra', o: [
  T('vpp-edgelevel', 'Edge level', '', 'on, oppure strength=5,threshold=20'),
  T('vpp-tweak', 'Tweak colore', '', 'brightness=0,contrast=1,saturation=1,gamma=1,hue=0'),
  T('vpp-smooth', 'Smooth', '', 'on, oppure quality=3,qp=12'),
  T('vpp-pmd', 'PMD denoise', '', 'on, oppure apply_count=2,strength=100'),
  T('vpp-decimate', 'Decimate (IVTC)', '', 'on, oppure cycle=5'),
  T('vpp-mpdecimate', 'MP decimate', '', 'on'),
  T('vpp-pad', 'Pad (bordi)', '', 'sinistra,sopra,destra,sotto'),
  T('vpp-deband', 'Deband (parametri)', '', 'range=15,thre=15,dither=15'),
  T('vpp-libplacebo-tonemapping', 'Tonemapping libplacebo', '', 'tonemapping_function=bt2390'),
] };
const RIGAYA_COMMON = { g: 'Output & analisi', o: [
  E('avsync', 'Sincronizzazione A/V', '', ['auto', 'forcecfr', 'vfr']),
  B('aud', 'Access unit delimiter', false, '', true),
  B('repeat-headers', 'Ripeti header', false, '', true),
  B('pic-struct', 'Pic struct SEI', false, '', true),
  B('ssim', 'Calcola SSIM a fine codifica', false, '', true),
  B('psnr', 'Calcola PSNR a fine codifica', false, '', true),
  T('dhdr10-info', 'HDR10+ (copy o file JSON)', '', 'copy'),
  T('dolby-vision-rpu', 'Dolby Vision RPU (copy o file)', '', 'copy'),
  E('dolby-vision-profile', 'Profilo Dolby Vision', '', ['copy', '5', '8.1', '8.2', '8.4']),
] };

const NVENCC = [
  { g: 'Rate control', o: [
    F('vbr-quality', 'Qualità VBR', 0, 0, 51, 0.5, 'Qualità obiettivo in VBR (0 = auto)'),
    I('vbv-bufsize', 'VBV buffer (kbit)', 0, 0, 1000000),
    T('qp-init', 'QP iniziale', '', 'es. 20 oppure 20:23:25'),
    T('qp-min', 'QP minimo', '', 'es. 0 oppure I:P:B'),
    T('qp-max', 'QP massimo', '', 'es. 51 oppure I:P:B'),
    I('chroma-qp-offset', 'Offset QP croma', 0, -12, 12),
    E('lookahead-level', 'Livello lookahead', '', ['0', '1', '2', '3']),
    B('lossless', 'Lossless', false, '', true),
  ] },
  { g: 'GOP & frame', o: [
    E('bref-mode', 'B-frame come riferimento', '', ['auto', 'disabled', 'each', 'middle']),
    B('strict-gop', 'GOP rigido', false, '', true),
    B('no-i-adapt', 'Disattiva I adattivi', false, '', true),
    B('no-b-adapt', 'Disattiva B adattivi', false, '', true),
    B('weightp', 'Weighted P', false, '', true),
    B('nonrefp', 'P non di riferimento', false, '', true),
    I('multiref-l0', 'Multiref L0', 0, 0, 7),
    I('multiref-l1', 'Multiref L1', 0, 0, 7),
    I('slices', 'Slice', 0, 0, 32),
    E('split-enc', 'Split frame encoding', '', ['auto', 'auto_forced', 'forced_2', 'forced_3', 'forced_4', 'disable'], 'Usa più NVENC della GPU'),
  ] },
  { g: 'HEVC / AV1 / H.264', o: [
    E('tf-level', 'Temporal filter', '', ['0', '4'], 'HEVC/AV1, RTX 40+'),
    E('cu-max', 'CU massima (HEVC)', '', ['32', '64']),
    E('cu-min', 'CU minima (HEVC)', '', ['8', '16', '32']),
    B('tskip', 'Transform skip (HEVC)', false, '', true),
    I('refs-forward', 'Ref forward (AV1)', 0, 0, 4),
    I('refs-backward', 'Ref backward (AV1)', 0, 0, 3),
    I('tile-columns', 'Tile columns (AV1)', 0, 0, 64),
    I('tile-rows', 'Tile rows (AV1)', 0, 0, 64),
    E('direct', 'Direct MV (H.264)', '', ['auto', 'none', 'spatial', 'temporal']),
    B('adapt-transform', 'Adaptive transform (H.264)', false, '', true),
  ] },
  { g: 'Filtri AI NVIDIA', o: [
    T('vpp-nvvfx-denoise', 'Maxine denoise', '', 'on, oppure strength=1'),
    T('vpp-nvvfx-artifact-reduction', 'Maxine artifact reduction', '', 'on, oppure mode=0'),
    B('vpp-ngx-truehdr', 'RTX Video HDR (SDR→HDR)', false, '', true),
  ] },
  RIGAYA_VPP,
  RIGAYA_COMMON,
  { g: 'Prestazioni', o: [
    E('cuda-schedule', 'CUDA schedule', '', ['auto', 'spin', 'yield', 'sync']),
    I('output-buf', 'Buffer output (MB)', 0, 0, 128),
  ] },
];

const QSVENCC = [
  { g: 'Rate control & analisi', o: [
    E('la-quality', 'Qualità lookahead', '', ['auto', 'fast', 'medium', 'slow']),
    B('mbbrc', 'MB bitrate control', false, '', true),
    B('extbrc', 'Extended BRC', false, '', true),
    B('adapt-ltr', 'LTR adattivo', false, '', true),
    B('adapt-ref', 'Ref adattivi', false, '', true),
    B('adapt-cqm', 'CQM adattive', false, '', true),
    E('trellis', 'Trellis', '', ['auto', 'off', 'i', 'ip', 'all']),
    T('qp-min', 'QP minimo', '', 'es. 0 oppure I:P:B'),
    T('qp-max', 'QP massimo', '', 'es. 51 oppure I:P:B'),
  ] },
  { g: 'GOP & frame', o: [
    B('b-pyramid', 'B-pyramid', false, '', true),
    B('weightp', 'Weighted P', false, '', true),
    B('weightb', 'Weighted B', false, '', true),
    B('fade-detect', 'Rilevamento dissolvenze', false, '', true),
    I('gop-ref-dist', 'Distanza riferimenti GOP', 0, 0, 16),
    B('strict-gop', 'GOP rigido', false, '', true),
    B('open-gop', 'Open GOP', false, '', true),
    E('ctu', 'CTU (HEVC)', '', ['16', '32', '64']),
    E('sao', 'SAO (HEVC)', '', ['auto', 'none', 'luma', 'chroma', 'all']),
    B('tskip', 'Transform skip (HEVC)', false, '', true),
  ] },
  { g: 'Filtri Intel', o: [
    T('vpp-mctf', 'Motion-compensated temporal filter', '', 'auto, oppure 0-20'),
    I('vpp-detail-enhance', 'Detail enhance', 0, 0, 100),
    E('vpp-image-stab', 'Stabilizzazione', '', ['auto', 'upright', 'box']),
    B('vpp-perc-pre-enc', 'Perceptual pre-encode', false, '', true),
  ] },
  RIGAYA_VPP,
  RIGAYA_COMMON,
];

const VCEENCC = [
  { g: 'Rate control & analisi', o: [
    T('pa', 'Pre-analysis (parametri)', '', 'sc=medium,ss=medium,activity-type=y,caq-strength=medium'),
    B('pe', 'Pre-encode', false, '', true),
    B('enforce-hrd', 'HRD rigoroso', false, '', true),
    B('filler', 'Filler data', false, '', true),
    B('skip-frame', 'Skip frame', false, '', true),
    E('motion-est', 'Motion estimation', '', ['q-pel', 'half-pel', 'full-pel']),
    I('qp-min', 'QP minimo', 0, 0, 51),
    I('qp-max', 'QP massimo', 51, 0, 51),
    I('ltr', 'Long-term reference', 0, 0, 16),
  ] },
  { g: 'AV1', o: [
    E('aq-mode', 'AQ mode (AV1)', '', ['none', 'caq']),
    E('cdef-mode', 'CDEF (AV1)', '', ['on', 'off']),
    B('screen-content-tools', 'Screen content tools', false, '', true),
    E('cdf-update', 'CDF update', '', ['on', 'off']),
    I('temporal-layers', 'Temporal layers', 0, 0, 4),
  ] },
  { g: 'Altro', o: [
    B('smart-access-video', 'Smart Access Video', false, '', true),
  ] },
  RIGAYA_VPP,
  RIGAYA_COMMON,
];

// Opzioni private degli encoder hardware dentro ffmpeg (-opzione valore)
const FF_NVENC = [
  { g: 'NVENC (ffmpeg)', o: [
    B('b_adapt', 'B adattivi', true),
    B('nonref_p', 'P non di riferimento', false),
    B('weighted_pred', 'Weighted prediction', false),
    B('strict_gop', 'GOP rigido', false),
    B('no-scenecut', 'Disattiva scene cut', false),
    E('tf_level', 'Temporal filter (HEVC)', '', ['0', '4']),
    E('lookahead_level', 'Livello lookahead (HEVC)', '', ['0', '1', '2', '3']),
    E('split_encode_mode', 'Split encode', '', ['auto', 'forced', 'disabled', '2', '3']),
    B('unidir_b', 'B unidirezionali (HEVC)', false),
    B('aud', 'Access unit delimiter', false),
    B('bluray-compat', 'Compatibilità Blu-ray', false),
  ] },
];
const FF_QSV = [
  { g: 'QSV (ffmpeg)', o: [
    B('low_power', 'Modalità low power (VDENC)', false),
    B('adaptive_i', 'I adattivi', false),
    B('adaptive_b', 'B adattivi', false),
    E('b_strategy', 'Strategia B', '', ['-1', '0', '1']),
    B('extbrc', 'Extended BRC', false),
    B('mbbrc', 'MB bitrate control', false),
    E('scenario', 'Scenario', '', ['unknown', 'displayremoting', 'videoconference', 'archive', 'livestreaming', 'cameracapture', 'videosurveillance', 'gamestreaming', 'remotegaming']),
    B('gpb', 'GPB (HEVC)', true),
    I('tile_cols', 'Tile columns (HEVC)', 0, 0, 64),
  ] },
];
const FF_AMF = [
  { g: 'AMF (ffmpeg)', o: [
    E('pa_activity_type', 'Tipo attività PA', '', ['y', 'yuv']),
    B('pa_scene_change_detection_enable', 'Scene change (PA)', false),
    B('pa_static_scene_detection_enable', 'Scene statiche (PA)', false),
    E('pa_caq_strength', 'Forza CAQ (PA)', '', ['low', 'medium', 'high']),
    E('pa_paq_mode', 'PAQ (PA)', '', ['none', 'caq']),
    E('pa_taq_mode', 'TAQ (PA)', '', ['none', '1', '2']),
    I('pa_lookahead_buffer_depth', 'Lookahead PA', 0, 0, 41),
    B('enforce_hrd', 'HRD rigoroso', false),
    B('filler_data', 'Filler data', false),
    B('high_motion_quality_boost_enable', 'Boost alta dinamica', false),
    B('skip_frame', 'Skip frame', false),
  ] },
];

const OPT_FAMILY = {
  ffmpeg_x265: 'x265', x265: 'x265',
  ffmpeg_x264: 'x264', x264: 'x264',
  ffmpeg_svtav1: 'svtav1', svtav1: 'svtav1',
  nvencc: 'nvencc', qsvencc: 'qsvencc', vceencc: 'vceencc',
  ffmpeg_nvenc: 'ffnvenc', ffmpeg_qsv: 'ffqsv', ffmpeg_amf: 'ffamf',
};
const OPT_SCHEMA = { x265: X265, x264: X264, svtav1: SVTAV1, nvencc: NVENCC, qsvencc: QSVENCC, vceencc: VCEENCC, ffnvenc: FF_NVENC, ffqsv: FF_QSV, ffamf: FF_AMF };
