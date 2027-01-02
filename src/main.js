// Cygnus Loader — interface web (Tauri 2).
// Ce fichier branche l'état, le routeur, les événements et les actions.

import '@fontsource-variable/sora';
import '@fontsource-variable/manrope';
import './styles.css';
import logoUrl from './assets/logo.svg';
import { gsap } from 'gsap';
import { cmd, onEvent, initBridge, setFullscreenFlag, pickFolder, isTauri } from './api.js';
import { t, setLanguage, localeTag, formatNumber, LANGUAGES } from './i18n.js';
import {
  icon, esc, refreshIcons, hydrateImages, toast, confirmDialog, copyText, openExternal, openFolder,
  formatBytes, formatSpeed, formatDuration, formatDate, hostLabelFromUrl, prefersReducedMotion,
  clearImageMemoryCache, fallbackCover, fallbackBanner, chooseCover, chooseBanner,
} from './ui.js';
import {
  state, $, $$, cssEsc, shortPath, kindFor, pickPrimaryLink, updateCount, completedStats, terminalSig,
  isEditing, progressPct, favBtnHtml, pageHead, platformBadge, emptyState, cardHtml,
  saveUiPrefs, gridAttrs, pageLimit, UI_PREF_DEFAULTS,
} from './state.js';
import { createNavigation } from './nav.js';
import {
  renderDashboardHtml, heroHtml, dashActiveHtml, renderCatalogViewHtml, catalogResultsHtml,
  refreshCatalogFacetOptions, renderFavoritesViewHtml, favoritesResultsHtml, filterModalHtml,
  refreshCategoryBar, refreshCatalogActiveFilters, catalogCategoryItems, catalogTabValues,
  consoleLabelFor, activeFeatured,
} from './views-a.js';
import {
  renderDownloadsViewHtml, renderHistoryViewHtml, renderSettingsViewHtml, historyBodyHtml, downloadRowsHtml, dlMetaHtml,
} from './views-b.js';
import { detailOverlayHtml, detailSelectionLabel, galleryHtml } from './detail.js';

let nav = null;
let catalogSeq = 0;
let favSeq = 0;
let dlSig = '';
let searchDebounce = null;

// ---------------------------------------------------------------- démarrage

function showBootBusy() {
  const app = $('#app');
  if (!app) return;
  app.innerHTML = `<div class="boot-screen">
    <img class="boot-logo" src="/icon.png" alt="" draggable="false">
    <h1>${esc(t('boot.title'))}</h1>
    <p class="boot-line">${esc(t('boot.firstLoad'))}</p>
    <div class="boot-loading">${icon('LoaderCircle', 'spin')} <span>${esc(t('boot.loadingCatalog'))}</span></div>
  </div>`;
  refreshIcons(app);
}

function showBootError(message) {
  const app = $('#app');
  if (!app) return;
  app.innerHTML = `<div class="boot-screen boot-error">
    <img class="boot-logo" src="/icon.png" alt="" draggable="false">
    <span class="boot-error-icon">${icon('CircleAlert')}</span>
    <h1>${esc(t('boot.errorTitle'))}</h1>
    <p>${esc(message || '')}</p>
    <p class="muted">${esc(t('boot.errorHint'))}</p>
    <button class="btn btn-primary btn-lg" type="button" data-action="retry-boot">${icon('RefreshCw')} ${esc(t('common.retry'))}</button>
  </div>`;
  refreshIcons(app);
}

async function boot() {
  if (!state.settings) setLanguage('auto');
  applyUiPrefs();
  state.booting = true;
  state.bootError = null;
  showBootBusy();
  try {
    if (!state.bridgeReady) {
      const bridge = await initBridge();
      state.demo = bridge.kind === 'demo';
      state.bridgeReady = true;
      await onEvent('downloads-updated', (ev) => applyDownloadsEvent(ev));
      await onEvent('settings-updated', (s) => { state.settings = s; updateTopbar(); });
    }
    const bootRes = await cmd('get_bootstrap');
    state.version = bootRes.version || '0.0.1';
    state.settings = bootRes.settings;
    state.favorites = new Set(bootRes.favorites || []);
    state.catalog = { ...state.catalog, ...(bootRes.catalog || {}) };
    state.downloads = bootRes.downloads || state.downloads;
    state.history = bootRes.history || [];
    state.historySig = terminalSig(state.downloads.items);
    state.system = bootRes.system || {};
    state.plugins = bootRes.plugins || [];
    state.speedSeries = [];
    setLanguage(state.settings.language || 'auto');
    if (!state.catalog.loaded) {
      showBootBusy();
      await loadInitialCatalog();
    }
    state.catalogView.layout = state.uiPrefs.layout || 'grid';
    state.catalogView.category = state.uiPrefs.console || '';
    state.catalogView.limit = pageLimit();
    await refreshFeatured();
    await refreshConsoleFeatured();
    state.booting = false;
    if (state.uiPrefs.console) await ensureSubCatalogs(state.uiPrefs.console);
    renderShell();
    switchView('dashboard');
    if (!state.clockTimer) state.clockTimer = setInterval(updateClock, 15000);
    if (state.catalog.loaded && state.settings.autoUpdateCatalog) autoUpdateStartup();
  } catch (err) {
    state.booting = false;
    state.bootError = err?.message || String(err);
    showBootError(state.bootError);
  }
}

// ---------------------------------------------------------------- coquille

function navBtn(view, iconName, extra = '') {
  const active = state.view === view;
  const label = esc(t(`nav.${view}`));
  return `<button class="nav-item ${active ? 'is-active' : ''}" type="button" data-action="nav" data-view="${view}" aria-current="${active ? 'page' : 'false'}" aria-label="${label}" title="${label}">${icon(iconName)}<span class="nav-text">${label}</span>${extra}</button>`;
}

function sideDisplayHtml() {
  const p = state.uiPrefs;
  const cats = catalogCategoryItems();
  const consoleOpts = [
    `<option value="" ${!p.console ? 'selected' : ''}>${esc(t('display.consoleAll'))}</option>`,
    ...cats.map((c) => `<option value="${esc(c.value)}" ${String(c.value).toLowerCase() === String(p.console || '').toLowerCase() ? 'selected' : ''}>${esc(c.label || c.value)}</option>`),
  ].join('');
  const layouts = [['grid', 'LayoutGrid', t('display.grid')], ['rail', 'GalleryHorizontalEnd', t('display.rail')], ['list', 'List', t('display.list')]];
  const arts = [['cover', '', t('display.artCover')], ['banner', '', t('display.artBanner')]];
  const sizes = [['sm', '', t('display.sizeSm')], ['md', '', t('display.sizeMd')], ['lg', '', t('display.sizeLg')]];
  const accents = [['cyan', '#4bdcff'], ['violet', '#a78bfa'], ['pink', '#ff7ab8'], ['amber', '#ffc46b'], ['green', '#4ade80']];
  const cols = Number(p.columns) > 0 ? String(p.columns) : t('display.auto');
  const seg = (items, action, attr, current) => `<div class="seg">${items.map(([val, ic, label]) => `<button class="seg-btn ${val === current ? 'is-active' : ''}" type="button" data-action="${action}" ${attr}="${esc(val)}" aria-pressed="${val === current}">${ic ? icon(ic) : ''}<span>${esc(label)}</span></button>`).join('')}</div>`;
  const stepper = (pref, value) => `<div class="stepper">
      <button class="step-btn" type="button" data-action="step-pref" data-pref="${pref}" data-dir="-1" aria-label="−">${icon('ChevronLeft')}</button>
      <span class="step-value">${esc(value)}</span>
      <button class="step-btn" type="button" data-action="step-pref" data-pref="${pref}" data-dir="1" aria-label="+">${icon('ChevronRight')}</button>
    </div>`;
  return `
    <div class="pref-group">
      <span class="pref-title">${esc(t('display.layout'))}</span>
      ${seg(layouts, 'set-layout', 'data-layout', p.layout || 'grid')}
    </div>
    <div class="pref-group">
      <span class="pref-title">${esc(t('display.art'))}</span>
      ${seg(arts, 'set-art', 'data-art', p.art || 'cover')}
    </div>
    <div class="pref-group">
      <span class="pref-title">${esc(t('display.size'))}</span>
      ${seg(sizes, 'set-size', 'data-size', p.cardSize || 'md')}
    </div>
    <div class="pref-group">
      <div class="pref-row"><span class="pref-label">${icon('Columns3')} ${esc(t('display.columns'))}</span>${stepper('columns', cols)}</div>
      <div class="pref-row"><span class="pref-label">${icon('Rows3')} ${esc(t('display.rows'))}</span>${stepper('rows', String(p.rows || 4))}</div>
      <p class="pref-hint">${esc(t('display.pageHint'))}</p>
    </div>
    <div class="pref-group">
      <span class="pref-title">${esc(t('display.console'))}</span>
      <select class="select" data-pref-select="console" aria-label="${esc(t('display.console'))}">${consoleOpts}</select>
    </div>
    <div class="pref-group">
      <span class="pref-title">${esc(t('display.accent'))}</span>
      <div class="accent-row">${accents.map(([key, hex]) => `<button class="accent-dot ${p.accent === key ? 'is-active' : ''}" type="button" style="--dot:${hex}" data-action="set-accent" data-accent="${key}" aria-label="${key}" aria-pressed="${p.accent === key}"></button>`).join('')}</div>
    </div>
    <div class="pref-group">
      <div class="pref-row"><span class="pref-label">${esc(t('display.hints'))}</span>
        <button class="switch-input switch-btn ${p.showHints ? 'is-on' : ''}" type="button" role="switch" aria-checked="${!!p.showHints}" data-action="toggle-pref" data-pref="showHints" aria-label="${esc(t('display.hints'))}"><span></span></button>
      </div>
    </div>
    <div class="pref-group pref-group-end">
      <button class="btn btn-ghost btn-sm" type="button" data-action="reset-prefs">${icon('RotateCcw')} ${esc(t('display.reset'))}</button>
    </div>`;
}

