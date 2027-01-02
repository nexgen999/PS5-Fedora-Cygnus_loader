// Mode démonstration (navigateur, développement uniquement).
// Reproduit les commandes Tauri avec des données d'exemple pour prévisualiser l'interface.

import demoData from './demo-data.json';

const STORAGE_KEY = 'cygnus-loader-demo-v1';
const ALL_ENTRIES = (demoData.entries || []).map((e) => ({ ...e }));
const GENERATED_AT = demoData.generatedAt || '2027-01-01T20:36:48.195Z';

const FRIENDLY_SOURCES = {
  blackbox: 'BlackBox Catalog', pippo: 'Pippo Catalog', dlps: 'DLPS Catalog', pfs: 'PFS Catalog',
  superpsx: 'SuperPSX Catalog', padrino: 'Padrino Store', evox: 'evoX-CoreOS APPS',
  homebrew: 'Prospero Store (homebrew)', ps3: 'PS3 Store', nopaystation: 'NoPayStation',
};

const PLUGINS = [
  { id: 'archive_org', displayName: 'Internet Archive', description: 'archive.org et ses sous-domaines de téléchargement (reprise, vérification de taille).', generic: false },
  { id: 'zeus_playstation', displayName: 'PlayStation CDN · Zeus', description: 'zeus.dl.playstation.net : en-têtes PlayStation, reprise par plage, vérification du fichier.', generic: false },
  { id: 'gs_playstation', displayName: 'PlayStation CDN · GS', description: 'gs.ww.np.dl.playstation.net : noms de fichiers PS3/PSV/PSP, reprise et contrôle de taille.', generic: false },
  { id: 'github_raw', displayName: 'GitHub (raw)', description: 'raw.githubusercontent.com : téléchargement direct avec reprise.', generic: false },
  { id: 'generic_http', displayName: 'HTTP générique', description: 'Tout autre hôte http(s), y compris les hôtes inconnus. Jamais bloqué.', generic: true },
];

const DEMO_HISTORY = () => {
  const now = Date.now();
  const dest = '/home/demo/Téléchargements/Cygnus-Loader';
  return [
    {
      id: 'hist-demo-2', downloadId: 'demo-2', title: 'The Witcher 3: Wild Hunt (PS5)', name: 'The Witcher 3 - Wild Hunt [PPSA03977].pkg',
      url: 'https://archive.org/download/ppsa-03977-witcher3/PPSA03977.pkg', dest: `${dest}/The Witcher 3 - Wild Hunt [PPSA03977].pkg`,
      folder: dest, size: 48234496000, date: new Date(now - 2 * 3600 * 1000).toISOString(), status: 'completed', host: 'archive.org', error: null,
    },
    {
      id: 'hist-demo-1', downloadId: 'demo-1', title: 'Ridge Racer', name: 'Ridge Racer (Mise à jour) [PCSG00001].pkg',
      url: 'https://gs.ww.np.dl.playstation.net/ppkg/UP0700-PCSG00001_00-RIDGERACER000000-PATCH.pkg', dest: `${dest}/Ridge Racer (Mise à jour) [PCSG00001].pkg`,
      folder: dest, size: 18350080, date: new Date(now - 26 * 3600 * 1000).toISOString(), status: 'failed', host: 'gs.ww.np.dl.playstation.net', error: 'Connexion interrompue (démo).',
    },
  ];
};

function normalizeToken(value) {
  return String(value || '').normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase().trim();
}

function friendlySource(source) {
  return FRIENDLY_SOURCES[source] || source || 'Source inconnue';
}

function isNpsSource(source) {
  return String(source || '').toLowerCase().startsWith('nps-');
}

function kindOf(entry) {
  const nps = normalizeToken(entry.npsType || '');
  if (nps === 'dlc' || nps.includes('contenu')) return 'dlc';
  if (nps.includes('mise a jour') || nps === 'mise-a-jour' || nps === 'update' || nps === 'patch') return 'update';
  if (nps === 'jeu' || nps === 'game' || nps === 'base game') return 'game';
  const links = (entry.links || []).map((l) => normalizeToken(l.type || ''));
  if (links.length && links.every((t) => t === 'dlc' || !t)) return 'dlc';
  if (links.length && links.every((t) => t === 'update' || t === 'mise a jour' || !t)) return 'update';
  if (!links.length && /dlc/i.test(entry.title || '')) return 'dlc';
  if (!links.length && /(update|patch|mise à jour)/i.test(entry.title || '')) return 'update';
  return 'game';
}

