// Northstar page: Shared basics every other file uses: $/el/svg helpers, icons, models & modes, settings, api (req/post), state, helpers, time estimates.
// One of several plain scripts that share globals; load order is in index.html. Map: AGENTS.md "Code map".
'use strict';
const $ = (s, el = document) => el.querySelector(s);
const $$ = (s, el = document) => [...el.querySelectorAll(s)];
const sleep = ms => new Promise(r => setTimeout(r, ms));
function el(tag, cls, text) { const n = document.createElement(tag); if (cls) n.className = cls; if (text != null) n.textContent = text; return n; }
function svg(path, extra = '') { return `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" ${extra}>${path}</svg>`; }

/* ---------------- icons ---------------- */
const IC = {
  image: svg('<rect x="3.5" y="4.5" width="17" height="15" rx="3"/><circle cx="9" cy="10" r="1.6"/><path d="M20.5 16l-4.5-4.5L7 19.5"/>'),
  edit: svg('<path d="M4 20l4.5-1 10-10a2.1 2.1 0 00-3-3l-10 10L4 20z"/><path d="M13.5 7.5l3 3"/>'),
  video: svg('<rect x="3" y="5.5" width="13" height="13" rx="3"/><path d="M16 10.5l5-3v9l-5-3"/>'),
  voice: svg('<rect x="9" y="3" width="6" height="11" rx="3"/><path d="M5 11a7 7 0 0014 0M12 18v3"/>'),
  music: svg('<path d="M9 18V5.5l11-2V16"/><circle cx="6.5" cy="18" r="2.5"/><circle cx="17.5" cy="16" r="2.5"/>'),
  upscale: svg('<path d="M14 4h6v6M10 20H4v-6M20 4l-6.5 6.5M4 20l6.5-6.5"/>'),
  animate: svg('<circle cx="12" cy="12" r="8.5"/><path d="M10 8.8v6.4l5.2-3.2z" fill="currentColor"/>'),
  download: svg('<path d="M12 4v11m0 0l-4.5-4.5M12 15l4.5-4.5M5 19.5h14"/>'),
  remix: svg('<path d="M4 7h11a4 4 0 010 8H8m0 0l3-3m-3 3l3 3"/>'),
  reroll: svg('<path d="M20 11a8 8 0 10-2.3 5.7M20 5v6h-6"/>'),
  memory: svg('<path d="M6 4.5h12a1.5 1.5 0 011.5 1.5v14l-7.5-4-7.5 4V6A1.5 1.5 0 016 4.5z"/>'),
  copy: svg('<rect x="8" y="8" width="12" height="12" rx="2.5"/><path d="M16 8V6a2 2 0 00-2-2H6a2 2 0 00-2 2v8a2 2 0 002 2h2"/>'),
  trash: svg('<path d="M4 7h16M10 11v6M14 11v6M6 7l1 12a2 2 0 002 2h6a2 2 0 002-2l1-12M9 7V5a1 1 0 011-1h4a1 1 0 011 1v2"/>'),
  play: '<svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M8 5.5v13l11-6.5z"/></svg>',
  pause: '<svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><rect x="6.5" y="5" width="4" height="14" rx="1.2"/><rect x="13.5" y="5" width="4" height="14" rx="1.2"/></svg>',
  plus: svg('<path d="M12 5v14M5 12h14"/>'),
  x: svg('<path d="M6 6l12 12M18 6L6 18"/>', 'stroke-width="2.2"'),
  key: svg('<circle cx="8" cy="15" r="4"/><path d="M10.8 12.2L20 3M16 7l3 3M14 9l2 2"/>'),
  archive: svg('<rect x="3.5" y="4.5" width="17" height="15" rx="3"/><path d="M3.5 9.5h17"/>'),
  upload: svg('<path d="M12 16V4m0 0L7.5 8.5M12 4l4.5 4.5M5 19.5h14"/>'),
  info: svg('<circle cx="12" cy="12" r="9"/><path d="M12 8v.5M12 11v5"/>'),
  dice: svg('<rect x="4" y="4" width="16" height="16" rx="4"/><circle cx="9" cy="9" r="1.2" fill="currentColor"/><circle cx="15" cy="15" r="1.2" fill="currentColor"/><circle cx="15" cy="9" r="1.2" fill="currentColor"/><circle cx="9" cy="15" r="1.2" fill="currentColor"/>'),
  lockOpen: svg('<rect x="5" y="11" width="14" height="9" rx="2.5"/><path d="M8 11V8a4 4 0 017.6-1.8"/>'),
  lockShut: svg('<rect x="5" y="11" width="14" height="9" rx="2.5"/><path d="M8 11V8a4 4 0 018 0v3"/>'),
  current: svg('<path d="M4 12h12m0 0l-4-4m4 4l-4 4M20 5v14"/>'),
  send: svg('<path d="M12 19V5m0 0l-6 6m6-6l6 6"/>', 'stroke-width="2.2"'),
  stop: '<svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><rect x="7" y="7" width="10" height="10" rx="2"/></svg>',
  folder: svg('<path d="M3.5 7.5a2 2 0 012-2h4l2 2.5h7a2 2 0 012 2v7.5a2 2 0 01-2 2h-13a2 2 0 01-2-2z"/>'),
  chat: svg('<path d="M5 18.5V7a2.5 2.5 0 012.5-2.5h9A2.5 2.5 0 0119 7v6.5a2.5 2.5 0 01-2.5 2.5H9z"/>'),
  clip: svg('<circle cx="6.5" cy="6.5" r="2.5"/><circle cx="6.5" cy="17.5" r="2.5"/><path d="M8.6 8.1L20 18M8.6 15.9L20 6"/>'),
  check: svg('<path d="M5 12.5l4.5 4.5L19 7.5"/>'),
  cad: svg('<path d="M12 3l8 4.5v9L12 21l-8-4.5v-9z"/><path d="M4 7.5l8 4.5 8-4.5M12 12v9"/>')
};