function renderShell() {
  const app = $('#app');
  if (!app) return;
  const d = state.downloads || {};
  const dlCount = (d.activeCount || 0) + (d.queuedCount || 0);
  const dlBadge = `<span class="nav-badge ${dlCount > 0 ? '' : 'hidden'}" id="nav-dl-badge">${dlCount}</span>`;
  const favBadge = `<span class="nav-badge soft ${state.favorites.size ? '' : 'hidden'}" id="nav-fav-badge">${state.favorites.size}</span>`;
  const tab = state.sidebar.tab || 'menu';
  app.innerHTML = `<div class="sidebar-backdrop" data-action="close-sidebar" aria-hidden="true"></div>
  <aside class="sidebar" id="sidebar" aria-label="${esc(t('sidebar.menu'))}" aria-hidden="${state.sidebar.open ? 'false' : 'true'}">
    <div class="side-head">
      <div class="brand">
        <img class="brand-logo" src="${logoUrl}" alt="" draggable="false">
        <div class="brand-text"><strong>${esc(t('common.appName'))}</strong><span>${esc(t('common.console'))}</span></div>
      </div>
      <button class="icon-btn" type="button" data-action="close-sidebar" aria-label="${esc(t('sidebar.close'))}" title="${esc(t('sidebar.close'))}">${icon('X')}</button>
    </div>
    <div class="side-tabs" role="tablist">
      <button class="side-tab ${tab === 'menu' ? 'is-active' : ''}" type="button" role="tab" aria-selected="${tab === 'menu'}" data-action="sidebar-tab" data-tab="menu">${icon('Menu')}<span>${esc(t('sidebar.tabMenu'))}</span></button>
      <button class="side-tab ${tab === 'display' ? 'is-active' : ''}" type="button" role="tab" aria-selected="${tab === 'display'}" data-action="sidebar-tab" data-tab="display">${icon('Palette')}<span>${esc(t('sidebar.tabDisplay'))}</span></button>
    </div>
    <div class="side-panels">
      <div class="side-panel ${tab === 'menu' ? '' : 'hidden'}" data-side-panel="menu">
        <nav class="nav" aria-label="${esc(t('common.appName'))}">
          <p class="nav-label">${esc(t('nav.section'))}</p>
          ${navBtn('dashboard', 'Home')}
          ${navBtn('catalog', 'Library')}
          ${navBtn('favorites', 'Heart', favBadge)}
          <p class="nav-label">${esc(t('nav.system'))}</p>
          ${navBtn('downloads', 'Download', dlBadge)}
          ${navBtn('history', 'History')}
          ${navBtn('settings', 'Settings')}
        </nav>
      </div>
      <div class="side-panel ${tab === 'display' ? '' : 'hidden'}" data-side-panel="display">
        <div id="side-display">${sideDisplayHtml()}</div>
      </div>
    </div>
    <div class="sidebar-foot">
      <span class="ver">v${esc(state.version || '0.0.1')}</span>
      <span class="sidebar-dot"></span>
      <span class="sidebar-foot-text">${esc(t('common.appName'))}</span>
      <span class="sidebar-foot-hint">${icon('Gamepad2')} Start</span>
    </div>
  </aside>
  <div class="main">
    <header class="topbar">
      <div class="topbar-left">
        <button id="tb-menu" class="icon-btn menu-btn" type="button" data-action="toggle-sidebar" aria-label="${esc(t('sidebar.open'))}" title="${esc(t('sidebar.open'))}">${icon('Menu')}</button>
        <span class="topbar-view">${icon('Tv')} <span id="tb-view-label">${esc(t(`nav.${state.view}`))}</span></span>
      </div>
      <div class="topbar-right">
        <button id="tb-update" class="btn btn-sm btn-update hidden" type="button" data-action="update-now">${icon('Sparkles')}<span></span></button>
        <button id="tb-catalog" class="catalog-pill" type="button" data-action="nav" data-view="settings" title="${esc(t('nav.settings'))}">
          <span id="tb-catalog-icon">${icon('Database')}</span><span id="tb-catalog-text"></span>
        </button>
        <span id="tb-gamepad" class="pill hidden">${icon('Gamepad2')}<span></span></span>
        <span id="tb-clock" class="clock"></span>
        <button id="tb-fullscreen" class="icon-btn" type="button" data-action="toggle-fullscreen" aria-label="${esc(t('topbar.fullscreen'))}">${icon('Maximize2')}</button>
      </div>
    </header>
    <main id="view" class="view" tabindex="-1"></main>
  </div>`;
  refreshIcons(app);
  refreshSidebar();
  updateTopbar();
  updateClock();
  updateNavBadges();
}

function applyUiPrefs() {
  const p = state.uiPrefs;
  document.body.dataset.accent = p.accent || 'cyan';
  document.body.dataset.cardsize = p.cardSize || 'md';
  const cols = Number(p.columns) || 0;
  if (cols > 0) document.documentElement.style.setProperty('--cols', String(cols));
  else document.documentElement.style.removeProperty('--cols');
}

function refreshSidebar() {
  const side = $('#sidebar');
  if (!side) return;
  const tab = state.sidebar.tab || 'menu';
  for (const b of side.querySelectorAll('.side-tab')) {
    const on = b.dataset.tab === tab;
    b.classList.toggle('is-active', on);
    b.setAttribute('aria-selected', String(on));
  }
  for (const panel of side.querySelectorAll('[data-side-panel]')) {
    panel.classList.toggle('hidden', panel.dataset.sidePanel !== tab);
  }
  const host = side.querySelector('#side-display');
  if (host) { host.innerHTML = sideDisplayHtml(); refreshIcons(host); }
  for (const el of side.querySelectorAll('.nav-item')) {
    const on = el.dataset.view === state.view;
    el.classList.toggle('is-active', on);
    el.setAttribute('aria-current', on ? 'page' : 'false');
  }
  updateNavBadges();
}

function toggleSidebar(force) {
  const next = typeof force === 'boolean' ? force : !state.sidebar.open;
  if (next === state.sidebar.open) return;
  if (next && (state.detail || $('#gallery-overlay'))) return;
  state.sidebar.open = next;
  const app = $('#app');
  if (app) app.classList.toggle('sidebar-open', next);
  const side = $('#sidebar');
  if (side) side.setAttribute('aria-hidden', next ? 'false' : 'true');
  if (next) {
    state.sidebar.returnFocus = document.activeElement;
    const target = side?.querySelector('.side-tab.is-active') || side?.querySelector('.side-panel:not(.hidden) .nav-item, .side-panel:not(.hidden) .seg-btn');
    if (target) setTimeout(() => { try { target.focus({ preventScroll: true }); } catch { /* rien */ } }, 120);
  } else {
    const back = state.sidebar.returnFocus;
    state.sidebar.returnFocus = null;
    if (back && document.contains(back)) {
      try { back.focus({ preventScroll: true }); } catch { /* rien */ }
    }
  }
}

function setSidebarTab(tab) {
  state.sidebar.tab = tab === 'display' ? 'display' : 'menu';
  refreshSidebar();
  const side = $('#sidebar');
  for (const panel of side?.querySelectorAll('.side-panel') || []) panel.scrollTop = 0;
  const target = side?.querySelector(tab === 'display' ? '#side-display .seg-btn, #side-display .step-btn' : '.side-panel:not(.hidden) .nav-item');
  if (target) { try { target.focus({ preventScroll: true }); } catch { /* rien */ } }
}

function updateCatalogGridStyle() {
  const attrs = gridAttrs();
  for (const grid of $$('#catalog-grid, #fav-grid')) {
    grid.className = attrs.cls;
    grid.setAttribute('style', attrs.style);
  }
  if (state.view === 'catalog') refreshCatalogActiveFilters();
}

function setUiPref(key, value) {
  state.uiPrefs[key] = value;
  saveUiPrefs();
  applyUiPrefs();
  if (key === 'layout') state.catalogView.layout = value;
  refreshSidebar();
  if (key === 'columns' || key === 'rows') {
    state.catalogView.limit = pageLimit();
    if (state.view === 'catalog') loadCatalog({ reset: true });
    return;
  }
  if (key === 'layout' || key === 'art' || key === 'cardSize') {
    if (state.view === 'catalog' || state.view === 'favorites') updateCatalogGridStyle();
    if (state.view === 'catalog') renderCatalogResultsOnly();
    return;
  }
  if (key === 'accent' || key === 'showHints') {
    if (state.view === 'catalog') renderCurrentView();
  }
}

function stepPref(key, dir) {
  if (key === 'columns') {
    const opts = [0, 2, 3, 4, 5, 6, 7, 8];
    let idx = opts.indexOf(Number(state.uiPrefs.columns) || 0);
    if (idx < 0) idx = 0;
    setUiPref('columns', opts[(idx + dir + opts.length) % opts.length]);
  } else if (key === 'rows') {
    const next = Math.min(8, Math.max(1, (Number(state.uiPrefs.rows) || 4) + dir));
    setUiPref('rows', next);
  }
}