function enrich(entry) {
  const category = entry.category || '';
  const source = entry.catalogSource || 'unknown';
  const isDefault = !entry.icon || /unsplash/i.test(entry.icon) || entry.iconIsDefault === true;
  return {
    ...entry,
    id: entry.id || `${source}:${entry.titleId || entry.title}`,
    title: entry.title || entry.titleId || 'Sans titre',
    titleId: entry.titleId || '',
    normalizedTitle: entry.normalizedTitle || normalizeToken(entry.title || ''),
    category,
    catalogSource: source,
    catalogSourceName: entry.catalogSourceName || friendlySource(source),
    version: entry.version || '',
    size: entry.size || '',
    sizeBytes: Number(entry.sizeBytes) || 0,
    releaseDate: entry.releaseDate || null,
    genres: Array.isArray(entry.genres) ? entry.genres : [],
    icon: isDefault ? null : entry.icon,
    banner: entry.banner || null,
    screenshots: Array.isArray(entry.screenshots) ? entry.screenshots.filter(Boolean) : [],
    description: entry.description || '',
    links: Array.isArray(entry.links) ? entry.links.filter((l) => l && l.url) : [],
    hasUpdates: !!entry.hasUpdates,
    rating: entry.rating ?? null,
    metacritic: entry.metacritic ?? null,
    developers: Array.isArray(entry.developers) ? entry.developers : [],
    publishers: Array.isArray(entry.publishers) ? entry.publishers : [],
    tags: Array.isArray(entry.tags) ? entry.tags : [],
    npsType: entry.npsType || null,
    rap: entry.rap || null,
    iconIsDefault: isDefault,
  };
}

const ENTRIES = ALL_ENTRIES.map(enrich);

function summary(e) {
  return {
    id: e.id, titleId: e.titleId, title: e.title, category: e.category, catalogSource: e.catalogSource,
    catalogSourceName: e.catalogSourceName, version: e.version, size: e.size, sizeBytes: e.sizeBytes,
    releaseDate: e.releaseDate, genres: e.genres, icon: e.icon, banner: e.banner, hasUpdates: e.hasUpdates,
    rating: e.rating, metacritic: e.metacritic, npsType: e.npsType, kind: kindOf(e),
  };
}

function buildFacets(entries) {
  const cats = new Map();
  const sources = new Map();
  const types = new Map();
  const genres = new Map();
  for (const e of entries) {
    if (e.category.trim()) {
      const key = e.category.toLowerCase();
      const slot = cats.get(key) || { value: e.category, label: e.category, count: 0 };
      slot.count += 1;
      cats.set(key, slot);
    }
    if (e.catalogSource.trim()) {
      const key = e.catalogSource.toLowerCase();
      const slot = sources.get(key) || { value: e.catalogSource, label: e.catalogSourceName || e.catalogSource, count: 0 };
      slot.count += 1;
      sources.set(key, slot);
    }
    if (e.npsType) {
      const key = e.npsType.toLowerCase();
      const slot = types.get(key) || { value: e.npsType, label: e.npsType, count: 0 };
      slot.count += 1;
      types.set(key, slot);
    }
    const seen = new Set();
    for (const raw of e.genres) {
      const g = String(raw).trim();
      if (!g) continue;
      const key = g.toLowerCase();
      if (seen.has(key)) continue;
      seen.add(key);
      const slot = genres.get(key) || { value: g, label: g, count: 0 };
      slot.count += 1;
      genres.set(key, slot);
    }
  }
  const priority = ['PS5', 'PS4', 'PS3', 'PSV', 'PSP', 'PSX', 'PSM', 'Homebrew'];
  const categories = [...cats.values()].sort((a, b) => {
    const pa = priority.findIndex((p) => p.toLowerCase() === a.value.toLowerCase());
    const pb = priority.findIndex((p) => p.toLowerCase() === b.value.toLowerCase());
    return (pa < 0 ? 99 : pa) - (pb < 0 ? 99 : pb) || a.label.toLowerCase().localeCompare(b.label.toLowerCase());
  });
  const sourceList = [...sources.values()].sort((a, b) => a.label.toLowerCase().localeCompare(b.label.toLowerCase()));
  const typeOrder = ['jeu', 'dlc', 'mise à jour'];
  const npsTypes = [...types.values()].sort((a, b) => {
    const pa = typeOrder.findIndex((p) => p === a.value.toLowerCase());
    const pb = typeOrder.findIndex((p) => p === b.value.toLowerCase());
    return (pa < 0 ? 99 : pa) - (pb < 0 ? 99 : pb) || a.label.localeCompare(b.label);
  });
  const genreList = [...genres.values()].sort((a, b) => b.count - a.count || a.label.toLowerCase().localeCompare(b.label.toLowerCase()));
  return { categories, sources: sourceList, npsTypes, genres: genreList, totalLoaded: entries.length };
}