// The phone layout (tab bar, everything stacked) is 640 px and under; 641 to 900 px is the tablet layout, which keeps the
// side rail and the composer beside the canvas. The CSS uses the same width (base.css "responsive").
const PHONE = '(max-width: 640px)';

// Is the page open at the computer itself, or on another device over the tailnet?
const AT_PC = /^(localhost|127\.0\.0\.1)$/.test(location.hostname);

/* ---------------- mouse and keyboard ---------------- */
// Where the mouse went down and where it came up. A click counts for the nearest box around both, so marking text in a sheet
// and letting go outside looks like a click on what is behind it: pressedOn is true only when it began and ended there.
const press = { path: [] };   // path: all it went down in, also when that was drawn again since
addEventListener('pointerdown', e => { press.from = press.to = e.target; press.path = e.composedPath(); }, true);
addEventListener('pointerup', e => { press.to = e.target; }, true);
addEventListener('keydown', () => { press.from = press.to = null; press.path = []; }, true);
const pressedOn = (...n) => n.includes(press.from) && n.includes(press.to);
// Tabs: which one is open. Only that one is a stop for the Tab key; the arrow keys reach the others.
function pickTab(box, on) { for (const b of $(box).children) { const s = on(b); b.setAttribute('aria-selected', s); b.tabIndex = s ? 0 : -1; } }
// A button's menu or pick list: shown or hidden. The focus goes back to the button when it was inside.
function popUp(btn, box, on) { if (!on && box.contains(document.activeElement)) btn.focus(); box.hidden = !on; btn.setAttribute('aria-expanded', on); }
const listItems = box => $$('[role="tab"], [role="menuitem"], [role="option"]', box).filter(b => !b.disabled && b.offsetParent);
function enterList(box) { const a = listItems(box), b = a.find(x => x.getAttribute('aria-selected') === 'true') || a[0]; if (b) b.focus(); }
// Arrows, Home and End move the focus through tabs, menus and pick lists; Enter picks. In a row with small buttons (Rename,
// Delete) left and right reach those. The down arrow opens a button's list, Esc closes it.
document.addEventListener('keydown', e => {
  if (e.defaultPrevented || e.ctrlKey || e.altKey || e.metaKey) return;
  const t = e.target, btn = t.closest('[aria-haspopup="menu"], [aria-haspopup="listbox"]'), box = t.closest('[role="tablist"], [role="menu"], [role="listbox"]');
  if (e.key === 'Escape') { const b = $('[aria-haspopup="menu"][aria-expanded="true"], [aria-haspopup="listbox"][aria-expanded="true"]'); if (b) { b.click(); b.focus(); } return; }
  if (btn && e.key === 'ArrowDown') { e.preventDefault(); if (btn.getAttribute('aria-expanded') === 'true') enterList(document.getElementById(btn.getAttribute('aria-controls'))); else btn.click(); return; }
  const by = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1, Home: 1, End: -1 }[e.key];
  if (!by || !box || t.matches('input, textarea')) return;
  const all = listItems(box), side = /Left|Right/.test(e.key), lying = box.matches('[role="tablist"]') && all.length > 1 && all[1].offsetTop === all[0].offsetTop;
  if (!all.length || (lying && /Up|Down/.test(e.key))) return;   // tabs side by side: up and down scroll the page
  e.preventDefault();
  let n = e.key === 'Home' ? -1 : e.key === 'End' ? 0 : all.indexOf(t.closest('button'));
  do n = (n + by + all.length) % all.length; while (!side && all[n].matches('.icon-btn') && all.some(b => !b.matches('.icon-btn')));
  all[n].focus();
});

