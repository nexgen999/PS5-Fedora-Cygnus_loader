// État partagé de l'interface et petits utilitaires d'affichage.

import { t, formatNumber } from './i18n.js';
import {
  icon, esc, formatBytes, formatSpeed, formatDate, formatDuration, hostLabelFromUrl, yearOf,
  platformClass, kindLabel, statusLabel, fallbackCover, fallbackBanner, chooseCover, chooseBanner,
} from './ui.js';

export {
  esc, formatBytes, formatSpeed, formatDate, formatDuration, hostLabelFromUrl, yearOf, platformClass,
  kindLabel, statusLabel, fallbackCover, fallbackBanner, chooseCover, chooseBanner, icon, t, formatNumber,
};

// Préférences d'affichage de l'utilisateur (gardées dans le navigateur).
const PREFS_KEY = 'cygnus-ui-prefs-v1';

export const UI_PREF_DEFAULTS = {
  layout: 'grid', art: 'cover', columns: 0, rows: 4, cardSize: 'md',
  console: '', accent: 'cyan', showHints: true,
};

export function loadUiPrefs() {
  try {
    const raw = localStorage.getItem(PREFS_KEY);
    const saved = raw ? JSON.parse(raw) : null;
    return { ...UI_PREF_DEFAULTS, ...(saved && typeof saved === 'object' ? saved : {}) };
  } catch {
    return { ...UI_PREF_DEFAULTS };
  }
}

const initialPrefs = loadUiPrefs();

export const CARD_MIN = { sm: 136, md: 178, lg: 232 };

export function gridAttrs() {
  const p = state.uiPrefs;
  const layout = p.layout || 'grid';
  const cols = Number(p.columns) || 0;
  const style = `--card-min:${CARD_MIN[p.cardSize] || CARD_MIN.md}px;${cols && layout === 'grid' ? `--cols:${cols};` : ''}`;
  return { cls: `card-grid is-${layout}${cols && layout === 'grid' ? ' has-cols' : ''}`, style };
}

export function pageLimit() {
  const p = state.uiPrefs;
  const cols = Number(p.columns) || Math.max(2, Math.min(8, Math.round((typeof window !== 'undefined' ? window.innerWidth : 1280) / 210)));
  const rows = Math.max(1, Number(p.rows) || 4);
  return Math.max(6, Math.min(120, cols * rows));
}

export const state = {
  demo: false,
  version: '0.0.1',
  booting: true,
  bootError: null,
  view: 'dashboard',
  language: 'auto',
  uiPrefs: initialPrefs,
  sidebar: { open: false, tab: 'menu', returnFocus: null },
  consoleFeatured: [],
  subCatalogs: { key: '', items: [] },
  settings: null,
  favorites: new Set(),
  history: [],
  historySig: '',
  plugins: [],
  catalog: {
    loaded: false, mode: 'light', generatedAt: null, entryCount: 0, totalEntries: null,
    filesTotal: 0, filesLoaded: 0, updateAvailable: false, pendingUpdate: null, offline: false,
    lastError: null, categories: [], indexByCategory: [], indexBySource: [], indexByNpsType: [],
  },
  catalogBusy: false,
  updateInfo: null,
  downloads: { items: [], aggregateSpeedBps: 0, maxConcurrent: 3, segmented: true, activeCount: 0, queuedCount: 0, completedCount: 0, destDir: '' },
  system: {},
  speedSeries: [],
  featured: [],
  featuredIndex: 0,
  heroTimer: null,
  catalogView: {
    search: '', category: initialPrefs.console || '', source: '', npsType: '', genre: '', sort: 'date-desc', favoritesOnly: false, layout: initialPrefs.layout || 'grid',
    offset: 0, limit: 48, total: 0, items: [], facets: null, loading: false, loadingMore: false, error: null,
    lastBatch: 0,
  },
  favoritesView: { search: '', items: [], total: 0 },
  detail: null,
  lastFocus: null,
  galleryIndex: 0,
  gamepadName: null,
  fullscreen: false,
  dashActiveSig: null,
};