function resetUiPrefs() {
  state.uiPrefs = { ...UI_PREF_DEFAULTS };
  state.catalogView.layout = state.uiPrefs.layout;
  state.catalogView.limit = pageLimit();
  state.catalogView.category = '';
  state.catalogView.source = '';
  state.subCatalogs = { key: '', items: [] };
  saveUiPrefs();
  applyUiPrefs();
  refreshSidebar();
  refreshConsoleFeatured();
  renderCurrentView();
}

async function refreshConsoleFeatured() {
  const target = state.uiPrefs.console;
  if (!target || !state.catalog.loaded) { state.consoleFeatured = []; return; }
  try {
    const res = await cmd('catalog_query', {
      query: { search: '', category: target, source: null, npsType: null, genre: null, favoritesOnly: false, sort: 'rating-desc', offset: 0, limit: 8 },
    });
    if (state.uiPrefs.console !== target) return;
    state.consoleFeatured = Array.isArray(res.items) ? res.items : [];
  } catch {
    state.consoleFeatured = [];
  }
}

function syncConsolePref(value) {
  const next = value || '';
  if ((state.uiPrefs.console || '') === next) return;
  state.uiPrefs.console = next;
  saveUiPrefs();
  state.featuredIndex = 0;
  refreshSidebar();
  refreshConsoleFeatured().then(() => { if (state.view === 'dashboard') renderHeroPanel(); });
}

// Sous-catalogues (sources) disponibles pour une console : BlackBox, Pippo, etc.
async function ensureSubCatalogs(console) {
  const key = String(console || '').toLowerCase();
  if (!key) { state.subCatalogs = { key: '', items: [] }; return; }
  if (state.subCatalogs.key === key) return;
  const list = state.catalogView.facets?.sources?.length
    ? state.catalogView.facets.sources
    : (state.catalog.indexBySource || []);
  if (!list.length) { state.subCatalogs = { key, items: [] }; return; }
  const results = await Promise.all(list.map(async (s) => {
    try {
      const res = await cmd('catalog_query', {
        query: { search: '', category: console, source: s.value, npsType: null, genre: null, favoritesOnly: false, sort: 'date-desc', offset: 0, limit: 1 },
      });
      return { value: s.value, label: s.label || s.value, count: Number(res.total) || 0 };
    } catch { return null; }
  }));
  if (String(state.catalogView.category || '').toLowerCase() !== key) return;
  const items = results.filter((r) => r && r.count > 0).sort((a, b) => b.count - a.count);
  state.subCatalogs = { key, items };
}

function enterConsole(value) {
  const next = value || '';
  const cv = state.catalogView;
  state.uiPrefs.console = next;
  saveUiPrefs();
  cv.category = next;
  cv.source = '';
  cv.search = '';
  cv.npsType = '';
  cv.genre = '';
  cv.favoritesOnly = false;
  state.featuredIndex = 0;
  if (!next) state.subCatalogs = { key: '', items: [] };
  refreshSidebar();
  refreshConsoleFeatured();
  updateTopbar();
}

function openConsole(value) {
  enterConsole(value);
  switchView('catalog');
}

// Choix de la console depuis le menu ou un filtre.
function selectConsole(value) {
  const next = value || '';
  if (state.view === 'dashboard') { openConsole(next); return; }
  enterConsole(next);
  if (state.view === 'catalog') renderCurrentView();
  else renderCurrentView();
}

function setCatalogSource(value) {
  const cv = state.catalogView;
  const next = value || '';
  if (String(cv.source || '').toLowerCase() === next.toLowerCase()) return;
  cv.source = next;
  refreshCategoryBar();
  refreshCatalogActiveFilters();
  loadCatalog({ reset: true });
}

function updateNavActive() {
  for (const btn of $$('.nav-item')) {
    const active = btn.dataset.view === state.view;
    btn.classList.toggle('is-active', active);
    btn.setAttribute('aria-current', active ? 'page' : 'false');
  }
  const vl = $('#tb-view-label');
  if (vl) vl.textContent = t(`nav.${state.view}`);
}

function updateNavBadges() {
  const d = state.downloads || {};
  const badge = $('#nav-dl-badge');
  if (badge) {
    const count = (d.activeCount || 0) + (d.queuedCount || 0);
    badge.textContent = String(count);
    badge.classList.toggle('hidden', count === 0);
  }
  const fav = $('#nav-fav-badge');
  if (fav) {
    fav.textContent = String(state.favorites.size);
    fav.classList.toggle('hidden', state.favorites.size === 0);
  }
}

function updateClock() {
  const el = $('#tb-clock');
  if (!el) return;
  try {
    el.textContent = new Intl.DateTimeFormat(localeTag(), { hour: '2-digit', minute: '2-digit' }).format(new Date());
  } catch {
    el.textContent = new Date().toTimeString().slice(0, 5);
  }
}

function updateGamepadUi() {
  const gp = $('#tb-gamepad');
  if (gp) {
    gp.classList.toggle('hidden', !state.gamepadName);
    const sp = gp.querySelector('span');
    if (sp) sp.textContent = state.gamepadName ? state.gamepadName.split(' (')[0].slice(0, 22) : '';
  }
  for (const el of $$('[data-gamepad-state]')) {
    el.textContent = state.gamepadName
      ? t('settings.gamepadDetected', { name: state.gamepadName.split(' (')[0] })
      : t('settings.gamepadNone');
  }
}

function updateTopbar() {
  const pill = $('#tb-catalog');
  if (!pill) return;
  const c = state.catalog || {};
  const busy = !!state.catalogBusy;
  const text = $('#tb-catalog-text');
  const ico = $('#tb-catalog-icon');
  pill.classList.toggle('is-offline', !!c.offline);
  pill.classList.toggle('is-busy', busy);
  if (ico) {
    ico.innerHTML = icon(busy ? 'LoaderCircle' : (c.offline ? 'WifiOff' : 'Database'), busy ? 'spin' : '');
    refreshIcons(ico);
  }
  if (text) {
    if (busy) text.textContent = t('topbar.catalogUpdating');
    else if (c.loaded) text.textContent = t('topbar.catalogReady', { date: formatDate(c.generatedAt) });
    else if (c.lastError) text.textContent = t('topbar.catalogOffline');
    else text.textContent = t('topbar.catalogLoading');
  }
  const upd = $('#tb-update');
  if (upd) {
    upd.classList.toggle('hidden', !(c.loaded && c.updateAvailable));
    upd.disabled = busy;
    const sp = upd.querySelector('span');
    if (sp) sp.textContent = t('topbar.updateAvailable');
  }
  const fs = $('#tb-fullscreen');
  if (fs) {
    fs.innerHTML = icon(state.fullscreen ? 'Minimize2' : 'Maximize2');
    fs.title = state.fullscreen ? t('topbar.exitFullscreen') : t('topbar.fullscreen');
    fs.setAttribute('aria-label', fs.title);
    refreshIcons(fs);
  }
  updateGamepadUi();
}

async function toggleFullscreen() {
  try {
    const next = await setFullscreenFlag(!state.fullscreen);
    state.fullscreen = !!next;
  } catch (err) {
    toast(t('toast.error', { message: err?.message || String(err) }), 'error');
  }
  updateTopbar();
  for (const btn of $$('.switch-btn[data-action="toggle-fullscreen"]')) {
    btn.classList.toggle('is-on', state.fullscreen);
    btn.setAttribute('aria-checked', String(state.fullscreen));
  }
}

function renderBusyButtons() {
  for (const btn of $$('[data-action="check-update"], [data-action="update-now"], [data-action="load-full"], [data-action="load-light"]')) {
    btn.disabled = !!state.catalogBusy;
  }
}

// ---------------------------------------------------------------- routeur

function animateViewIn(view) {
  if (!view || prefersReducedMotion()) return;
  gsap.fromTo(view, { opacity: 0, y: 10 }, { opacity: 1, y: 0, duration: 0.32, ease: 'power2.out', clearProps: 'all', overwrite: true });
}

function renderCurrentView() {
  const view = $('#view');
  if (!view) return;
  clearHeroTimer();
  let html = '';
  switch (state.view) {
    case 'catalog': html = renderCatalogViewHtml(); break;
    case 'favorites': state.favoritesView.loading = true; html = renderFavoritesViewHtml(); break;
    case 'downloads': html = renderDownloadsViewHtml(); break;
    case 'history': html = renderHistoryViewHtml(); break;
    case 'settings': html = renderSettingsViewHtml(); break;
    case 'dashboard':
    default:
      state.view = 'dashboard';
      html = renderDashboardHtml();
      break;
  }
  view.innerHTML = html;
  refreshIcons(view);
  hydrateImages(view);
  updateNavActive();
  updateNavBadges();
  animateViewIn(view);
  if (state.view === 'dashboard') setupDashboard();
  else if (state.view === 'catalog') afterCatalogViewRender();
  else if (state.view === 'favorites') afterFavoritesViewRender();
  else if (state.view === 'downloads') afterDownloadsViewRender();
}

function switchView(name, { focusNav = false } = {}) {
  if (!name || state.booting) return;
  state.view = name;
  if (name === 'catalog') {
    const pref = state.uiPrefs.console || '';
    const cv = state.catalogView;
    if (String(cv.category || '').toLowerCase() !== pref.toLowerCase()) { cv.category = pref; cv.source = ''; }
  }
  renderCurrentView();
  const view = $('#view');
  if (view) view.scrollTop = 0;
  if (focusNav) {
    const btn = document.querySelector(`.nav-item[data-view="${name}"]`);
    if (btn) btn.focus({ preventScroll: true });
  }
}

// ---------------------------------------------------------------- graphique de vitesse

function hasSpeedActivity() {
  const now = Date.now();
  return state.speedSeries.some((p) => p.v > 0 && now - p.t <= 62000);
}