/* ---------------- models & modes ---------------- */
// Image profiles, labels, picker and step ranges come from the gateway (/gw/ui.js, built from C:\Northstar\Engine\config\models.json).
const UI = window.NORTHSTAR_UI || {};
// The app's name, from the brand block in the desktop config (C:\Northstar\Engine\config\northstar.json).
// Your accent color (welcome screen; brand.accent in northstar.json). '' = the built-in colors. Styles: setup.css.
function setAccent(hex) { const r = document.documentElement; if (hex) { r.dataset.accent = ''; r.style.setProperty('--accent', hex); } else { delete r.dataset.accent; r.style.removeProperty('--accent'); } }
const BRAND = { appName: 'Northstar', shortName: 'Northstar', slug: 'northstar', ...(UI.brand || {}) };
if (/^#[0-9a-f]{6}$/i.test(BRAND.accent || '')) setAccent(BRAND.accent);
// How roomy the controls are (welcome screen > Your way; brand.density in northstar.json): '' = spacious (the original
// sizes), 'moderate' or 'tight'. Styles: setup.css html[data-density].
const DENSITIES = [['', 'Spacious'], ['moderate', 'Moderate'], ['tight', 'Tight']];
function setDensity(d) { const r = document.documentElement; if (d === 'moderate' || d === 'tight') r.dataset.density = d; else delete r.dataset.density; }
setDensity(BRAND.density);
// The page's static text names the default; swap it when the config names another.
if (BRAND.appName !== 'Northstar') {
  document.title = document.title.replace('Northstar', BRAND.appName);
  const am = document.querySelector('meta[name="apple-mobile-web-app-title"]'); if (am) am.content = BRAND.shortName;
  for (const e of document.querySelectorAll('[data-brand]')) e.textContent = BRAND.appName;
  for (const e of document.querySelectorAll('[aria-label*="Northstar"]')) e.setAttribute('aria-label', e.getAttribute('aria-label').replace('Northstar', BRAND.appName));
  const ci = document.getElementById('chatInput'); if (ci) ci.placeholder = ci.placeholder.replace('Northstar', BRAND.appName);
}
const PROFILE_LABEL = Object.assign({}, UI.labels);
const ENGINE_LABEL = Object.assign({ image: 'Images', voice: 'Voice', music: 'Music', llm: 'Chat', code: 'Code', freefall: 'Voice Control', clip: 'autoclip', talk: 'Chat with voice' }, UI.engines);
const MODES = [
  { key: 'image', label: 'Image', icon: IC.image, go: 'Generate', verb: 'image' },
  { key: 'edit', label: 'Edit', icon: IC.edit, go: 'Edit image', verb: 'edit' },
  { key: 'video', label: 'Video', icon: IC.video, go: 'Make video', verb: 'video' },
  { key: 'voice', label: 'Voice', icon: IC.voice, go: 'Speak', verb: 'clip' },
  { key: 'music', label: 'Music', icon: IC.music, go: 'Compose', verb: 'song' },
  { key: 'clip', label: 'Clip', icon: IC.clip, go: 'Make clips', verb: 'clip job' },
  { key: 'cad', label: '3D Models', icon: IC.cad, go: 'Make 3D model', verb: '3D model' }
];
const HERO = {
  image: ['Make light<br><em>out of words.</em>', 'Describe a scene and press Generate. Every image is saved to your computer and waits for you in your gallery.'],
  edit: ['Change anything,<br><em>keep the rest.</em>', 'Pick an image, say what should change, and the model repaints just that part.'],
  video: ['Set it<br><em>in motion.</em>', 'Describe a shot, or start from one of your images, and the model turns it into a short clip. Video needs the strongest GPU.'],
  voice: ['Give it<br><em>a voice.</em>', 'Type a script and pick a voice. Add your own from a short recording; it stays on your computer.'],
  music: ['A song<br><em>in a minute.</em>', 'Describe the style, write lyrics or let the model write them, and the model composes the track.'],
  clip: ['Long video in,<br><em>short clips out.</em>', 'Paste a YouTube link, or upload a video. ' + BRAND.appName + ' finds the best moments, keeps the speaker in frame and burns in captions. Download the clips right here, on any device.'],
  cad: ['Turn ideas<br><em>into objects.</em>', 'Describe a part in plain words and your Chat model writes it as CAD code: exact sizes, STEP for CAD, STL or 3MF for printing, and a dimension you change rebuilds in seconds. Or use your own text-to-3D model for organic shapes, as a mesh.']
};
const RATIOS = [['1:1',1,1],['4:5',4,5],['3:4',3,4],['2:3',2,3],['9:16',9,16],['4:3',4,3],['3:2',3,2],['16:9',16,9],['21:9',21,9]];
const SIZES = [['draft','Draft',0.5],['standard','Standard',1.0],['high','High',1.6]];
const FORMATS = [['png','PNG'],['jpeg','JPEG']];
const IMG_MODELS = UI.picker || [];   // [key, label, note] per picker button
const STEP_DEFAULT = [4, 60, 20, ''];
const STEP_RANGE = Object.assign({}, UI.steps);   // key -> [min, max, default, hint]
const stepRange = m => STEP_RANGE[m] || STEP_DEFAULT;
// Picker keys that run on another profile's weights (for example a higher-resolution variant of one model).
const engProfile = m => (UI.alias && UI.alias[m]) || m;
const SAMPLER = UI.sampler || {};   // key -> extra sample_params for that model (guidance, sampler, sigmas, ...)
// sample_params for one profile at one size. A sampler entry may give "shift_sigmas" ({sigmas, base_shift, max_shift}):
// the base sigmas under diffusers' dynamic exponential shift for this image's token count (16 px per token, mu runs
// from base_shift at 256 tokens to max_shift at 8192), then 0. Distilled models (Lightning) were trained on that schedule.
function samplerFor(key, w, h) {
  const sp = Object.assign({}, SAMPLER[key]), sh = sp.shift_sigmas;
  delete sp.shift_sigmas;
  if (sh) {
    const seq = (w / 16) * (h / 16), e = Math.exp(sh.base_shift + (sh.max_shift - sh.base_shift) * (seq - 256) / (8192 - 256));
    sp.custom_sigmas = sh.sigmas.map(s => +(e / (e + (1 / s - 1))).toFixed(6)).concat(0);
    sp.sample_steps = sh.sigmas.length;
  }
  return sp;
}
const SIZE_MP = UI.sizeMp || {};    // key -> { draft, standard, high } megapixels, for models that need their own sizes
const DEFAULT_MODEL = UI.defaultModel || (IMG_MODELS[0] || [''])[0];
const EDIT_MODELS = UI.editModels || [];   // [key, label] per edit model setup added (Edit's switch shows from two)
let EDIT_PROFILE = UI.editProfile || DEFAULT_MODEL;   // the one Edit runs on: cfg.edit.model when that is still an edit model
function useEditModel(key) {
  const m = EDIT_MODELS.find(x => x[0] === key); if (!m) return false;
  EDIT_PROFILE = key; PROFILE_LABEL.edit = m[1]; return true;
}
const FALLBACK_PROFILE = UI.fallbackProfile || DEFAULT_MODEL;
// Archive label -> image profile: the longest configured label contained in the item's model name wins.
const LABEL_KEYS = Object.keys(PROFILE_LABEL).filter(k => k !== 'video').sort((x, y) => PROFILE_LABEL[y].length - PROFILE_LABEL[x].length);
function profileOf(it) {
  const m = it.model || '', k = LABEL_KEYS.find(k => PROFILE_LABEL[k] && m.includes(PROFILE_LABEL[k]));
  return k === 'edit' ? EDIT_PROFILE : (k || FALLBACK_PROFILE);
}
const EDIT_SIZES = [['small', 'Small', 0.35], ['draft', 'Medium', 0.6], ['standard', 'Full', 1.0]];
const VID_SHAPES = [['16:9', '16:9'], ['9:16', '9:16'], ['1:1', '1:1']];
// What the video model wants: models.json profile "video", set by its pick (gw\picker.ps1, /gw/ui.js UI.video): frames a
// second, the inputs it takes (text, image or both) and its Quality buttons. Without one: 24 fps, both, 480p and 720p.
const VID = Object.assign({ fps: 24, inputs: 'both', res: ['480', '704'] }, UI.video || {});
const VID_RES = (r => r.length ? r : [['480', '480p'], ['704', '720p']])([['480', '480p'], ['704', '720p']].filter(r => [].concat(VID.res).map(String).includes(r[0])));
const vidRes = r => VID_RES.some(x => x[0] === r) ? r : VID_RES[0][0];   // a Quality this model offers
const VID_DIMS = { '480': { '16:9': [832, 480], '9:16': [480, 832], '1:1': [640, 640] },
                   '704': { '16:9': [1280, 704], '9:16': [704, 1280], '1:1': [960, 960] } };
const VID_FPS = +VID.fps || 24;
const VID_LEN = [['2', '2s'], ['3', '3s'], ['5', '5s']].map(([k, l]) => [k, l, +k * VID_FPS + 1]);   // 49/73/121 at 24 fps, 33/49/81 at 16
const CLIP_COUNTS = [['1', '1'], ['2', '2'], ['3', '3'], ['5', '5'], ['8', '8']];
const CLIP_RATIOS = [['9:16', '9:16'], ['1:1', '1:1'], ['16:9', '16:9']];
const CLIP_RATIO_NOTE = { '9:16': 'Shorts, Reels, TikTok', '1:1': 'Square feed posts', '16:9': 'Widescreen' };
const CLIP_STYLES = [['bold_pop', 'Pop'], ['karaoke_fill', 'Karaoke'], ['clean_lower', 'Clean'], ['boxed', 'Boxed']];
const CLIP_STYLE_NOTE = { bold_pop: 'big words, the spoken one pops', karaoke_fill: 'words fill as they are spoken', clean_lower: 'quiet lower third', boxed: 'text on a solid block' };
// Suggested clip length: slider stops in seconds (0 = Auto, autoclip's own 20–75 s from C:\Northstar\Engine\clip\home\config.json).
// A target becomes a range the Chat model is told to pick within; clips still end on a full sentence.
const CLIP_LENS = [0, 15, 20, 30, 45, 60, 75, 90];
const clipLenRange = t => t ? [Math.round(t * 0.7), Math.max(Math.round(t * 1.3), Math.round(t * 0.7) + 5)] : null;
const CLIP_SOURCES =[['link', 'YouTube link'], ['file', 'Upload a video']];
const CLIP_SOURCE_NOTE = { link: 'your computer downloads it', file: 'from this device, up to 4 GB' };
const CLIP_EXT = /\.(mp4|mov|m4v|mkv|webm|avi)$/i;
const CLIP_MAX = 4 * 1024 ** 3;
// A YouTube video link the gateway accepts (watch, youtu.be, Shorts, live).
const CLIP_YT = /^https:\/\/(www\.|m\.|music\.)?(youtube\.com\/(watch\?|shorts\/|live\/)|youtu\.be\/)[\w\-?=&%.#\/]+$/;
// Only YouTube links (other video: download it and use Upload a video). Share links were removed 2026-12-10.
const CLIP_YT_HOST = /^https:\/\/[^\/]*(youtube\.com|youtu\.be)([:\/]|$)/i;
function clipUrlOk(v) { return v.length <= 400 && CLIP_YT.test(v); }
function clipUrlKind(v) {
  if (clipUrlOk(v)) return 'YouTube video';
  return CLIP_YT_HOST.test(v) ? 'not a YouTube video link' : 'YouTube links only: use Upload a video for other videos';
}
const VOICE_TAGS = ['[laugh]', '[chuckle]', '[sigh]', '[gasp]', '[cough]', '[clear throat]', '[sniff]', '[groan]', '[shush]'];
const IDEAS = {
  image: [
    'A lighthouse keeper reading by lamplight during a storm, cinematic, warm tungsten glow, rain on the window',
    'Macro photo of a dewdrop on a fern at sunrise, the forest reflected inside the drop, shallow depth of field',
    'Brutalist concrete villa on a cliff above a turquoise sea, golden hour, architectural photography',
    'Portrait of an elderly jazz musician in a smoky club, Rembrandt lighting, Kodak Portra 400',
    'A tiny greenhouse full of glowing mushrooms inside a glass bottle, studio product shot, soft rim light',
    'Street market in Marrakech at dusk, lanterns and spice stalls, motion blur of passers-by, 35mm film',
    'An astronaut kneeling in a field of red poppies, overcast soft light, quiet and melancholic, photoreal',
    'Minimalist Japanese tea room, morning light through shoji screens, steam rising from a cup',
    'Aerial view of a winding river through autumn forest, mist in the valleys, drone photography',
    'A vintage motorcycle in a cluttered workshop, dust in the light beams, hyperreal detail',
    'Fashion editorial, model in a sculptural white coat on salt flats, harsh noon sun, long shadows',
    'Cozy bookshop café on a snowy evening, warm windows, people silhouetted inside, cinematic wide shot',
    'Close-up of a hummingbird drinking from a fuchsia flower, frozen wings, crisp detail, bokeh background',
    'Underwater shot of a diver beside a sunken sailing ship, god rays through clear blue water',
    'Neon-lit ramen stand in a rainy Tokyo backstreet at 2am, reflections in puddles, shot on 35mm',
    'A wolf on a snowy ridge under the northern lights, long exposure, National Geographic style'
  ],
  edit: [
    'Make it a snowy winter night. Keep everything else the same.',
    'Turn the scene into golden hour, warm low sun and long shadows.',
    'Change the season to autumn, orange and red leaves everywhere.',
    'Turn it into a watercolor painting on textured paper.',
    'Remove the people in the background.',
    'Add a small neon sign that reads NORTHSTAR above the door.',
    'Make it look like a 1970s film photo, faded colors and grain.',
    'Replace the sky with a dramatic stormy sunset.'
  ],
  video: [
    'A red fox trotting through a misty pine forest at dawn, slow tracking shot, cinematic',
    'Waves crashing against black volcanic rocks, slow motion, overcast light, spray in the air',
    'A steaming cup of coffee on a windowsill, rain streaking the glass, shallow depth of field',
    'Drone shot gliding over a turquoise lagoon and white sand, bright midday sun',
    'Neon signs flickering on a rainy Tokyo street at night, people with umbrellas walking past',
    'A hot air balloon rising over misty hills at sunrise, gentle camera push-in',
    'Close-up of ink dropping into water, swirling clouds of color, macro, black background',
    'A paper boat drifting down a rain gutter, low angle, cinematic lighting'
  ],
  voice: [
    'Welcome back to Northstar. Tonight we are going somewhere new, so get comfortable, and let the story begin.',
    'In a world where every machine can dream, one small robot just wanted to learn how to paint the sunrise.',
    'Breaking news this evening: scientists have confirmed that cats do, in fact, understand every word you say. [chuckle] They simply choose to ignore it.',
    'Take a slow breath in. Hold it for a moment. And let it go. Feel your shoulders soften, and your thoughts begin to settle.',
    'Ladies and gentlemen, the doors are now closing. Please hold on, and enjoy the ride.'
  ],
  music: [
    'Warm lo-fi hip hop, dusty vinyl drums, mellow Rhodes, rainy night, 80 BPM',
    'Upbeat indie pop, bright jangly guitars, handclaps, female vocals, summer road trip',
    'Cinematic orchestral score, soaring strings, French horns, building to an epic climax',
    'Dark synthwave, pulsing analog bass, gated reverb drums, neon night drive, 100 BPM',
    'Acoustic folk ballad, fingerpicked guitar, soft male vocals, harmonica, campfire feel',
    'Smooth jazz trio, brushed drums, upright bass, late-night piano, relaxed',
    'Euphoric progressive house, rolling bassline, airy pads, big festival drop, 126 BPM',
    'Delta blues, slide guitar, stomping foot percussion, gritty raspy vocals'
  ],
  clip: [],
  cad: [
    'An L-bracket, 3 mm thick, 50 × 40 mm legs, two M5 clearance holes in each leg, 2 mm inside fillet',
    'A NEMA 17 motor mount plate, 5 mm thick, with the 31 mm bolt pattern and a 22 mm center bore',
    'A cable clip for a 6 mm cable that screws down with one M4 countersunk screw',
    'A round enclosure lid, 80 mm across, 3 mm wall, with a 2 mm lip that fits inside an 74 mm opening',
    'A 20 mm cube with a 10 mm through hole on every face, edges chamfered 1 mm',
    'A spacer, 12 mm outside, 5.3 mm hole, 15 mm long'
  ]
};

/* ---------------- settings ---------------- */
// One-time move of this browser's saved settings from before the 2026-12-10 rename (lumen.* keys -> northstar.*).
try { for (const k of Object.keys(localStorage)) if (k.startsWith('lumen.')) { const n = 'northstar.' + k.slice(6); if (localStorage.getItem(n) === null) localStorage.setItem(n, localStorage.getItem(k)); localStorage.removeItem(k); } } catch {}
const store = {
  get(k, d) { try { const v = localStorage.getItem('northstar.' + k); return v == null ? d : JSON.parse(v); } catch { return d; } },
  set(k, v) { try { localStorage.setItem('northstar.' + k, JSON.stringify(v)); } catch {} }
};
const DEFAULTS = {
  mode: 'image', filter: 'all',
  image: { prompt: '', model: DEFAULT_MODEL, ratio: '1:1', size: 'standard', count: 1, steps: Object.fromEntries(Object.entries(STEP_RANGE).map(([k, v]) => [k, v[2]])), format: 'png', seed: '', seedLock: false },
  edit: { prompt: '', size: 'draft', steps: 40, seed: '', seedLock: false, srcId: null, v21: true, model: '' },
  video: { prompt: '', shape: '16:9', res: '480', len: '2', steps: 20, seed: '', seedLock: false, srcId: null },
  voice: { text: '', voice: '', temp: 0.8, scriptOn: true, scriptIdx: 0, scriptText: '' },
  music: { prompt: '', lyrics: '', instrumental: false, auto: true, duration: 60, seed: '', seedLock: false },
  clip: { prompt: '', count: 3, ratio: '9:16', style: 'bold_pop', source: 'link', len: 0 },
  cad: { prompt: '', tries: 3, limit: 60, write: 600, think: false, check: true, from: null, writer: '', kind: 'code', mesh: '', size: 100, unit: 'mm', meshStop: 600, preview: true, srcId: null }
};
const cfg = (() => {
  const saved = store.get('settings2', null);
  const c = JSON.parse(JSON.stringify(DEFAULTS));
  if (saved) { for (const k of Object.keys(c)) { if (saved[k] == null) continue; c[k] = typeof c[k] === 'object' ? Object.assign(c[k], saved[k]) : saved[k]; } }
  else {
    const old = store.get('settings', null);   // v1 page
    if (old) Object.assign(c.image, { prompt: old.prompt || '', ratio: old.ratio || '1:1', size: old.size || 'standard', count: old.count || 1,
      format: old.format || 'png', seed: old.seed || '', seedLock: !!old.seedLock, steps: Object.assign({}, DEFAULTS.image.steps) });
  }
  if (typeof c.image.steps !== 'object') c.image.steps = Object.assign({}, DEFAULTS.image.steps);
  if (!IMG_MODELS.some(m => m[0] === c.image.model)) c.image.model = DEFAULT_MODEL;
  if (!MODES.some(m => m.key === c.mode)) c.mode = 'image';
  if (c.edit.model) useEditModel(c.edit.model);   // the edit model you picked last, if it is still there
  { const [lo, hi, def] = stepRange(EDIT_PROFILE);   // a stored step count outside the edit model's range (another model's) resets to its default
    if (!c.edit.v21 || !(+c.edit.steps >= lo && +c.edit.steps <= hi)) { c.edit.v21 = true; c.edit.steps = def; } }
  return c;
})();
const save = () => store.set('settings2', cfg);

/* ---------------- api ---------------- */
async function req(url, opts = {}) {
  const r = await fetch(url, Object.assign({ cache: 'no-store' }, opts));
  let d = null; try { d = await r.json(); } catch {}
  if (!r.ok) { const e = new Error((d && (d.error || d.message)) || `HTTP ${r.status}`); e.status = r.status; e.data = d; throw e; }
  return d;
}
const post = (url, body, headers = {}) => req(url, { method: 'POST', headers: Object.assign({ 'Content-Type': 'application/json' }, headers), body: JSON.stringify(body || {}) });
// The waiting list on the computer (the engine room): what you ask for is written down there at once and made in turn, also with this
// page closed. The page names each ask, so sending it again after a lost connection never makes it twice.
const lineOn = () => !!(S.st && S.st.queue);
// This page's name on that computer. Everybody who waits for a model has one wish there: it is said again every few seconds while this page
// waits (`again`: the same press, not a new one), and taken back when you change your mind.
const PAGE_ID = [...crypto.getRandomValues(new Uint8Array(12))].map(n => 'abcdefghijklmnopqrstuvwxyz012345'[n & 31]).join('');
const unwish = () => { if (lineOn()) post('/gw/use', { cancel: true, page: PAGE_ID }).catch(() => {}); };
// Clip and 3D models can't be put back into the line: whoever takes the card from them ends them for good.
const lost = () => { const h = lineOn() && (S.st.holds || [])[0]; return h ? ({ clip: 'the clips being made', mesh: 'the 3D model being made', cad: 'the 3D model being made' }[h] || 'the work of another program') : ''; };
async function ask(url, body, headers = {}) {
  const h = Object.assign({ 'X-Northstar-Ask': 'j_' + [...crypto.getRandomValues(new Uint8Array(20))].map(n => 'abcdefghijklmnopqrstuvwxyz012345'[n & 31]).join('') }, headers);
  for (let n = 0; ; n++) {
    try { return await post(url, body, h); }
    catch (e) { if (e.status || !lineOn() || n > 4) throw e; await sleep(700 * (n + 1)); }
  }
}
// Debug log: what this page saw (drops, retries, sleep/wake), never message text. Kept in localStorage until
// the desktop has it, so events from a lost connection arrive later. Ends up in logs\chat-debug.log.
const Dbg = (() => {
  const V = 'b1203a', tag = Math.random().toString(36).slice(2, 6); let q = store.get('dbg', []), t = 0, busy = false;
  if (!Array.isArray(q)) q = [];
  function log(msg) {
    q.push(`${new Date().toISOString().slice(11, 23)} ${V}/${tag} ${String(msg).slice(0, 300)}`);
    if (q.length > 300) q = q.slice(-300);
    store.set('dbg', q); clearTimeout(t); t = setTimeout(flush, 1500);
  }
  async function flush() {
    if (busy || !q.length || document.hidden) return;
    busy = true; const batch = q.slice(0, 100);
    try { await req('/gw/debug', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ lines: batch }) }); q = q.slice(batch.length); store.set('dbg', q); }
    catch {}
    busy = false; if (q.length) { clearTimeout(t); t = setTimeout(flush, 5000); }
  }
  for (const e of ['visibilitychange', 'freeze', 'resume']) document.addEventListener(e, () => { log(`${e} hidden=${document.hidden}`); if (!document.hidden) setTimeout(flush, 500); });
  for (const e of ['pagehide', 'pageshow', 'online', 'offline']) addEventListener(e, x => log(`${e}${x.persisted ? ' persisted' : ''}`));
  addEventListener('error', e => log(`jserror ${e.message} @${String(e.filename || '').split('/').pop()}:${e.lineno}`));
  addEventListener('unhandledrejection', e => log(`rejection ${(e.reason && (e.reason.name + ': ' + e.reason.message)) || e.reason}`));
  log(`loaded standalone=${!!navigator.standalone} ua=${navigator.userAgent.slice(0, 140)}`);
  return { log };
})();
const api = {
  // A connection that hangs (a changed network) counts as no connection after 8 seconds. Long requests have no limit.
  status: () => req('/gw/status', { signal: AbortSignal.timeout && AbortSignal.timeout(8000) }),
  use: (engine, profile, force, again) => post('/gw/use', { engine, profile: profile || '', force: !!force, page: PAGE_ID, again: !!again }),
  unload: force => post('/gw/unload', { force: !!force }),
  gallery: () => req('/gw/gallery'),
  remove: ids => post('/gw/delete', { ids }),
  restore: ids => post('/gw/restore', { ids }),
  // A header carries plain letters only: any other one in a model's name goes as \uXXXX, which JSON reads the same.
  submit: (kind, body, meta) => ask('/sdcpp/v1/' + kind, body, { 'X-Northstar-Meta': JSON.stringify(meta || {}).replace(/[^\x20-\x7e]/g, c => '\\u' + c.charCodeAt(0).toString(16).padStart(4, '0')) }),
  job: id => req('/sdcpp/v1/jobs/' + encodeURIComponent(id)),
  cancel: id => req('/sdcpp/v1/jobs/' + encodeURIComponent(id) + '/cancel', { method: 'POST' }),
  upscale: (id, repeats) => ask('/gw/upscale', { id, repeats: repeats || 1 }),
  tts: body => ask('/gw/voice/tts', body),
  voices: () => req('/gw/voice/voices'),
  addVoice: (name, wav) => post('/gw/voice/voices', { name, wav }),
  delVoice: name => post('/gw/voice/delete', { name }),
  music: body => ask('/gw/music', body),
  task: id => req('/gw/task/' + encodeURIComponent(id)),
  clip: body => post('/gw/clip', body),
  clipCancel: task => post('/gw/clip/cancel', { task }),
  jobNow: id => post('/api/v1/jobs/' + encodeURIComponent(id) + '/now'),
  taskCancel: task => post('/gw/task/cancel', { task }),
  clipDiscard: upload => post('/gw/clip/discard', { upload }),
  cad: body => post('/gw/cad', body),
  cadCancel: task => post('/gw/cad/cancel', { task })
};
const fileUrl = rel => '/gw/file/' + String(rel).split('/').map(encodeURIComponent).join('/');