function cleanFilter(value) {
  const raw = String(value ?? '').trim();
  if (!raw || raw.toLowerCase() === 'all' || raw.toLowerCase() === 'tous') return null;
  return raw.toLowerCase();
}

function matches(entry, q, favSet) {
  if (q.favoritesOnly && !favSet.has(entry.id)) return false;
  const cat = cleanFilter(q.category);
  if (cat && entry.category.toLowerCase() !== cat) return false;
  const src = cleanFilter(q.source);
  if (src && entry.catalogSource.toLowerCase() !== src) return false;
  const nps = cleanFilter(q.npsType);
  if (nps && String(entry.npsType || '').toLowerCase() !== nps) return false;
  const genre = cleanFilter(q.genre);
  if (genre && !entry.genres.some((g) => g.toLowerCase() === genre)) return false;
  const needle = String(q.search || '').trim().toLowerCase();
  if (needle) {
    const inTitle = entry.title.toLowerCase().includes(needle);
    const inNorm = entry.normalizedTitle.toLowerCase().includes(needle);
    const inId = entry.titleId.toLowerCase().includes(needle);
    const inDesc = entry.description.toLowerCase().includes(needle);
    const inGenre = entry.genres.some((g) => g.toLowerCase().includes(needle));
    if (!(inTitle || inNorm || inId || inDesc || inGenre)) return false;
  }
  return true;
}

function sortEntries(list, sort) {
  const byTitle = (a, b) => a.title.toLowerCase().localeCompare(b.title.toLowerCase()) || a.id.localeCompare(b.id);
  const s = String(sort || 'date-desc').toLowerCase();
  const arr = [...list];
  if (s === 'title-desc') arr.sort((a, b) => byTitle(b, a));
  else if (s === 'title-asc') arr.sort(byTitle);
  else if (s === 'rating-desc' || s === 'rating') {
    arr.sort((a, b) => ((b.metacritic || 0) + (b.rating || 0) * 15) - ((a.metacritic || 0) + (a.rating || 0) * 15) || byTitle(a, b));
  } else if (s === 'size-desc') arr.sort((a, b) => b.sizeBytes - a.sizeBytes || byTitle(a, b));
  else if (s === 'size-asc') arr.sort((a, b) => a.sizeBytes - b.sizeBytes || byTitle(a, b));
  else if (s === 'date-asc') {
    arr.sort((a, b) => {
      if (a.releaseDate && b.releaseDate) return a.releaseDate.localeCompare(b.releaseDate) || byTitle(a, b);
      if (a.releaseDate) return -1;
      if (b.releaseDate) return 1;
      return byTitle(a, b);
    });
  } else {
    arr.sort((a, b) => {
      if (a.releaseDate && b.releaseDate) return b.releaseDate.localeCompare(a.releaseDate) || byTitle(a, b);
      if (a.releaseDate) return -1;
      if (b.releaseDate) return 1;
      return byTitle(a, b);
    });
  }
  return arr;
}

function featuredScore(e) {
  let score = 0;
  if (e.banner) score += 45;
  if (e.icon) score += 20;
  score += Math.min(Math.max(e.metacritic || 0, 0), 100) * 0.6;
  score += Math.min(Math.max(e.rating || 0, 0), 5) * 8;
  if (e.category.toLowerCase() === 'ps5') score += 18;
  if (e.releaseDate) score += 3;
  return score;
}

function kindRank(kind) {
  return kind === 'game' ? 0 : kind === 'update' ? 1 : kind === 'dlc' ? 2 : 3;
}