let resizeTimer = null;
window.addEventListener('resize', () => {
  clearTimeout(resizeTimer);
  resizeTimer = setTimeout(() => { if (state.view === 'dashboard') drawSpeedChart(); }, 120);
});

function drawSpeedChart() {
  const canvas = $('#speed-chart');
  if (!canvas) return;
  const wrap = canvas.parentElement;
  const w = Math.max(120, wrap.clientWidth);
  const h = Math.max(120, wrap.clientHeight);
  const dpr = window.devicePixelRatio || 1;
  if (canvas.width !== Math.round(w * dpr) || canvas.height !== Math.round(h * dpr)) {
    canvas.width = Math.round(w * dpr);
    canvas.height = Math.round(h * dpr);
  }
  const ctx = canvas.getContext('2d');
  if (!ctx) return;
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  ctx.clearRect(0, 0, w, h);
  const padL = 10;
  const padR = 12;
  const padT = 14;
  const padB = 26;
  const plotW = w - padL - padR;
  const plotH = h - padT - padB;
  const now = Date.now();
  const windowMs = 60000;
  const points = state.speedSeries.filter((p) => now - p.t <= windowMs);
  const maxV = Math.max(1024 * 1024, ...points.map((p) => p.v)) * 1.18;

  ctx.font = '11px "Manrope Variable", system-ui, sans-serif';
  ctx.textBaseline = 'middle';
  for (let i = 0; i <= 3; i += 1) {
    const y = padT + (plotH * i) / 3;
    ctx.strokeStyle = i === 3 ? 'rgba(148, 170, 255, 0.22)' : 'rgba(148, 170, 255, 0.10)';
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.moveTo(padL, y);
    ctx.lineTo(w - padR, y);
    ctx.stroke();
    const value = maxV * (1 - i / 3);
    ctx.fillStyle = 'rgba(178, 190, 230, 0.62)';
    ctx.textAlign = 'left';
    ctx.fillText(`${formatSpeed(value)}`, padL + 2, y - (i === 0 ? 9 : 0));
  }
  ctx.textAlign = 'right';
  ctx.fillStyle = 'rgba(178, 190, 230, 0.5)';
  ctx.fillText(`−${Math.round(windowMs / 1000)} s`, w - padR, h - 10);
  ctx.textAlign = 'left';
  ctx.fillText(t('dashboard.speedLive'), padL + 2, h - 10);

  if (!points.length) {
    ctx.strokeStyle = 'rgba(88, 230, 255, 0.35)';
    ctx.lineWidth = 2;
    ctx.beginPath();
    ctx.moveTo(padL, padT + plotH);
    ctx.lineTo(w - padR, padT + plotH);
    ctx.stroke();
    return;
  }
  const coords = points.map((p) => ({
    x: padL + Math.max(0, Math.min(1, 1 - (now - p.t) / windowMs)) * plotW,
    y: padT + plotH * (1 - Math.min(1, p.v / maxV)),
  }));
  const gradLine = ctx.createLinearGradient(padL, 0, w - padR, 0);
  gradLine.addColorStop(0, '#3ddcff');
  gradLine.addColorStop(1, '#a78bfa');
  const gradFill = ctx.createLinearGradient(0, padT, 0, padT + plotH);
  gradFill.addColorStop(0, 'rgba(86, 196, 255, 0.34)');
  gradFill.addColorStop(1, 'rgba(86, 196, 255, 0.0)');
  ctx.beginPath();
  ctx.moveTo(coords[0].x, padT + plotH);
  for (const c of coords) ctx.lineTo(c.x, c.y);
  ctx.lineTo(coords[coords.length - 1].x, padT + plotH);
  ctx.closePath();
  ctx.fillStyle = gradFill;
  ctx.fill();
  ctx.beginPath();
  coords.forEach((c, i) => { if (i === 0) ctx.moveTo(c.x, c.y); else ctx.lineTo(c.x, c.y); });
  ctx.strokeStyle = gradLine;
  ctx.lineWidth = 2.4;
  ctx.lineJoin = 'round';
  ctx.lineCap = 'round';
  ctx.stroke();
  const last = coords[coords.length - 1];
  if (points[points.length - 1].v > 0) {
    ctx.beginPath();
    ctx.arc(last.x, last.y, 9, 0, Math.PI * 2);
    ctx.fillStyle = 'rgba(86, 230, 255, 0.18)';
    ctx.fill();
    ctx.beginPath();
    ctx.arc(last.x, last.y, 4, 0, Math.PI * 2);
    ctx.fillStyle = '#c9f6ff';
    ctx.fill();
  }
}

function setupDashboard() {
  state.dashActiveSig = null;
  const wrap = $('#chart-wrap');
  if (wrap) wrap.classList.toggle('is-empty', !hasSpeedActivity());
  drawSpeedChart();
  startHeroTimer();
}

function clearHeroTimer() {
  if (state.heroTimer) {
    clearInterval(state.heroTimer);
    state.heroTimer = null;
  }
}

function startHeroTimer() {
  clearHeroTimer();
  if (activeFeatured().length < 2) return;
  state.heroTimer = setInterval(() => {
    if (state.view !== 'dashboard' || state.detail || $('#gallery-overlay') || document.hidden) return;
    const count = activeFeatured().length;
    if (count < 2) return;
    state.featuredIndex = (state.featuredIndex + 1) % count;
    renderHeroPanel();
  }, 9000);
}

function renderHeroPanel() {
  const host = $('#dash-hero');
  if (!host) return;
  host.innerHTML = heroHtml();
  refreshIcons(host);
  hydrateImages(host);
  if (!prefersReducedMotion()) {
    gsap.fromTo(host.querySelector('.hero-content'), { opacity: 0, x: 18 }, { opacity: 1, x: 0, duration: 0.55, ease: 'power2.out', clearProps: 'all' });
  }
}

// ---------------------------------------------------------------- catalogue : chargement et mise à jour

async function loadInitialCatalog() {
  try {
    const res = await cmd('catalog_load', { mode: 'light' });
    state.catalog = { ...state.catalog, ...(res.status || {}) };
    if (res.offline && res.status?.loaded) toast(t('dashboard.updateOffline'), 'error');
  } catch (err) {
    state.catalog.lastError = err?.message || String(err);
    try {
      const st = await cmd('catalog_status');
      state.catalog = { ...state.catalog, ...(st || {}) };
    } catch { /* rien */ }
    toast(t('toast.error', { message: state.catalog.lastError }), 'error');
  }
}

async function refreshFeatured() {
  if (!state.catalog.loaded) {
    state.featured = [];
    state.featuredIndex = 0;
    return;
  }
  try {
    const list = await cmd('catalog_featured', { limit: 6 });
    state.featured = Array.isArray(list) ? list : [];
  } catch {
    state.featured = [];
  }
  if (state.featuredIndex >= state.featured.length) state.featuredIndex = 0;
}

function rerenderIfSafe() {
  if (state.booting) return;
  if (isEditing()) {
    if (state.view === 'dashboard') updateDashboardLive();
    updateTopbar();
    return;
  }
  renderCurrentView();
  updateTopbar();
}

async function checkUpdates(showToast = true) {
  if (state.catalogBusy) return;
  state.catalogBusy = true;
  updateTopbar();
  renderBusyButtons();
  try {
    const info = await cmd('catalog_check_update');
    state.updateInfo = info;
    state.catalog.updateAvailable = !!info.available;
    state.catalog.pendingUpdate = info.available ? info : null;
    if (showToast) {
      const count = info.relevantFiles || (info.changedFiles?.length || 0) + (info.newFiles?.length || 0) || 1;
      toast(info.available ? t('dashboard.checkFound', { count }) : t('dashboard.checkDoneNoUpdate'), info.available ? 'info' : 'success');
    }
  } catch {
    state.catalog.offline = true;
    if (showToast) toast(t('dashboard.updateOffline'), 'error');
  } finally {
    state.catalogBusy = false;
    updateTopbar();
    rerenderIfSafe();
  }
}

async function runUpdate({ silent = false } = {}) {
  if (state.catalogBusy) return false;
  state.catalogBusy = true;
  updateTopbar();
  renderBusyButtons();
  let ok = false;
  try {
    const res = await cmd('catalog_update');
    state.catalog = { ...state.catalog, ...(res.status || {}) };
    state.catalog.updateAvailable = false;
    state.catalog.pendingUpdate = null;
    state.updateInfo = null;
    const downloaded = Array.isArray(res.downloadedFiles) ? res.downloadedFiles.length : 0;
    if (res.offline) {
      if (!silent) toast(t('dashboard.updateOffline'), 'error');
    } else {
      if (!silent || downloaded > 0) {
        toast(t('dashboard.updateDone', { count: downloaded }), 'success');
      }
      ok = true;
    }
    await refreshFeatured();
    await refreshConsoleFeatured();
  } catch (err) {
    if (!silent) toast(t('dashboard.updateOffline'), 'error');
    state.catalog.offline = true;
  } finally {
    state.catalogBusy = false;
    updateTopbar();
    rerenderIfSafe();
  }
  return ok;
}

async function loadCatalogMode(mode) {
  if (state.catalogBusy) return;
  state.catalogBusy = true;
  updateTopbar();
  renderBusyButtons();
  try {
    const res = await cmd('catalog_load', { mode });
    state.catalog = { ...state.catalog, ...(res.status || {}) };
    if (res.offline) {
      toast(t('dashboard.updateOffline'), 'error');
    } else {
      const count = formatNumber(res.status?.entryCount || 0);
      toast(mode === 'full' ? t('dashboard.fullDone', { count }) : t('dashboard.lightDone', { count }), 'success');
    }
    state.updateInfo = null;
    await refreshFeatured();
    await refreshConsoleFeatured();
    const sys = await cmd('get_system_stats', { destDir: state.settings?.destDir || null }).catch(() => null);
    if (sys) state.system = sys;
  } catch (err) {
    toast(t('toast.error', { message: err?.message || String(err) }), 'error');
  } finally {
    state.catalogBusy = false;
    updateTopbar();
    rerenderIfSafe();
  }
}