/* ---------------- state ---------------- */
const S = {
  st: null, reachable: true, pending: null, dismissed: null, autoWoke: false,
  gallery: [], ids: new Set(), filtered: [], rendered: 0, savedCount: -1, query: '', selecting: false, sel: new Set(),
  jobs: new Map(), tasks: new Map(), seen: new Set(), activeId: null, pumping: false,
  shown: null, lbList: [], lbIndex: -1,
  src: { edit: null, video: null }, pickFor: null,
  voices: store.get('voices', []), voicesLoaded: false
};

/* ---------------- helpers ---------------- */
const r64 = v => Math.max(256, Math.round(v / 64) * 64);
const r16 = v => Math.max(256, Math.round(v / 16) * 16);
const randSeed = () => Math.floor(Math.random() * 2147483647);
const kindOf = it => (it && it.kind) || 'image';
const isAudio = it => ['voice', 'music'].includes(kindOf(it));
function dims(ratioKey = cfg.image.ratio, sizeKey = cfg.image.size, model = cfg.image.model) {
  const [, a, b] = RATIOS.find(r => r[0] === ratioKey) || RATIOS[0];
  const mp = SIZE_MP[model] ? (SIZE_MP[model][sizeKey] || 4.0) : (SIZES.find(s => s[0] === sizeKey) || SIZES[1])[2];
  const px = mp * 1024 * 1024;
  return { w: r64(Math.sqrt(px * a / b)), h: r64(Math.sqrt(px * b / a)) };
}
function editDims() {
  const s = S.src.edit; if (!s) return null;
  const mp = (EDIT_SIZES.find(x => x[0] === cfg.edit.size) || EDIT_SIZES[1])[2];
  const ar = s.w / s.h, px = mp * 1048576;
  return { w: r16(Math.sqrt(px * ar)), h: r16(Math.sqrt(px / ar)) };
}
function vidDims() { const [w, h] = VID_DIMS[vidRes(cfg.video.res)][cfg.video.shape]; return { w, h }; }
const vidFrames = () => (VID_LEN.find(l => l[0] === cfg.video.len) || VID_LEN[0])[2];
function fmtMs(ms) { if (!ms) return '—'; const s = ms / 1000; return s < 59.95 ? s.toFixed(1) + 's' : (Math.floor(s / 60) + (Math.round(s % 60) === 60 ? 1 : 0)) + 'm ' + (Math.round(s % 60) % 60) + 's'; }
function fmtDur(s) { s = Math.max(0, Math.round(+s || 0)); return Math.floor(s / 60) + ':' + String(s % 60).padStart(2, '0'); }
function fmtBytes(b) { if (!b) return '—'; return b > 1048576 ? (b / 1048576).toFixed(1) + ' MB' : Math.round(b / 1024) + ' KB'; }
function fmtEst(sec) { if (!sec || !isFinite(sec)) return ''; return sec < 60 ? '≈ ' + (sec < 10 ? sec.toFixed(1) : Math.round(sec)) + 's' : '≈ ' + Math.round(sec / 60) + ' min'; }
function fmtDate(ms) {
  if (!ms) return '—';
  const d = new Date(ms), now = new Date();
  const t = d.toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' });
  if (d.toDateString() === now.toDateString()) return 'Today, ' + t;
  const y = new Date(now); y.setDate(now.getDate() - 1);
  if (d.toDateString() === y.toDateString()) return 'Yesterday, ' + t;
  return d.toLocaleDateString([], { month: 'short', day: 'numeric', year: d.getFullYear() === now.getFullYear() ? undefined : 'numeric' }) + ', ' + t;
}
function hue(id) { let h = 0; for (const c of String(id)) h = (h * 31 + c.charCodeAt(0)) >>> 0; return h % 360; }
function coverBg(it) { const h = hue(it.id); return `linear-gradient(135deg, hsl(${h} 80% 62%), hsl(${(h + 55) % 360} 70% 42%) 55%, hsl(${(h + 110) % 360} 65% 26%))`; }
// The tools' own error text, turned into what happened and what to try. The original goes to the desktop log.
const PLAIN_ERRORS = [
  [/no speech (was )?detected/i, "This video has no talking to caption (it may be mostly music). Try a video where people speak."],
  [/sign in to confirm|sign-in check|not a bot/i, "YouTube wants to check you're not a bot. Try again later, or save the video and upload the file instead."],
  [/being used by another process|file is in use|sharing violation/i, 'That file is still open somewhere, maybe playing on another device. Close it and try again.'],
  [/out of memory|\boom\b|cudaMalloc failed|failed to allocate/i, "The GPU ran out of memory. Close games or other GPU apps (or unload with the power button), then try again."],
  [/llama-server exited|chat model stopped while answering/i, 'The chat model stopped unexpectedly. Press Regenerate to try again.'],
  [/not enough space|no space left|disk (is )?full/i, "Your computer's disk is full. Free some space, then try again."],
  [/no connection could be made|actively refused|connection refused|econnrefused|unable to connect to the remote server/i, "The model isn't running right now. Load it (open its mode, or the power button), then try again."],
  [/^(media-busy|mesh-job|agent-job)$/, 'Your computer is still making something. Let it finish or cancel it, then try again.'],
  [/cannot find an overload|cannot convert|you cannot call a method on a null/i, 'Something went wrong on your computer. Try again. If it keeps happening, the details are in the Northstar log.'],
];
function plainError(msg) { const s = String(msg || ''); for (const [re, say] of PLAIN_ERRORS) if (re.test(s)) return say; return s; }
function toast(msg, kind = 'ok', ms = 3600, action) {
  if (kind === 'error') { Dbg.log('error shown: ' + msg); msg = plainError(msg); }   // raw text lands in chat-debug.log
  const t = el('div', 'toast ' + kind); t.append(el('i'), el('span', null, msg));
  if (action) {   // e.g. { label: 'Undo', fn }: one tap, then the toast goes
    const a = el('button', 't-act', action.label); a.type = 'button';
    a.onclick = () => { a.disabled = true; t.classList.add('out'); setTimeout(() => t.remove(), 320); action.fn(); };
    t.append(a);
  }
  // An open viewer or sheet sits on the top layer and hides #toasts: show the message inside it instead.
  const dlg = [...document.querySelectorAll('dialog[open]')].pop();
  let host = $('#toasts');
  if (dlg) { host = dlg.querySelector(':scope > .toasts') || dlg.appendChild(el('div', 'toasts')); host.setAttribute('aria-live', 'polite'); }
  host.append(t);
  // At most two at once: a third pushes the oldest out, so a quick run of them can't cover the page (phones show them on top).
  const live = [...host.querySelectorAll(':scope > .toast:not(.out)')];
  for (const o of live.slice(0, -2)) { o.classList.add('out'); setTimeout(() => o.remove(), 320); }
  setTimeout(() => { t.classList.add('out'); setTimeout(() => t.remove(), 320); }, ms);
}
function shake(node) { node.classList.remove('shake'); void node.offsetWidth; node.classList.add('shake'); }
function downloadName(it) {
  const ext = String(it.file).split('.').pop();
  const tag = kindOf(it) === 'image' ? (it.seed || 'x') : kindOf(it);
  return `${BRAND.slug}-${tag}-${String(it.id).replace(/[^\w-]/g, '').slice(-12)}.${ext}`;
}
function itemTitle(it) { return (it.prompt || '').trim() || (kindOf(it) === 'music' ? 'Untitled song' : 'Untitled'); }