function sortGroup(list) {
  return [...list].sort((a, b) => kindRank(kindOf(a)) - kindRank(kindOf(b))
    || a.catalogSourceName.toLowerCase().localeCompare(b.catalogSourceName.toLowerCase())
    || a.title.toLowerCase().localeCompare(b.title.toLowerCase())
    || a.version.localeCompare(b.version));
}

function parseSizeText(text) {
  const m = String(text || '').trim().match(/^([\d.,]+)\s*(B|KB|MB|GB|TB|Ko|Mo|Go|To)?/i);
  if (!m) return 0;
  const value = parseFloat(m[1].replace(',', '.'));
  if (!Number.isFinite(value)) return 0;
  const unit = (m[2] || 'B').toLowerCase();
  const mult = { b: 1, kb: 1024, ko: 1024, mb: 1024 ** 2, mo: 1024 ** 2, gb: 1024 ** 3, go: 1024 ** 3, tb: 1024 ** 4, to: 1024 ** 4 }[unit] || 1;
  return Math.round(value * mult);
}

function clamp(v, min, max) { return Math.min(max, Math.max(min, v)); }
function hashString(text) {
  let h = 2166136261;
  for (let i = 0; i < text.length; i += 1) {
    h ^= text.charCodeAt(i);
    h = Math.imul(h, 16777619);
  }
  return Math.abs(h);
}