function autoUpdateStartup() {
  setTimeout(async () => {
    if (state.booting || state.catalogBusy || !state.catalog.loaded) return;
    try {
      const info = await cmd('catalog_check_update');
      if (!info || !info.available) return;
      if (state.settings?.autoUpdateCatalog) {
        state.updateInfo = info;
        await runUpdate({ silent: false });
      } else {
        state.updateInfo = info;
        state.catalog.updateAvailable = true;
        state.catalog.pendingUpdate = info;
        updateTopbar();
        rerenderIfSafe();
      }
    } catch { /* hors ligne : silencieux */ }
  }, 1400);
}

// ---------------------------------------------------------------- catalogue : requêtes et favoris

function animateCards(root, selector = '.card') {
  if (!root || prefersReducedMotion()) return;
  const cards = root.querySelectorAll(selector);
  if (!cards.length) return;
  gsap.fromTo(cards, { y: 16, opacity: 0 }, {
    y: 0, opacity: 1, duration: 0.4, ease: 'power2.out', stagger: Math.min(0.03, 0.28 / Math.max(1, cards.length)),
    clearProps: 'transform,opacity', overwrite: true,
  });
}

function renderCatalogResultsOnly(preserveLoadMore = false) {
  const host = $('#catalog-results');
  if (!host) return;
  const hadLoadMoreFocus = preserveLoadMore || document.activeElement?.dataset?.action === 'load-more';
  host.innerHTML = catalogResultsHtml();
  refreshIcons(host);
  hydrateImages(host);
  const grid = host.querySelector('#catalog-grid');
  if (grid) {
    const newCards = grid.querySelectorAll('.card.is-new');
    animateCards(grid, newCards.length ? '.card.is-new' : '.card');
  }
  if (hadLoadMoreFocus) {
    const btn = host.querySelector('[data-action="load-more"]');
    const newCard = grid?.querySelector('.card.is-new');
    (btn || newCard || grid?.querySelector('.card'))?.focus({ preventScroll: true });
  }
}

async function loadCatalog({ reset = true } = {}) {
  const cv = state.catalogView;
  const seq = ++catalogSeq;
  if (reset) {
    cv.loading = true;
    cv.loadingMore = false;
    cv.items = [];
    cv.lastBatch = 0;
    cv.total = 0;
    cv.error = null;
    if (cv.category) await ensureSubCatalogs(cv.category);
    if (seq !== catalogSeq) return;
  } else {
    cv.loadingMore = true;
  }
  if (state.view === 'catalog') renderCatalogResultsOnly();
  const query = {
    search: cv.search || '',
    category: cv.category || null,
    source: cv.source || null,
    npsType: cv.npsType || null,
    genre: cv.genre || null,
    favoritesOnly: !!cv.favoritesOnly,
    sort: cv.sort || 'date-desc',
    offset: reset ? 0 : cv.items.length,
    limit: cv.limit || 48,
  };
  try {
    const res = await cmd('catalog_query', { query });
    if (seq !== catalogSeq) return;
    const items = Array.isArray(res.items) ? res.items : [];
    cv.items = reset ? items : [...cv.items, ...items];
    cv.total = Number(res.total) || 0;
    if (res.facets) cv.facets = res.facets;
    cv.lastBatch = items.length;
    cv.error = null;
  } catch (err) {
    if (seq !== catalogSeq) return;
    cv.error = err?.message || String(err);
    if (!reset) cv.items = cv.items;
    cv.lastBatch = 0;
  }
  cv.loading = false;
  cv.loadingMore = false;
  if (state.view === 'catalog') {
    refreshCatalogFacetOptions();
    refreshCategoryBar();
    refreshCatalogActiveFilters();
    renderCatalogResultsOnly();
  }
}

function afterCatalogViewRender() {
  loadCatalog({ reset: true });
}

function resetCatalogFilters() {
  const cv = state.catalogView;
  closeFilters();
  cv.search = '';
  cv.category = state.uiPrefs.console || '';
  cv.source = '';
  cv.npsType = '';
  cv.genre = '';
  cv.sort = 'date-desc';
  cv.favoritesOnly = false;
  renderCurrentView();
}

function toggleCatalogView() {
  const order = ['grid', 'rail', 'list'];
  const idx = order.indexOf(state.catalogView.layout || 'grid');
  setUiPref('layout', order[(idx + 1) % order.length]);
}

function setCatalogCategory(value) {
  const cv = state.catalogView;
  const next = value || '';
  if (String(cv.category || '').toLowerCase() === next.toLowerCase() && !cv.source) return;
  cv.category = next;
  cv.source = '';
  if (!next) state.subCatalogs = { key: '', items: [] };
  syncConsolePref(next);
  renderCurrentView();
}

function stepCatalogCategory(dir) {
  const list = catalogTabValues();
  if (!list.length) return;
  const cv = state.catalogView;
  const isConsole = !!cv.category;
  const cur = String((isConsole ? cv.source : cv.category) || '').toLowerCase();
  let idx = list.findIndex((v) => String(v).toLowerCase() === cur);
  if (idx < 0) idx = 0;
  const next = list[(idx + dir + list.length) % list.length];
  if (isConsole) setCatalogSource(next);
  else setCatalogCategory(next);
}

function clearCatalogFilter(key) {
  const cv = state.catalogView;
  if (key === 'favoritesOnly') cv.favoritesOnly = false;
  else if (key === 'sort') cv.sort = 'date-desc';
  else if (['category', 'source', 'npsType', 'genre'].includes(key)) cv[key] = '';
  if (key === 'category') {
    state.subCatalogs = { key: '', items: [] };
    syncConsolePref('');
    renderCurrentView();
    return;
  }
  refreshCategoryBar();
  loadCatalog({ reset: true });
}

function openFilters() {
  if ($('.filter-backdrop')) return;
  const root = $('#modal-root');
  if (!root) return;
  state.lastFocus = document.activeElement;
  root.innerHTML = filterModalHtml();
  const backdrop = root.querySelector('.filter-backdrop');
  if (!backdrop) return;
  refreshIcons(backdrop);
  document.body.classList.add('overlay-open');
  backdrop.addEventListener('mousedown', (event) => {
    if (event.target === backdrop) closeFilters();
  });
  if (!prefersReducedMotion() && backdrop.animate) {
    backdrop.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 160 });
    const card = backdrop.querySelector('.filter-modal');
    if (card) card.animate(
      [{ opacity: 0, transform: 'translateY(16px) scale(.97)' }, { opacity: 1, transform: 'translateY(0) scale(1)' }],
      { duration: 260, easing: 'cubic-bezier(.2,.9,.25,1)' },
    );
  }
  if (nav) nav.focusFirst(backdrop);
}

function closeFilters() {
  const root = $('#modal-root');
  const modal = root?.querySelector('.filter-backdrop');
  if (!modal) return;
  root.innerHTML = '';
  if (!state.detail && !$('#gallery-overlay')) document.body.classList.remove('overlay-open');
  const back = state.lastFocus;
  state.lastFocus = null;
  if (back && document.contains(back)) {
    try { back.focus({ preventScroll: true }); } catch { /* rien */ }
  } else {
    $('#catalog-filters-open')?.focus({ preventScroll: true });
  }
}

function setPadType(name) {
  const id = String(name || '').toLowerCase();
  const xb = /xbox|x-box|xinput|microsoft|045e/.test(id);
  const ps = !name || (!xb && /playstation|dualshock|dualsense|sony|054c|wireless controller|ps[345]/.test(id));
  document.body.dataset.pad = ps ? 'ps' : 'xb';
}

async function loadFavorites() {
  const fv = state.favoritesView;
  const seq = ++favSeq;
  fv.loading = true;
  const host0 = $('#fav-results');
  if (host0 && !fv.items.length) {
    host0.innerHTML = favoritesResultsHtml();
    refreshIcons(host0);
  }
  try {
    const res = await cmd('catalog_query', {
      query: { search: fv.search || '', category: null, source: null, npsType: null, genre: null, favoritesOnly: true, sort: 'title-asc', offset: 0, limit: 120 },
    });
    if (seq !== favSeq) return;
    fv.items = Array.isArray(res.items) ? res.items : [];
    fv.total = Number(res.total) || 0;
  } catch {
    if (seq !== favSeq) return;
    fv.items = [];
    fv.total = 0;
  }
  fv.loading = false;
  const host = $('#fav-results');
  if (!host) return;
  host.innerHTML = favoritesResultsHtml();
  refreshIcons(host);
  hydrateImages(host);
  const grid = host.querySelector('#fav-grid');
  if (grid) animateCards(grid, '.card');
}

function afterFavoritesViewRender() {
  loadFavorites();
}

// ---------------------------------------------------------------- téléchargements : suivi en direct

function currentDlSig() {
  return (state.downloads.items || []).map((i) => `${i.id}:${i.status}:${i.retryCount}:${i.error || ''}`).join('|');
}

function captureDlFocus() {
  const el = document.activeElement;
  const row = el?.closest?.('[data-dl-id]');
  if (!row) return null;
  return { rowId: row.dataset.dlId, action: el.dataset?.action || '' };
}