export const $ = (sel, root = document) => root.querySelector(sel);
export const $$ = (sel, root = document) => Array.from(root.querySelectorAll(sel));
export const cssEsc = (value) => (window.CSS && window.CSS.escape ? window.CSS.escape(String(value)) : String(value).replace(/["\\]/g, '\\$&'));

export function plainText(value) {
  let s = String(value || '');
  if (!s) return '';
  s = s.replace(/<\s*br\s*\/?>/gi, '\n').replace(/<\/(p|div|li|h\d|ul|ol)>/gi, '\n').replace(/<[^>]*>/g, '');
  const ta = document.createElement('textarea');
  ta.innerHTML = s;
  s = ta.value;
  return s.replace(/[ \t]+\n/g, '\n').replace(/\n{3,}/g, '\n\n').trim();
}

export function shortPath(path) {
  const p = String(path || '');
  const parts = p.split(/[\\/]+/).filter(Boolean);
  if (parts.length <= 2) return p || '—';
  return `…/${parts.slice(-2).join('/')}`;
}

export function kindFor(entry) {
  const norm = (v) => String(v || '').normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase().trim();
  const nps = norm(entry.npsType || '');
  if (nps === 'dlc' || nps.includes('contenu')) return 'dlc';
  if (nps.includes('mise a jour') || nps === 'mise-a-jour' || nps === 'update' || nps === 'patch') return 'update';
  if (nps === 'jeu' || nps === 'game' || nps === 'base game') return 'game';
  const links = (entry.links || []).map((l) => norm(l.type || ''));
  if (links.length && links.every((x) => x === 'dlc' || !x)) return 'dlc';
  if (links.length && links.every((x) => x === 'update' || x === 'mise a jour' || !x)) return 'update';
  if (!links.length && /dlc/i.test(entry.title || '')) return 'dlc';
  if (!links.length && /(update|patch|mise à jour)/i.test(entry.title || '')) return 'update';
  return 'game';
}

export function linkScore(link) {
  try {
    const host = new URL(link.url).hostname.toLowerCase();
    if (host === 'archive.org' || host.endsWith('.archive.org')) return 100;
    if (host === 'zeus.dl.playstation.net') return 95;
    if (host === 'gs.ww.np.dl.playstation.net') return 90;
    if (host === 'raw.githubusercontent.com') return 85;
    return 40;
  } catch {
    return 0;
  }
}

export function pickPrimaryLink(entry) {
  const links = (entry?.links || []).filter((l) => l && /^https?:\/\//i.test(l.url || ''));
  if (!links.length) return null;
  let best = links[0];
  let bestScore = -1;
  for (const link of links) {
    const score = linkScore(link);
    if (score > bestScore) { best = link; bestScore = score; }
  }
  return best;
}

export function updateCount() {
  const info = state.updateInfo || state.catalog.pendingUpdate;
  if (!info) return 1;
  if (info.relevantFiles) return info.relevantFiles;
  return (info.changedFiles?.length || 0) + (info.newFiles?.length || 0) || 1;
}

export function completedStats() {
  const done = (state.history || []).filter((h) => h.status === 'completed');
  return { count: done.length, bytes: done.reduce((sum, h) => sum + (Number(h.size) || 0), 0) };
}

export function terminalSig(items) {
  return (items || []).filter((i) => ['completed', 'failed', 'cancelled'].includes(i.status)).map((i) => `${i.id}:${i.status}`).join('|');
}

export function isEditing() {
  const el = document.activeElement;
  if (!el) return false;
  if (el.isContentEditable) return true;
  return el.tagName === 'INPUT' || el.tagName === 'TEXTAREA' || el.tagName === 'SELECT';
}

export function progressPct(item) {
  if (!item) return 0;
  if (item.total > 0) return Math.min(100, (item.received / item.total) * 100);
  return item.status === 'completed' ? 100 : 0;
}

export function sizeRatio(received, total) {
  if (total > 0) return `${formatBytes(received)} / ${formatBytes(total)}`;
  return formatBytes(received || 0);
}

export function favBtnHtml(id, { labeled = false, card = false, extraClass = '' } = {}) {
  const active = state.favorites.has(id);
  const label = active ? t('detail.removeFavorite') : t('detail.addFavorite');
  return `<button class="fav-btn ${labeled ? 'fav-label' : ''} ${extraClass} ${active ? 'is-active' : ''}" type="button" data-action="toggle-favorite" data-fav-id="${esc(id)}" ${labeled ? 'data-labeled="1"' : ''} ${card ? 'tabindex="-1"' : ''} aria-pressed="${active}" aria-label="${esc(label)}" title="${esc(label)}">${icon('Heart')}${labeled ? `<span class="fav-text">${esc(label)}</span>` : ''}</button>`;
}

export function platformBadge(category) {
  return `<span class="badge badge-platform pf-${platformClass(category)}">${esc(category || '—')}</span>`;
}

export function emptyState(iconName, title, text, actionHtml = '') {
  return `<div class="empty-state"><div class="empty-icon">${icon(iconName)}</div><h2>${esc(title)}</h2><p>${esc(text)}</p>${actionHtml}</div>`;
}

export function saveUiPrefs() {
  try {
    localStorage.setItem(PREFS_KEY, JSON.stringify(state.uiPrefs));
  } catch { /* stockage indisponible */ }
}

export function pageHead(eyebrow, title, subtitle = '', actions = '') {
  return `<header class="page-head"><div class="page-head-text"><p class="eyebrow">${esc(eyebrow)}</p><h1>${esc(title)}</h1>${subtitle ? `<p class="page-sub">${esc(subtitle)}</p>` : ''}</div>${actions ? `<div class="page-actions">${actions}</div>` : ''}</header>`;
}

export function cardHtml(item, { isNew = false } = {}) {
  const prefs = state.uiPrefs || {};
  const kind = item.kind || kindFor(item);
  const fav = state.favorites.has(item.id);
  const banner = prefs.art === 'banner';
  const artSrc = banner ? (item.banner || item.icon || '') : (item.icon || chooseCover(item));
  const artFallback = banner ? fallbackBanner : fallbackCover;
  const updateBadge = item.hasUpdates
    ? `<span class="badge badge-update">${icon('Sparkles')} ${esc(t('catalog.badgeUpdateAvailable'))}</span>`
    : '';
  const kindBadge = kind !== 'game'
    ? `<span class="badge badge-kind kind-${kind}">${esc(kindLabel(kind))}</span>`
    : '';
  const year = yearOf(item.releaseDate);
  const rating = item.rating ? `<span class="card-rating">${icon('Star')} ${Number(item.rating).toFixed(1)}</span>` : '';
  return `<article class="card ${banner ? 'art-banner' : 'art-cover'} ${isNew ? 'is-new' : ''}" data-entry-id="${esc(item.id)}" data-id="${esc(item.id)}" data-action="open-entry" tabindex="0" role="button" aria-label="${esc(item.title)}">
    <div class="card-art">
      <img class="card-cover" data-src="${esc(artSrc)}" data-fallback="${artFallback}" alt="" draggable="false">
      <div class="card-shade"></div>
      <div class="card-badges">${platformBadge(item.category)}${kindBadge}${updateBadge}</div>
      <button class="fav-btn fav-card ${fav ? 'is-active' : ''}" type="button" data-action="toggle-favorite" data-fav-id="${esc(item.id)}" tabindex="-1" aria-pressed="${fav}" aria-label="${esc(fav ? t('detail.removeFavorite') : t('detail.addFavorite'))}" title="${esc(fav ? t('detail.removeFavorite') : t('detail.addFavorite'))}">${icon('Heart')}</button>
      <span class="card-open-hint">${icon('ArrowUpRight')}</span>
    </div>
    <div class="card-info">
      <h3 class="card-title">${esc(item.title)}</h3>
      <p class="card-meta">${year ? `<span>${year}</span>` : ''}${item.size ? `<span>${esc(item.size)}</span>` : ''}${rating}</p>
    </div>
  </article>`;
}