/* ---------------- time estimates (learned from the archive, so from this computer's own runs) ---------------- */
const FALLBACK_RATE = { edit: 2500, voice: 45, upscale: null };   // ms per unit, from first benchmarks
function median(a) { if (!a.length) return null; a.sort((x, y) => x - y); return a[Math.floor(a.length / 2)]; }
function rateFor(test, unit) {
  const byJob = new Map(), rates = [];
  for (const g of S.gallery.slice(0, 250)) {
    if (!g.ms || !test(g)) continue;
    const key = g.job || g.id, u = unit(g);
    if (!(u > 0)) continue;
    const j = byJob.get(key) || { ms: g.ms, u: 0 }; j.u += u; byJob.set(key, j);
  }
  for (const j of byJob.values()) rates.push(j.ms / j.u);
  return median(rates);
}
const mp = (w, h) => w * h / 1048576;
function estimate(mode) {
  let r, u;
  if (mode === 'image') {
    const { w, h } = dims(), steps = cfg.image.steps[cfg.image.model];
    r = rateFor(g => kindOf(g) === 'image' && (g.mode || 'create') === 'create' && profileOf(g) === cfg.image.model, g => mp(g.width, g.height) * (g.steps || 8));
    u = mp(w, h) * steps * cfg.image.count;
  } else if (mode === 'edit') {
    const d = editDims(); if (!d) return null;
    r = rateFor(g => g.mode === 'edit' && g.model === PROFILE_LABEL.edit, g => mp(g.width, g.height) * (g.steps || 40)) || FALLBACK_RATE.edit;
    u = mp(d.w, d.h) * cfg.edit.steps;
  } else if (mode === 'video') {
    const { w, h } = vidDims();
    r = rateFor(g => kindOf(g) === 'video' && g.mode !== 'clip', g => mp(g.width, g.height) * (g.frames || 49) * (g.steps || 20));
    u = mp(w, h) * vidFrames() * cfg.video.steps;
  } else if (mode === 'voice') {
    r = rateFor(g => kindOf(g) === 'voice', g => (g.prompt || '').length) || FALLBACK_RATE.voice;
    u = $('#voiceText').value.trim().length;
  } else if (mode === 'music') {
    r = rateFor(g => kindOf(g) === 'music', g => g.duration || 60);
    u = cfg.music.duration;
  }
  return r && u ? r * u / 1000 : null;
}