function restoreDlFocus(info) {
  if (!info) return;
  const host = $('#downloads-list');
  if (!host) return;
  const row = host.querySelector(`[data-dl-id="${cssEsc(info.rowId)}"]`);
  if (!row) {
    const fallback = host.querySelector('.dl-actions .btn') || $('#dl-url');
    if (fallback) fallback.focus({ preventScroll: true });
    return;
  }
  let target = null;
  if (info.action) target = row.querySelector(`[data-action="${info.action}"]`);
  if (!target) target = row.querySelector('.dl-actions .btn');
  if (target) target.focus({ preventScroll: true });
}

function afterDownloadsViewRender() {
  dlSig = currentDlSig();
}

function syncDownloadsView() {
  const host = $('#downloads-list');
  if (!host) return;
  const meta = $('#dl-meta-bar');
  if (meta) {
    const html = dlMetaHtml();
    if (meta.dataset.html !== html) {
      meta.dataset.html = html;
      meta.innerHTML = html;
      refreshIcons(meta);
    }
  }
  const sig = currentDlSig();
  if (sig !== dlSig) {
    const focusInfo = captureDlFocus();
    dlSig = sig;
    host.innerHTML = downloadRowsHtml();
    refreshIcons(host);
    restoreDlFocus(focusInfo);
  } else {
    updateDownloadProgress();
  }
}

function updateDownloadProgress() {
  const host = $('#downloads-list');
  if (!host) return;
  for (const item of state.downloads.items || []) {
    const row = host.querySelector(`[data-dl-id="${cssEsc(item.id)}"]`);
    if (!row) continue;
    const pct = progressPct(item);
    const bar = row.querySelector('[data-dl-bar]');
    if (bar) bar.style.width = `${pct.toFixed(1)}%`;
    const rec = row.querySelector('[data-dl-received]');
    if (rec) rec.textContent = item.total > 0 ? `${formatBytes(item.received)} / ${formatBytes(item.total)}` : formatBytes(item.received || 0);
    const pctEl = row.querySelector('[data-dl-pct]');
    if (pctEl) pctEl.textContent = item.total > 0 ? `${pct.toFixed(1)} %` : '';
    const speedEl = row.querySelector('[data-dl-speed-v]');
    if (speedEl && item.status === 'running') speedEl.textContent = formatSpeed(item.speedBps || 0);
    const eta = row.querySelector('[data-dl-eta]');
    if (eta && item.status === 'running') {
      eta.textContent = item.etaSecs != null ? t('downloads.eta', { time: formatDuration(item.etaSecs) }) : t('downloads.etaCalculating');
    }
  }
}

function updateDashboardDownloaded() {
  const done = completedStats();
  const value = $('#stat-downloaded');
  if (value) value.textContent = formatBytes(done.bytes);
  const sub = $('#stat-downloaded-sub');
  if (sub) sub.textContent = t('dashboard.statsDownloadedSub', { count: formatNumber(done.count) });
}

function updateDashboardLive() {
  if (state.view !== 'dashboard') return;
  const ev = state.downloads;
  const speedEl = $('#stat-speed');
  if (speedEl) speedEl.textContent = formatSpeed(ev.aggregateSpeedBps || 0);
  const subEl = $('#stat-speed-sub');
  if (subEl) {
    subEl.textContent = (ev.activeCount || 0) > 0
      ? t('dashboard.statsSpeedActive', { count: ev.activeCount, queued: ev.queuedCount || 0 })
      : t('dashboard.statsSpeedIdle');
  }
  const listEl = $('#dash-active-list');
  const strip = $('#dash-active-strip');
  if (listEl) {
    const active = (ev.items || []).filter((i) => ['running', 'paused', 'queued'].includes(i.status));
    if (strip) strip.classList.toggle('hidden', active.length === 0);
    const sig = active.map((i) => `${i.id}:${i.status}`).join('|');
    if (sig !== state.dashActiveSig) {
      state.dashActiveSig = sig;
      listEl.innerHTML = dashActiveHtml();
      refreshIcons(listEl);
    } else {
      for (const item of active) {
        const row = listEl.querySelector(`[data-dash-id="${cssEsc(item.id)}"]`);
        if (!row) continue;
        const bar = row.querySelector('.progress-bar');
        if (bar) bar.style.width = `${progressPct(item).toFixed(1)}%`;
        const meta = row.querySelector('.dash-dl-meta');
        if (meta) {
          const running = item.status === 'running';
          const eta = item.etaSecs != null ? t('downloads.eta', { time: formatDuration(item.etaSecs) }) : t('downloads.etaCalculating');
          meta.innerHTML = `${esc(formatBytes(item.received))} / ${item.total > 0 ? esc(formatBytes(item.total)) : '—'}${running ? ` · <span class="dl-speed">${icon('Zap')} ${esc(formatSpeed(item.speedBps || 0))}</span> · ${esc(eta)}` : ''}`;
          refreshIcons(meta);
        }
      }
    }
  }
  const wrap = $('#chart-wrap');
  if (wrap) wrap.classList.toggle('is-empty', !hasSpeedActivity());
  drawSpeedChart();
}

async function maybeRefreshHistory(ev) {
  const sig = terminalSig(ev.items || []);
  if (sig === state.historySig) return;
  state.historySig = sig;
  try {
    const list = await cmd('history_list');
    state.history = Array.isArray(list) ? list : [];
    const clearBtn = $('[data-action="clear-history"]');
    if (clearBtn) clearBtn.disabled = !state.history.length;
    if (state.view === 'history' && !state.detail) {
      const panel = $('#history-panel');
      if (panel) {
        panel.innerHTML = historyBodyHtml();
        refreshIcons(panel);
        hydrateImages(panel);
      }
    }
    if (state.view === 'dashboard') updateDashboardDownloaded();
  } catch { /* rien */ }
}

function applyDownloadsEvent(ev, { sample = true } = {}) {
  if (!ev) return;
  state.downloads = { ...state.downloads, ...ev, items: Array.isArray(ev.items) ? ev.items : (state.downloads.items || []) };
  if (sample) {
    const now = Date.now();
    state.speedSeries.push({ t: now, v: Number(ev.aggregateSpeedBps) || 0 });
    if (state.speedSeries.length > 600) state.speedSeries.splice(0, state.speedSeries.length - 600);
    while (state.speedSeries.length && now - state.speedSeries[0].t > 65000) state.speedSeries.shift();
  }
  updateNavBadges();
  maybeRefreshHistory(state.downloads);
  if (state.view === 'dashboard') updateDashboardLive();
  else if (state.view === 'downloads') syncDownloadsView();
}

async function dlAction(action, id) {
  try {
    await cmd(action, { id });
    const snap = await cmd('downloads_snapshot');
    if (snap) applyDownloadsEvent(snap, { sample: false });
  } catch (err) {
    toast(t('toast.error', { message: err?.message || String(err) }), 'error');
  }
}

async function onAddDownloadSubmit(event) {
  event.preventDefault();
  const urlEl = $('#dl-url');
  const nameEl = $('#dl-name');
  const url = (urlEl?.value || '').trim();
  const name = (nameEl?.value || '').trim();
  if (!/^https?:\/\/\S+$/i.test(url)) {
    toast(t('downloads.urlInvalid'), 'error');
    urlEl?.focus();
    return;
  }
  try {
    const item = await cmd('downloads_enqueue', { request: { url, name: name || null, title: null } });
    toast(t('downloads.added', { name: item?.name || name || url }), 'success');
    if (urlEl) urlEl.value = '';
    if (nameEl) nameEl.value = '';
    const snap = await cmd('downloads_snapshot');
    if (snap) applyDownloadsEvent(snap);
    if (urlEl) urlEl.focus();
  } catch (err) {
    toast(t('toast.error', { message: err?.message || String(err) }), 'error');
  }
}

// ---------------------------------------------------------------- favoris

function updateFavoriteButtons() {
  for (const btn of $$('[data-fav-id]')) {
    const active = state.favorites.has(btn.dataset.favId);
    const label = active ? t('detail.removeFavorite') : t('detail.addFavorite');
    btn.classList.toggle('is-active', active);
    btn.setAttribute('aria-pressed', String(active));
    btn.setAttribute('aria-label', label);
    btn.title = label;
    const labeled = btn.dataset.labeled === '1';
    btn.innerHTML = icon('Heart') + (labeled ? `<span class="fav-text">${esc(label)}</span>` : '');
    refreshIcons(btn);
  }
}

async function toggleFavorite(id) {
  if (!id) return;
  try {
    const list = await cmd('toggle_favorite', { id });
    state.favorites = new Set(list || []);
    const added = state.favorites.has(id);
    updateFavoriteButtons();
    updateNavBadges();
    toast(added ? t('toast.favoriteAdded') : t('toast.favoriteRemoved'), added ? 'success' : 'info', 2200);
    if (state.view === 'favorites') await loadFavorites();
  } catch (err) {
    toast(t('toast.error', { message: err?.message || String(err) }), 'error');
  }
}

// ---------------------------------------------------------------- fiche, groupe et galerie

function entryFromDetail(id) {
  const d = state.detail;
  if (!d) return null;
  return d.group.find((g) => g.id === id) || (d.entry.id === id ? d.entry : null);
}

async function enqueueRequests(requests) {
  if (!requests.length) {
    toast(t('detail.noLinks'), 'info');
    return 0;
  }
  try {
    const created = await cmd('downloads_enqueue_many', { requests });
    const count = Array.isArray(created) ? created.length : 0;
    const snap = await cmd('downloads_snapshot');
    if (snap) applyDownloadsEvent(snap);
    toast(t('detail.addedDownloads', { count }), 'success');
    return count;
  } catch (err) {
    toast(t('toast.error', { message: err?.message || String(err) }), 'error');
    return 0;
  }
}