function cleanFilename(raw, url) {
  let name = String(raw || '').trim();
  if (!name) {
    try {
      const p = new URL(url);
      name = decodeURIComponent(p.pathname.split('/').filter(Boolean).pop() || '');
    } catch { name = ''; }
  }
  if (!name) name = 'telechargement.bin';
  name = name.replace(/[\\/:*?"<>|\u0000-\u001f]/g, '_').replace(/\s+/g, ' ').trim().replace(/^\.+|\.+$/g, '');
  if (!name) name = 'telechargement.bin';
  // Extension reprise de l'URL si le nom n'en a pas.
  if (!/\.[a-zA-Z0-9]{1,8}$/.test(name)) {
    try {
      const base = new URL(url).pathname.split('/').filter(Boolean).pop() || '';
      const ext = base.match(/(\.[a-zA-Z0-9]{1,8})$/);
      if (ext) name += ext[1];
    } catch { /* rien */ }
  }
  if (name.length > 120) {
    const dot = name.lastIndexOf('.');
    const ext = dot > 0 && name.length - dot <= 9 ? name.slice(dot) : '';
    name = name.slice(0, 120 - ext.length).replace(/[ .]+$/g, '') + ext;
  }
  return name;
}

function hostFor(url) {
  try {
    const host = new URL(url).hostname.toLowerCase();
    if (host === 'archive.org' || host.endsWith('.archive.org')) return { hostId: 'archive_org', hostName: 'Internet Archive' };
    if (host === 'zeus.dl.playstation.net') return { hostId: 'zeus_playstation', hostName: 'PlayStation CDN · Zeus' };
    if (host === 'gs.ww.np.dl.playstation.net') return { hostId: 'gs_playstation', hostName: 'PlayStation CDN · GS' };
    if (host === 'raw.githubusercontent.com') return { hostId: 'github_raw', hostName: 'GitHub (raw)' };
    return { hostId: 'generic_http', hostName: host || 'Hôte inconnu' };
  } catch {
    return { hostId: 'generic_http', hostName: 'Hôte inconnu' };
  }
}

export function createDemoBridge() {
  const listeners = new Map();
  const emit = (name, payload) => {
    const set = listeners.get(name);
    if (!set) return;
    for (const cb of set) setTimeout(() => { try { cb(payload); } catch (e) { console.warn(e); } }, 0);
  };

  const defaultSettings = {
    destDir: '/home/demo/Téléchargements/Cygnus-Loader',
    maxConcurrent: 3,
    segmented: true,
    catalogBaseUrl: 'https://nexgen999.github.io/evoX-CoreOS_Pegasus-Store/export/',
    language: 'auto',
    autoUpdateCatalog: true,
  };

  let state = { favorites: [], settings: { ...defaultSettings }, history: null };
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (raw) {
      const saved = JSON.parse(raw);
      state.favorites = Array.isArray(saved.favorites) ? saved.favorites : [];
      state.settings = { ...defaultSettings, ...(saved.settings || {}) };
      state.history = Array.isArray(saved.history) ? saved.history : null;
    }
  } catch { /* stockage indisponible */ }
  if (!state.history) state.history = DEMO_HISTORY();
  const persist = () => {
    try { localStorage.setItem(STORAGE_KEY, JSON.stringify({ favorites: state.favorites, settings: state.settings, history: state.history })); } catch { /* rien */ }
  };

  // Index des tailles de liens connus.
  const linkSizes = new Map();
  for (const e of ENTRIES) {
    for (const l of e.links) {
      if (l && l.url) linkSizes.set(l.url, parseSizeText(l.size) || e.sizeBytes || 0);
    }
  }

  // ---------------------------------------------------------------- catalogue

  const catalog = {
    loaded: false,
    loading: false,
    mode: 'light',
    entries: [],
    loadedAt: null,
    lastError: null,
    offline: false,
    pendingUpdate: null,
    updateAvailable: false,
  };

  function activeEntries() {
    return catalog.mode === 'full' ? ENTRIES : ENTRIES.filter((e) => !isNpsSource(e.catalogSource));
  }

  function status() {
    const mainEntries = ENTRIES.filter((e) => !isNpsSource(e.catalogSource)).length;
    const npsEntries = ENTRIES.length - mainEntries;
    return {
      loaded: catalog.loaded,
      mode: catalog.mode,
      generatedAt: catalog.loaded ? GENERATED_AT : null,
      entryCount: catalog.entries.length,
      totalEntries: 46934,
      mainEntries: 11346,
      npsEntries: 35588,
      filesTotal: 16,
      filesLoaded: catalog.loaded ? (catalog.mode === 'full' ? 1 : Math.max(1, new Set(catalog.entries.map((e) => e.category || 'base')).size)) : 0,
      loadedBytes: catalog.loaded ? catalog.entries.reduce((sum, e) => sum + (e.sizeBytes || 0), 0) : 0,
      categories: [...new Set(catalog.entries.map((e) => e.category).filter(Boolean))],
      npsTypes: [...new Set(catalog.entries.map((e) => e.npsType).filter(Boolean))],
      updateAvailable: catalog.updateAvailable,
      pendingUpdate: catalog.pendingUpdate,
      offline: catalog.offline,
      lastError: catalog.lastError,
      loadedAt: catalog.loadedAt,
      indexByCategory: buildFacets(activeEntries()).categories,
      indexBySource: buildFacets(activeEntries()).sources,
      indexByNpsType: buildFacets(activeEntries()).npsTypes,
      _demoCounts: { mainEntries, npsEntries },
    };
  }

  function load(mode) {
    const nextMode = String(mode || 'light').toLowerCase() === 'full' ? 'full' : 'light';
    return new Promise((resolve) => {
      catalog.loading = true;
      setTimeout(() => {
        catalog.mode = nextMode;
        catalog.entries = activeEntries();
        catalog.loaded = true;
        catalog.loadedAt = new Date().toISOString();
        catalog.lastError = null;
        catalog.offline = false;
        catalog.loading = false;
        catalog.updateAvailable = false;
        catalog.pendingUpdate = null;
        resolve({ status: status(), offline: false, downloadedFiles: [], reusedFiles: [] });
      }, nextMode === 'full' ? 420 : 220);
    });
  }

  // ---------------------------------------------------------------- téléchargements

  let seq = 1;
  const items = [];
  const speedHistory = [];
  let ticker = null;
  let idleTicks = 0;

  function eventSnapshot() {
    const active = items.filter((i) => i.status === 'running');
    return {
      items: items.map((i) => ({ ...i })),
      aggregateSpeedBps: active.reduce((sum, i) => sum + i.speedBps, 0),
      maxConcurrent: state.settings.maxConcurrent,
      segmented: !!state.settings.segmented,
      activeCount: active.length,
      queuedCount: items.filter((i) => i.status === 'queued').length,
      completedCount: items.filter((i) => i.status === 'completed').length,
      destDir: state.settings.destDir,
    };
  }

  function pushEvent() {
    const snap = eventSnapshot();
    emit('downloads-updated', snap);
    return snap;
  }

  function addHistory(item, statusValue, error) {
    state.history = [
      {
        id: `hist-${Date.now()}-${Math.floor(Math.random() * 1000)}`,
        downloadId: item.id, title: item.title || item.name, name: item.name, url: item.url, dest: item.dest,
        folder: item.destDir, size: item.total || item.received || 0, date: new Date().toISOString(),
        status: statusValue, host: item.hostName, error: error || null,
      },
      ...state.history,
    ];
    persist();
  }

  function baseNameNoExt(name) {
    return name.replace(/\.[a-zA-Z0-9]{1,8}$/, '').toLowerCase();
  }

  function uniqueName(name, destDir) {
    const taken = new Set(items.filter((i) => i.destDir === destDir && ['queued', 'running', 'paused', 'completed'].includes(i.status)).map((i) => i.name.toLowerCase()));
    if (!taken.has(name.toLowerCase())) return name;
    const dot = name.lastIndexOf('.');
    const stem = dot > 0 ? name.slice(0, dot) : name;
    const ext = dot > 0 ? name.slice(dot) : '';
    for (let n = 1; n < 1000; n += 1) {
      const candidate = `${stem} (${n})${ext}`;
      if (!taken.has(candidate.toLowerCase())) return candidate;
    }
    return `${baseNameNoExt(name)}-${Date.now()}${ext}`;
  }

  function startItem(item) {
    item.status = 'running';
    item.error = null;
    // Durée simulée : environ 16 secondes par fichier, avec une petite variation.
    const variation = 0.8 + (hashString(item.url) % 40) / 100;
    item._targetSpeed = Math.max(180 * 1024, Math.min(64 * 1024 * 1024, (item.total || 500e6) / (16 * variation)));
    item._phase = (hashString(item.id) % 628) / 100;
  }

  function pump() {
    const running = items.filter((i) => i.status === 'running');
    const capacity = clamp(Number(state.settings.maxConcurrent) || 3, 1, 6);
    let slots = capacity - running.length;
    if (slots <= 0) return;
    for (const item of items) {
      if (slots <= 0) break;
      if (item.status === 'queued') {
        startItem(item);
        slots -= 1;
      }
    }
  }

  function tick() {
    const dt = 0.25;
    let changed = false;
    for (const item of items) {
      if (item.status !== 'running') continue;
      changed = true;
      const t = performance.now() / 1000;
      const wave = 0.82 + 0.18 * Math.sin(t * 1.3 + (item._phase || 0));
      item.speedBps = Math.max(0, Math.round((item._targetSpeed || 0) * wave));
      item.received = Math.min(item.total, item.received + item.speedBps * dt);
      item.etaSecs = item.speedBps > 0 ? Math.max(0, Math.round((item.total - item.received) / item.speedBps)) : null;
      if (item.received >= item.total) {
        item.status = 'completed';
        item.speedBps = 0;
        item.etaSecs = 0;
        item.completedAt = new Date().toISOString();
        addHistory(item, 'completed', null);
        pump();
      }
    }
    const active = items.filter((i) => i.status === 'running');
    const speed = active.reduce((sum, i) => sum + i.speedBps, 0);
    speedHistory.push(speed);
    if (speedHistory.length > 2000) speedHistory.shift();
    if (changed) pushEvent();
    const anyRunning = items.some((i) => i.status === 'running' || i.status === 'queued');
    if (!anyRunning) idleTicks += 1;
    else idleTicks = 0;
    if (!anyRunning && idleTicks > 6 && ticker) {
      clearInterval(ticker);
      ticker = null;
      idleTicks = 0;
    }
  }

  function ensureTicker() {
    if (ticker) return;
    idleTicks = 0;
    ticker = setInterval(tick, 250);
  }

  function makeItem(req) {
    const url = String(req.url || '').trim();
    if (!/^https?:\/\//i.test(url)) throw new Error('Adresse invalide. Utilise http:// ou https://.');
    const destDir = String(req.destDir || req.dest_dir || state.settings.destDir || defaultSettings.destDir);
    const rawName = req.name || req.title || '';
    const name = uniqueName(cleanFilename(rawName, url), destDir);
    const host = hostFor(url);
    let total = linkSizes.get(url) || 0;
    if (!total) total = (1.2 + (hashString(url) % 80) / 10) * 1024 ** 3 * 0.35;
    total = Math.round(total);
    const id = `demo-dl-${Date.now().toString(36)}-${seq++}`;
    return {
      id, url, name, dest: `${destDir.replace(/\/+$/, '')}/${name}`, destDir,
      title: req.title || '', sourceId: req.sourceId || req.source_id || '', hostId: host.hostId, hostName: host.hostName,
      status: 'queued', received: 0, total, speedBps: 0, etaSecs: null, error: null,
      createdAt: new Date().toISOString(), completedAt: null, segmentCount: state.settings.segmented && total > 64 * 1024 * 1024 ? 4 : 1, retryCount: 0,
    };
  }

  function enqueueMany(requests) {
    const created = [];
    for (const req of requests || []) {
      const item = makeItem(req);
      items.push(item);
      created.push({ ...item });
    }
    pump();
    ensureTicker();
    pushEvent();
    return created;
  }

  async function invoke(name, args = {}) {
    switch (name) {
      case 'app_version': return '0.0.1';
      case 'get_bootstrap': {
        return {
          settings: { ...state.settings }, favorites: [...state.favorites], catalog: status(),
          downloads: eventSnapshot(), history: [...state.history], system: systemStats(), plugins: PLUGINS, version: '0.0.1',
          demo: true,
        };
      }
      case 'get_settings': return { ...state.settings };
      case 'update_settings': {
        const patch = args.patch || {};
        const next = { ...state.settings };
        if (patch.destDir !== undefined) next.destDir = String(patch.destDir || '').trim() || defaultSettings.destDir;
        if (patch.maxConcurrent !== undefined) next.maxConcurrent = clamp(Math.round(Number(patch.maxConcurrent) || 3), 1, 6);
        if (patch.segmented !== undefined) next.segmented = !!patch.segmented;
        if (patch.catalogBaseUrl !== undefined) {
          const url = String(patch.catalogBaseUrl || '').trim();
          if (!/^https?:\/\/\S+$/i.test(url)) throw new Error('Adresse invalide.');
          next.catalogBaseUrl = url.endsWith('/') ? url : `${url}/`;
        }
        if (patch.language !== undefined) next.language = String(patch.language || 'auto');
        if (patch.autoUpdateCatalog !== undefined) next.autoUpdateCatalog = !!patch.autoUpdateCatalog;
        state.settings = next;
        persist();
        pump();
        emit('settings-updated', { ...state.settings });
        pushEvent();
        return { ...state.settings };
      }
      case 'get_system_stats': return systemStats(args.destDir || args.dest_dir);
      case 'toggle_favorite': {
        const id = String(args.id || '');
        if (state.favorites.includes(id)) state.favorites = state.favorites.filter((f) => f !== id);
        else state.favorites = [...state.favorites, id];
        persist();
        return [...state.favorites];
      }
      case 'get_favorites': return [...state.favorites];
      case 'catalog_status': return status();
      case 'catalog_load': {
        const res = await load(args.mode);
        return res;
      }
      case 'catalog_check_update':
        return {
          available: false, currentGeneratedAt: catalog.loaded ? GENERATED_AT : null, remoteGeneratedAt: GENERATED_AT,
          indexChanged: false, changedFiles: [], newFiles: [], removedFiles: [], relevantFiles: 0, mode: catalog.mode,
        };
      case 'catalog_update': {
        const res = await load(catalog.mode);
        res.downloadedFiles = ['index.json'];
        return res;
      }
      case 'catalog_query': {
        const q = args.query || {};
        const favSet = new Set(state.favorites);
        const filtered = catalog.entries.filter((e) => matches(e, q, favSet));
        const sorted = sortEntries(filtered, q.sort);
        const total = sorted.length;
        const limit = q.limit ? clamp(Number(q.limit), 1, 120) : 60;
        const offset = Math.max(0, Number(q.offset) || 0);
        return {
          total, offset, limit, items: sorted.slice(offset, offset + limit).map(summary), facets: buildFacets(catalog.entries),
        };
      }
      case 'catalog_group': {
        const key = String(args.titleId ?? args.title_id ?? '').trim().toUpperCase();
        if (!key || key === 'N/A') return [];
        return sortGroup(catalog.entries.filter((e) => e.titleId.toUpperCase() === key)).map((e) => ({ ...e }));
      }
      case 'catalog_entry': {
        const e = catalog.entries.find((x) => x.id === args.id);
        return e ? { ...e } : null;
      }
      case 'catalog_featured': {
        const limit = clamp(Number(args.limit ?? 5) || 5, 1, 10);
        const candidates = catalog.entries.filter((e) => kindOf(e) === 'game' && (e.banner || e.icon));
        candidates.sort((a, b) => featuredScore(b) - featuredScore(a));
        const out = [];
        const seenTitles = new Set();
        for (const e of candidates) {
          const titleKey = e.title.toLowerCase();
          if (seenTitles.has(titleKey)) continue;
          seenTitles.add(titleKey);
          out.push({ ...e });
          if (out.length >= limit) break;
        }
        return out;
      }
      case 'cache_image':
        return { dataUrl: null, mime: null, cached: false, fallback: true, error: null };
      case 'clear_image_cache':
        return { bytes: 0, files: 0 };
      case 'downloads_snapshot': return eventSnapshot();
      case 'downloads_enqueue': {
        const created = enqueueMany([args.request || {}]);
        return created[0];
      }
      case 'downloads_enqueue_many': {
        return enqueueMany(args.requests || []);
      }
      case 'downloads_pause': {
        const item = items.find((i) => i.id === args.id);
        if (!item || !['running', 'queued'].includes(item.status)) return false;
        item.status = 'paused';
        item.speedBps = 0;
        item.etaSecs = null;
        pump();
        ensureTicker();
        pushEvent();
        return true;
      }
      case 'downloads_resume': {
        const item = items.find((i) => i.id === args.id);
        if (!item || item.status !== 'paused') return false;
        item.status = 'queued';
        pump();
        ensureTicker();
        pushEvent();
        return true;
      }
      case 'downloads_cancel': {
        const item = items.find((i) => i.id === args.id);
        if (!item || !['running', 'queued', 'paused'].includes(item.status)) return false;
        item.status = 'cancelled';
        item.speedBps = 0;
        item.etaSecs = null;
        addHistory(item, 'cancelled', null);
        pump();
        ensureTicker();
        pushEvent();
        return true;
      }
      case 'downloads_retry': {
        const item = items.find((i) => i.id === args.id);
        if (!item || !['failed', 'cancelled'].includes(item.status)) return false;
        item.status = 'queued';
        item.error = null;
        item.retryCount += 1;
        item.speedBps = 0;
        item.etaSecs = null;
        pump();
        ensureTicker();
        pushEvent();
        return true;
      }
      case 'downloads_remove': {
        const idx = items.findIndex((i) => i.id === args.id);
        if (idx < 0 || ['running', 'queued', 'paused'].includes(items[idx].status)) return false;
        items.splice(idx, 1);
        pushEvent();
        return true;
      }
      case 'downloads_clear_completed': {
        const before = items.length;
        for (let i = items.length - 1; i >= 0; i -= 1) {
          if (items[i].status === 'completed') items.splice(i, 1);
        }
        pushEvent();
        return before - items.length;
      }
      case 'history_list': return [...state.history];
      case 'history_clear': {
        state.history = [];
        persist();
        return null;
      }
      case 'open_external': {
        if (!/^https?:\/\//i.test(String(args.url || ''))) throw new Error('Adresse refusée.');
        window.open(args.url, '_blank', 'noopener,noreferrer');
        return null;
      }
      case 'open_folder': return null;
      default:
        throw new Error(`Commande inconnue en mode démo : ${name}`);
    }
  }

  function systemStats(destDir) {
    const target = destDir || state.settings.destDir;
    const usedDemo = target && target !== defaultSettings.destDir;
    return {
      diskFreeBytes: usedDemo ? 412 * 1024 ** 3 : 842 * 1024 ** 3,
      diskTotalBytes: 2 * 1024 ** 4,
      cacheBytes: 128.4 * 1024 ** 2,
      cacheFiles: 342,
      appDataDir: '/home/demo/.local/share/cygnus-loader',
      defaultDestDir: defaultSettings.destDir,
      catalogCacheDir: '/home/demo/.local/share/cygnus-loader/catalog',
      imageCacheDir: '/home/demo/.local/share/cygnus-loader/images',
      version: '0.0.1',
    };
  }

  function onListen(name, callback) {
    if (!listeners.has(name)) listeners.set(name, new Set());
    listeners.get(name).add(callback);
    return () => listeners.get(name)?.delete(callback);
  }

  async function listen(name, callback) {
    return onListen(name, callback);
  }

  return { invoke, listen, isDemo: true };
}