async function enqueueEntries(entries) {
  const requests = [];
  for (const entry of entries || []) {
    const link = pickPrimaryLink(entry);
    if (!link) continue;
    requests.push({
      url: link.url,
      name: entry.title || null,
      title: entry.title || null,
      sourceId: entry.catalogSource || null,
    });
  }
  if (!requests.length) {
    toast(t('detail.noLinks'), 'info');
    return 0;
  }
  return enqueueRequests(requests);
}

async function enqueueSingleLink(entryId, url) {
  const entry = entryFromDetail(entryId) || state.featured.find((e) => e.id === entryId);
  if (!entry || !url) return;
  await enqueueRequests([{ url, name: entry.title || null, title: entry.title || null, sourceId: entry.catalogSource || null }]);
}

async function quickDownload(entryId) {
  let entry = state.featured.find((e) => e.id === entryId);
  if (!entry) {
    try { entry = await cmd('catalog_entry', { id: entryId }); } catch { entry = null; }
  }
  if (entry) await enqueueEntries([entry]);
}

async function openDetail(id) {
  if (!id) return;
  state.lastFocus = document.activeElement;
  try {
    const entry = await cmd('catalog_entry', { id });
    if (!entry) {
      toast(t('toast.error', { message: t('detail.noLinks') }), 'error');
      return;
    }
    let group = [];
    if (entry.titleId) {
      try {
        const g = await cmd('catalog_group', { titleId: entry.titleId });
        group = Array.isArray(g) ? g : [];
      } catch { group = []; }
    }
    if (!group.some((g) => g.id === entry.id)) group = [entry, ...group];
    const shots = (entry.screenshots || []).length
      ? entry.screenshots
      : (group.find((g) => (g.screenshots || []).length)?.screenshots || []);
    const selected = new Set(group.filter((g) => (g.links || []).length).map((g) => g.id));
    state.detail = { entry, group, selected, shots };
    state.galleryIndex = 0;
    renderDetail();
  } catch (err) {
    toast(t('toast.error', { message: err?.message || String(err) }), 'error');
  }
}

function renderDetail() {
  let root = $('#detail-root');
  if (!root) {
    root = document.createElement('div');
    root.id = 'detail-root';
    document.body.appendChild(root);
  }
  root.innerHTML = detailOverlayHtml();
  refreshIcons(root);
  hydrateImages(root);
  document.body.classList.add('overlay-open');
  const overlay = root.querySelector('.detail-overlay');
  if (overlay && !prefersReducedMotion()) {
    gsap.fromTo(overlay, { opacity: 0 }, { opacity: 1, duration: 0.28, ease: 'power1.out', clearProps: 'opacity' });
    const sheet = overlay.querySelector('.detail-scroll');
    if (sheet) gsap.fromTo(sheet, { y: 28 }, { y: 0, duration: 0.45, ease: 'power3.out', clearProps: 'transform' });
  }
  if (nav) nav.focusFirst(overlay);
}

function closeDetail() {
  if ($('#gallery-overlay')) closeGallery();
  const root = $('#detail-root');
  if (root) root.innerHTML = '';
  state.detail = null;
  document.body.classList.remove('overlay-open');
  const back = state.lastFocus;
  state.lastFocus = null;
  if (back && document.contains(back)) {
    try { back.focus({ preventScroll: true }); } catch { /* rien */ }
  }
}

function updateDetailSelectionUi() {
  const d = state.detail;
  if (!d) return;
  const count = d.group.filter((g) => d.selected.has(g.id) && (g.links || []).length).length;
  for (const el of $$('.group-selected')) el.textContent = detailSelectionLabel();
  const btn = $('#btn-download-selected');
  if (btn) {
    btn.disabled = count === 0;
    const sp = btn.querySelector('span');
    if (sp) sp.textContent = t('detail.downloadSelected', { count });
  }
}

function renderGallery() {
  const modalRoot = document.getElementById('modal-root');
  if (!modalRoot) return;
  const old = $('#gallery-overlay');
  if (old) old.remove();
  const g = document.createElement('div');
  g.id = 'gallery-overlay';
  g.className = 'gallery-overlay';
  g.setAttribute('role', 'dialog');
  g.setAttribute('aria-modal', 'true');
  g.innerHTML = galleryHtml();
  modalRoot.appendChild(g);
  refreshIcons(g);
  hydrateImages(g);
  if (!prefersReducedMotion()) gsap.fromTo(g, { opacity: 0 }, { opacity: 1, duration: 0.22, ease: 'power1.out', clearProps: 'opacity' });
  if (nav) nav.focusFirst(g);
}

function openGallery(index) {
  const shots = state.detail?.shots || [];
  if (!shots.length) return;
  state.galleryIndex = Math.max(0, Math.min(shots.length - 1, Number(index) || 0));
  renderGallery();
}

function closeGallery() {
  const g = $('#gallery-overlay');
  if (g) g.remove();
  if (nav) {
    const shot = document.querySelector('.detail-overlay [data-action="open-shot"]');
    if (shot) shot.focus({ preventScroll: true });
  }
}

function stepGallery(delta) {
  const shots = state.detail?.shots || [];
  if (shots.length < 2) return;
  state.galleryIndex = (state.galleryIndex + delta + shots.length) % shots.length;
  renderGallery();
}

function handleBack() {
  if ($('#gallery-overlay')) { closeGallery(); return; }
  if (state.sidebar.open) { toggleSidebar(false); return; }
  const modal = $('.modal-backdrop');
  if (modal) { modal.querySelector('[data-modal-cancel]')?.click(); return; }
  if (state.detail) { closeDetail(); return; }
  if (state.view !== 'dashboard') switchView('dashboard');
}

function shiftView(dir) {
  if ($('#gallery-overlay') || state.detail || $('.modal-backdrop')) return;
  const order = ['dashboard', 'catalog', 'favorites', 'downloads', 'history', 'settings'];
  const idx = order.indexOf(state.view);
  const next = order[(idx + dir + order.length) % order.length];
  switchView(next, { focusNav: true });
}

// ---------------------------------------------------------------- réglages et historique

async function applySettings(patch, { silent = false } = {}) {
  try {
    const s = await cmd('update_settings', { patch });
    state.settings = { ...state.settings, ...(s || {}) };
    if (!silent) toast(t('settings.saved'), 'success', 2000);
    return state.settings;
  } catch (err) {
    toast(t('toast.error', { message: err?.message || String(err) }), 'error');
    return null;
  }
}

async function onSettingChange(el) {
  const key = el.dataset.setting;
  let value;
  if (el.type === 'checkbox') value = el.checked;
  else if (key === 'maxConcurrent') value = parseInt(el.value, 10) || 3;
  else value = el.value;
  const s = await applySettings({ [key]: value }, { silent: true });
  if (!s) {
    if (el.type === 'checkbox') el.checked = !value;
    else if (state.settings) el.value = state.settings[key] ?? value;
    return;
  }
  if (key === 'language') {
    setLanguage(s.language || 'auto');
    state.language = s.language || 'auto';
    renderShell();
    renderCurrentView();
    toast(t('settings.saved'), 'success', 1800);
  } else {
    toast(t('settings.saved'), 'success', 1800);
    if (key === 'maxConcurrent' || key === 'segmented') updateTopbar();
  }
}

async function saveDest() {
  const input = $('#settings-dest');
  const val = (input?.value || '').trim();
  if (!val) { toast(t('settings.baseUrlInvalid'), 'error'); return; }
  const s = await applySettings({ destDir: val });
  if (s && input) input.value = s.destDir;
}

async function saveUrl() {
  const input = $('#settings-url');
  const val = (input?.value || '').trim();
  if (!/^https?:\/\/\S+$/i.test(val)) {
    toast(t('settings.baseUrlInvalid'), 'error');
    input?.focus();
    return;
  }
  const s = await applySettings({ catalogBaseUrl: val }, { silent: true });
  if (s) {
    if (input) input.value = s.catalogBaseUrl;
    toast(t('settings.urlSaved'), 'success');
  }
}

async function browseFolder() {
  if (!isTauri) {
    toast(t('settings.browseUnavailable'), 'info');
    return;
  }
  try {
    const dir = await pickFolder(state.settings?.destDir);
    if (!dir) return;
    const s = await applySettings({ destDir: dir });
    if (s) {
      const input = $('#settings-dest');
      if (input) input.value = s.destDir;
    }
  } catch (err) {
    toast(t('toast.error', { message: err?.message || String(err) }), 'error');
  }
}

async function clearCache() {
  const ok = await confirmDialog({
    title: t('settings.clearCacheConfirmTitle'), text: t('settings.clearCacheConfirmText'),
    confirmLabel: t('settings.clearCache'), cancelLabel: t('common.cancel'), danger: true,
  });
  if (!ok) return;
  try {
    await cmd('clear_image_cache');
    clearImageMemoryCache();
    const sys = await cmd('get_system_stats', { destDir: state.settings?.destDir || null });
    if (sys) state.system = sys;
    toast(t('settings.cacheCleared'), 'success');
    renderCurrentView();
  } catch (err) {
    toast(t('toast.error', { message: err?.message || String(err) }), 'error');
  }
}

async function clearHistory() {
  const ok = await confirmDialog({
    title: t('history.clearConfirmTitle'), text: t('history.clearConfirmText'),
    confirmLabel: t('history.clear'), cancelLabel: t('common.cancel'), danger: true,
  });
  if (!ok) return;
  try {
    await cmd('history_clear');
    state.history = [];
    toast(t('history.cleared'), 'success');
    if (state.view === 'history') {
      const panel = $('#history-panel');
      if (panel) { panel.innerHTML = historyBodyHtml(); refreshIcons(panel); }
      const btn = $('[data-action="clear-history"]');
      if (btn) btn.disabled = true;
    }
    if (state.view === 'dashboard') updateDashboardDownloaded();
  } catch (err) {
    toast(t('toast.error', { message: err?.message || String(err) }), 'error');
  }
}

// ---------------------------------------------------------------- actions

let favSearchDebounce = null;

async function handleAction(action, el, event) {
  switch (action) {
    case 'nav':
      switchView(el.dataset.view);
      if (state.sidebar.open) toggleSidebar(false);
      break;
    case 'toggle-sidebar': toggleSidebar(); break;
    case 'close-sidebar': toggleSidebar(false); break;
    case 'sidebar-tab': setSidebarTab(el.dataset.tab); break;
    case 'select-console': selectConsole(el.dataset.console); break;
    case 'open-console': openConsole(el.dataset.console); break;
    case 'catalog-source': setCatalogSource(el.dataset.value); break;
    case 'set-layout': setUiPref('layout', el.dataset.layout); break;
    case 'set-art': setUiPref('art', el.dataset.art); break;
    case 'set-size': setUiPref('cardSize', el.dataset.size); break;
    case 'set-accent': setUiPref('accent', el.dataset.accent); break;
    case 'step-pref': stepPref(el.dataset.pref, Number(el.dataset.dir) || 1); break;
    case 'toggle-pref': setUiPref(el.dataset.pref, !state.uiPrefs[el.dataset.pref]); break;
    case 'reset-prefs': resetUiPrefs(); break;
    case 'retry-boot': boot(); break;
    case 'toggle-favorite': toggleFavorite(el.dataset.favId || el.dataset.id || el.closest('[data-entry-id]')?.dataset.entryId); break;
    case 'open-entry': case 'hero-open': openDetail(el.dataset.id || el.dataset.entryId); break;
    case 'hero-download': quickDownload(el.dataset.id); break;
    case 'hero-dot': state.featuredIndex = parseInt(el.dataset.index, 10) || 0; renderHeroPanel(); break;
    case 'check-update': checkUpdates(true); break;
    case 'update-now': runUpdate(); break;
    case 'load-full': loadCatalogMode('full'); break;
    case 'load-light': loadCatalogMode('light'); break;
    case 'load-more':
      if (!state.catalogView.loadingMore && !state.catalogView.loading) loadCatalog({ reset: false });
      break;
    case 'catalog-retry': loadCatalog({ reset: true }); break;
    case 'catalog-category': setCatalogCategory(el.dataset.value); break;
    case 'catalog-category-step': stepCatalogCategory(Number(el.dataset.dir) || 1); break;
    case 'open-filters': openFilters(); break;
    case 'close-filters': closeFilters(); break;
    case 'toggle-catalog-view': toggleCatalogView(); break;
    case 'clear-filter': clearCatalogFilter(el.dataset.filterKey); break;
    case 'reset-filters': resetCatalogFilters(); break;
    case 'toggle-fav-filter':
      state.catalogView.favoritesOnly = !state.catalogView.favoritesOnly;
      refreshCatalogFacetOptions();
      loadCatalog({ reset: true });
      break;
    case 'toggle-fullscreen': toggleFullscreen(); break;
    case 'open-link': openExternal(el.dataset.url); break;
    case 'copy-link': copyText(el.dataset.url || ''); break;
    case 'open-folder': openFolder(el.dataset.path); break;
    case 'close-detail': closeDetail(); break;
    case 'close-gallery': closeGallery(); break;
    case 'gallery-prev': stepGallery(-1); break;
    case 'gallery-next': stepGallery(1); break;
    case 'open-shot': openGallery(el.dataset.index); break;
    case 'download-link': enqueueSingleLink(el.dataset.entryId, el.dataset.url); break;
    case 'download-entry': {
      const entry = entryFromDetail(el.dataset.id);
      if (entry) await enqueueEntries([entry]);
      break;
    }
    case 'download-selected': {
      const d = state.detail;
      if (d) await enqueueEntries(d.group.filter((g) => d.selected.has(g.id) && (g.links || []).length));
      break;
    }
    case 'download-all': {
      const d = state.detail;
      if (d) await enqueueEntries(d.group);
      break;
    }
    case 'dl-pause': dlAction('downloads_pause', el.dataset.id); break;
    case 'dl-resume': dlAction('downloads_resume', el.dataset.id); break;
    case 'dl-cancel': dlAction('downloads_cancel', el.dataset.id); break;
    case 'dl-retry': dlAction('downloads_retry', el.dataset.id); break;
    case 'dl-remove': dlAction('downloads_remove', el.dataset.id); break;
    case 'clear-completed':
      try {
        await cmd('downloads_clear_completed');
        const snap = await cmd('downloads_snapshot');
        if (snap) applyDownloadsEvent(snap, { sample: false });
      } catch (err) {
        toast(t('toast.error', { message: err?.message || String(err) }), 'error');
      }
      break;
    case 'clear-history': clearHistory(); break;
    case 'browse-folder': browseFolder(); break;
    case 'save-dest': saveDest(); break;
    case 'save-url': saveUrl(); break;
    case 'clear-cache': clearCache(); break;
    default:
      console.warn('Action inconnue :', action);
  }
}

function onClick(event) {
  const el = event.target.closest?.('[data-action]');
  if (!el || el.disabled) return;
  event.preventDefault();
  Promise.resolve(handleAction(el.dataset.action, el, event)).catch((err) => {
    console.error(err);
    toast(t('toast.error', { message: err?.message || String(err) }), 'error');
  });
}

function onChange(event) {
  const el = event.target;
  if (!el || !el.matches) return;
  if (el.matches('[data-setting]')) {
    onSettingChange(el);
    return;
  }
  if (el.matches('[data-pref-select]')) {
    if (el.dataset.prefSelect === 'console') selectConsole(el.value);
    return;
  }
  if (el.matches('[data-filter]')) {
    const key = el.dataset.filter;
    const cv = state.catalogView;
    if (key === 'sort') cv.sort = el.value || 'date-desc';
    else cv[key] = el.value || '';
    if (key === 'category') {
      if (!cv.category) state.subCatalogs = { key: '', items: [] };
      syncConsolePref(cv.category);
      cv.source = '';
      renderCurrentView();
      return;
    }
    loadCatalog({ reset: true });
    return;
  }
  if (el.matches('[data-group-check]')) {
    const d = state.detail;
    if (!d) return;
    if (el.checked) d.selected.add(el.dataset.groupCheck);
    else d.selected.delete(el.dataset.groupCheck);
    updateDetailSelectionUi();
  }
}

function onInput(event) {
  const el = event.target;
  if (!el || !el.id) return;
  if (el.id === 'catalog-search') {
    state.catalogView.search = el.value;
    clearTimeout(searchDebounce);
    searchDebounce = setTimeout(() => { loadCatalog({ reset: true }); }, 170);
  } else if (el.id === 'favorites-search') {
    state.favoritesView.search = el.value;
    clearTimeout(favSearchDebounce);
    favSearchDebounce = setTimeout(() => { loadFavorites(); }, 170);
  }
}

function onSubmit(event) {
  if (event.target && event.target.id === 'download-form') {
    event.preventDefault();
    onAddDownloadSubmit(event);
  }
}

function onEntryKeys(event) {
  const el = event.target;
  if (!el || !el.id || event.key !== 'Enter') return;
  if (el.id === 'settings-dest' || el.id === 'settings-url') {
    event.preventDefault();
    if (el.id === 'settings-dest') saveDest();
    else saveUrl();
  }
}

function onGalleryKeys(event) {
  if (!$('#gallery-overlay')) return;
  if (event.key === 'ArrowLeft' || event.key === 'ArrowRight') {
    event.preventDefault();
    event.stopImmediatePropagation();
    stepGallery(event.key === 'ArrowLeft' ? -1 : 1);
  }
}

function start() {
  if (nav) return;
  setPadType(null);
  nav = createNavigation({
    onBack: handleBack,
    onToggleSidebar: () => { toggleSidebar(); },
    onToggleFullscreen: () => { toggleFullscreen(); },
    onToggleFavorite: (id) => { toggleFavorite(id); },
    onShiftView: (dir) => shiftView(dir),
    onToggleView: () => {
      if (state.view === 'catalog' && !state.detail && !$('#gallery-overlay') && !$('.modal-backdrop')) toggleCatalogView();
      else toggleFullscreen();
    },
    onFilter: () => {
      if (state.view === 'catalog' && !state.detail && !$('#gallery-overlay') && !$('.modal-backdrop')) {
        openFilters();
        return true;
      }
      return false;
    },
    onStepCategory: (dir) => {
      if (state.view === 'catalog' && !state.detail && !$('#gallery-overlay') && !$('.modal-backdrop')) stepCatalogCategory(dir);
      else shiftView(dir);
      return true;
    },
    onGamepad: (name) => {
      state.gamepadName = name;
      setPadType(name);
      updateGamepadUi();
      if (name) toast(t('toast.gamepadConnected', { name: name.split(' (')[0] }), 'info', 3000);
    },
  });
  document.addEventListener('click', onClick);
  document.addEventListener('change', onChange);
  document.addEventListener('input', onInput);
  document.addEventListener('submit', onSubmit);
  document.addEventListener('keydown', onEntryKeys);
  window.addEventListener('keydown', onGalleryKeys, true);
  boot();
}

start();
