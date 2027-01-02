// Rendu HTML : tableau de bord façon console, catalogue (par console et sous-catalogue), favoris.

import { prefersReducedMotion, refreshIcons } from './ui.js';
import {
  state, $, t, icon, esc, formatNumber, formatBytes, formatSpeed, plainText, platformClass, platformBadge,
  cardHtml, favBtnHtml, emptyState, pageHead, fallbackBanner, chooseBanner, chooseCover,
  fallbackCover, gridAttrs, progressPct, statusLabel,
} from './state.js';

// Jeux mis en avant : filtrés sur la console choisie quand il y en a une.
export function activeFeatured() {
  const wanted = String(state.uiPrefs?.console || '').toLowerCase();
  if (!wanted) return state.featured || [];
  const fromConsole = (state.consoleFeatured || []).filter((e) => String(e.category || '').toLowerCase() === wanted);
  if (fromConsole.length) return fromConsole;
  return (state.featured || []).filter((e) => String(e.category || '').toLowerCase() === wanted);
}

const CONSOLE_ICONS = {
  ps5: 'Gamepad2', ps4: 'Gamepad', ps3: 'Disc3', psv: 'Tv', psp: 'Monitor',
  psx: 'Layers', psm: 'Cpu', homebrew: 'Rocket',
};

function consoleIconFor(value) {
  return CONSOLE_ICONS[platformClass(value)] || 'Gamepad2';
}

export function consoleTilesHtml() {
  const cats = catalogCategoryItems().filter((c) => (Number(c.count) || 0) > 0);
  if (!cats.length) {
    return `<div class="console-tiles console-tiles-empty">${icon('LoaderCircle', 'spin')} <span>${esc(t('common.loading'))}</span></div>`;
  }
  return `<div class="console-tiles" role="list" aria-label="${esc(t('dashboard.chooseTitle'))}">${cats.map((c) => {
    const pf = platformClass(c.value);
    return `<button class="console-tile" type="button" role="listitem" data-pf="${esc(pf)}" data-action="open-console" data-console="${esc(c.value)}" aria-label="${esc(c.label || c.value)}">
      <span class="console-tile-top">
        <span class="console-tile-icon">${icon(consoleIconFor(c.value))}</span>
        <span class="console-tile-arrow">${icon('ArrowUpRight')}</span>
      </span>
      <span class="console-tile-text"><strong>${esc(c.label || c.value)}</strong><span>${esc(t('dashboard.consoleCount', { count: formatNumber(c.count || 0) }))}</span></span>
    </button>`;
  }).join('')}</div>`;
}

const heroEmpty = () => `<section class="hero hero-empty panel">
  <div class="hero-empty-art"><img src="${fallbackBanner}" alt="" draggable="false"></div>
  <div class="hero-empty-text">
    <span class="hero-tag">${icon('Sparkles')} ${esc(t('dashboard.heroTag'))}</span>
    <h2>${esc(t('dashboard.emptyTitle'))}</h2>
    <p>${esc(t('dashboard.emptyText'))}</p>
    <button class="btn btn-primary btn-lg" type="button" data-action="retry-boot">${icon('RefreshCw')} ${esc(t('common.retry'))}</button>
  </div>
</section>`;

export function heroHtml() {
  const featured = activeFeatured();
  if (!featured.length) {
    if (state.uiPrefs?.console) {
      return `<section class="hero hero-empty panel">
        <div class="hero-empty-art"><img src="${fallbackBanner}" alt="" draggable="false"></div>
        <div class="hero-empty-text">
          <span class="hero-tag">${icon('Gamepad2')} ${esc(state.uiPrefs.console)}</span>
          <h2>${esc(t('dashboard.consoleEmptyTitle'))}</h2>
          <p>${esc(t('dashboard.consoleEmptyText'))}</p>
          <button class="btn btn-primary btn-lg" type="button" data-action="open-console" data-console="${esc(state.uiPrefs.console)}">${icon('Library')} ${esc(t('dashboard.consoleOpenCatalog'))}</button>
        </div>
      </section>`;
    }
    return heroEmpty();
  }
  const idx = Math.min(state.featuredIndex, featured.length - 1);
  const e = featured[idx];
  const desc = plainText(e.description);
  const descShort = desc.length > 230 ? `${desc.slice(0, 230).trimEnd()}…` : desc;
  const meta = [
    e.metacritic ? `<span class="meta-item">${icon('Gauge')} ${esc(String(e.metacritic))}</span>` : '',
    e.rating ? `<span class="meta-item">${icon('Star')} ${Number(e.rating).toFixed(1)}</span>` : '',
    e.releaseDate ? `<span class="meta-item">${icon('Calendar')} ${esc(String(e.releaseDate).slice(0, 4))}</span>` : '',
    e.size ? `<span class="meta-item">${icon('HardDrive')} ${esc(e.size)}</span>` : '',
  ].filter(Boolean).join('');
  return `<section class="hero" data-entry-id="${esc(e.id)}">
    <div class="hero-bg"><img data-src="${esc(chooseBanner(e))}" data-fallback="${fallbackBanner}" alt="" draggable="false"></div>
    <div class="hero-shade"></div>
    <div class="hero-content">
      <div class="hero-text">
        <span class="hero-tag">${icon('Sparkles')} ${esc(t('dashboard.heroTag'))}</span>
        <h2 class="hero-title">${esc(e.title)}</h2>
        <div class="hero-badges">${platformBadge(e.category)}${e.hasUpdates ? `<span class="badge badge-update">${icon('Sparkles')} ${esc(t('catalog.badgeUpdateAvailable'))}</span>` : ''}</div>
        ${meta ? `<div class="hero-meta">${meta}</div>` : ''}
        ${descShort ? `<p class="hero-desc">${esc(descShort)}</p>` : ''}
        <div class="hero-actions">
          <button class="btn btn-primary btn-lg" type="button" data-action="hero-open" data-id="${esc(e.id)}" data-autofocus>${icon('Play')} ${esc(t('dashboard.viewGame'))}</button>
          ${favBtnHtml(e.id, { labeled: true })}
        </div>
      </div>
      <div class="hero-cover"><img data-src="${esc(chooseCover(e))}" data-fallback="${fallbackCover}" alt="" draggable="false"></div>
    </div>
    <div class="hero-dots">${featured.map((_, i) => `<button class="hero-dot ${i === idx ? 'is-active' : ''}" type="button" data-action="hero-dot" data-index="${i}" aria-label="${i + 1} / ${featured.length}"></button>`).join('')}</div>
  </section>`;
}

function formatTime(seconds) {
  const s = Math.max(0, Math.round(Number(seconds) || 0));
  if (s >= 3600) return `${Math.floor(s / 3600)} h ${Math.round((s % 3600) / 60)} min`;
  if (s >= 60) return `${Math.floor(s / 60)} min ${s % 60} s`;
  return `${s} s`;
}

// Bandeau compact des téléchargements en cours, sous le héros.
export function dashActiveHtml() {
  const items = state.downloads.items || [];
  const order = { running: 0, paused: 1, queued: 2 };
  const active = items.filter((i) => i.status in order).sort((a, b) => order[a.status] - order[b.status]).slice(0, 2);
  if (!active.length) return '';
  return active.map((item) => {
    const pct = progressPct(item);
    const running = item.status === 'running';
    const eta = item.etaSecs != null ? t('downloads.eta', { time: formatTime(item.etaSecs) }) : t('downloads.etaCalculating');
    return `<div class="dash-dl" data-dash-id="${esc(item.id)}">
      <span class="dash-dl-name" title="${esc(item.name)}">${esc(item.name)}</span>
      <div class="progress"><span class="progress-bar" style="width:${pct.toFixed(1)}%"></span></div>
      <span class="dash-dl-meta">${esc(formatBytes(item.received))} / ${item.total > 0 ? esc(formatBytes(item.total)) : '—'}${running ? ` · <span class="dl-speed">${icon('Zap')} ${esc(formatSpeed(item.speedBps))}</span> · ${esc(eta)}` : ''}</span>
      <span class="status-chip st-${esc(item.status)}">${esc(statusLabel(item.status))}</span>
    </div>`;
  }).join('');
}

export function renderDashboardHtml() {
  const hasActive = (state.downloads.items || []).some((i) => ['running', 'paused', 'queued'].includes(i.status));
  return `<div class="dash">
    <section class="dash-top">
      <div class="dash-top-text">
        <p class="eyebrow">${esc(t('dashboard.eyebrow'))}</p>
        <h1>${esc(t('dashboard.chooseTitle'))}</h1>
        <p class="page-sub">${esc(t('dashboard.chooseSub'))}</p>
      </div>
      ${consoleTilesHtml()}
    </section>
    <div id="dash-hero" class="dash-hero">${heroHtml()}</div>
    <section class="dash-active panel ${hasActive ? '' : 'hidden'}" id="dash-active-strip">
      <div class="dash-active-head">
        <span class="dash-active-title">${icon('Download')} ${esc(t('dashboard.activeTitle'))}</span>
        <button class="btn btn-ghost btn-sm" type="button" data-action="nav" data-view="downloads">${esc(t('dashboard.seeAll'))} ${icon('ArrowUpRight')}</button>
      </div>
      <div id="dash-active-list">${dashActiveHtml()}</div>
    </section>
  </div>`;
}

// ---------------------------------------------------------------- catalogue

const FACETS = {
  category: ['categories', 'catalog.filter.allCategories', 'catalog.filter.category'],
  source: ['sources', 'catalog.filter.allSources', 'catalog.filter.source'],
  npsType: ['npsTypes', 'catalog.filter.allTypes', 'catalog.filter.npsType'],
  genre: ['genres', 'catalog.filter.allGenres', 'catalog.filter.genre'],
};

const SORTS = ['date-desc', 'date-asc', 'title-asc', 'title-desc', 'rating-desc', 'size-desc', 'size-asc'];

function facetOptionsHtml(key) {
  const cv = state.catalogView;
  const [facetKey, allKey] = FACETS[key];
  const items = cv.facets?.[facetKey] || [];
  const current = String(cv[key] || '').toLowerCase();
  const opts = items.map((it) => `<option value="${esc(it.value)}" ${String(it.value).toLowerCase() === current ? 'selected' : ''}>${esc(it.label || it.value)} (${esc(formatNumber(it.count || 0))})</option>`).join('');
  return `<option value="">${esc(t(allKey))}</option>${opts}`;
}

function facetSelectHtml(key) {
  const [, allKey, ariaKey] = FACETS[key];
  return `<select class="select" data-filter="${key}" id="filter-${key}" aria-label="${esc(t(ariaKey))}">${facetOptionsHtml(key)}</select>`;
}

export function padGlyph(ps, xb) {
  return `<span class="pad-glyph"><span class="gp-ps">${esc(ps)}</span><span class="gp-xb">${esc(xb)}</span></span>`;
}

export function catalogCategoryItems() {
  const list = state.catalogView.facets?.categories?.length
    ? state.catalogView.facets.categories
    : (state.catalog.indexByCategory || []);
  const order = ['ps5', 'ps4', 'ps3', 'psv', 'psp', 'psx', 'psm', 'homebrew'];
  return list
    .filter((it) => it && it.value)
    .slice()
    .sort((a, b) => {
      const ia = order.indexOf(String(a.value).toLowerCase());
      const ib = order.indexOf(String(b.value).toLowerCase());
      if (ia !== -1 || ib !== -1) return (ia === -1 ? 99 : ia) - (ib === -1 ? 99 : ib);
      return String(a.label || a.value).localeCompare(String(b.label || b.value));
    });
}

export function catalogCategoryValues() {
  return catalogCategoryItems().map((c) => c.value);
}

export function consoleLabelFor(value) {
  const key = String(value || '').toLowerCase();
  const it = catalogCategoryItems().find((c) => String(c.value).toLowerCase() === key);
  return it?.label || value || '';
}

function subCatalogsFor(category) {
  const key = String(category || '').toLowerCase();
  return state.subCatalogs && state.subCatalogs.key === key ? state.subCatalogs.items : null;
}

function activeFilterKeys() {
  const cv = state.catalogView;
  const out = [];
  if (cv.source) out.push('source');
  if (cv.npsType) out.push('npsType');
  if (cv.genre) out.push('genre');
  if (cv.favoritesOnly) out.push('favoritesOnly');
  if ((cv.sort || 'date-desc') !== 'date-desc') out.push('sort');
  return out;
}

function facetLabelFor(key, value) {
  if (!value) return '';
  if (key === 'category') {
    const list = state.catalogView.facets?.categories || state.catalog.indexByCategory || [];
    const it = list.find((f) => String(f.value).toLowerCase() === String(value).toLowerCase());
    return it?.label || value;
  }
  if (key === 'sort') return t(`catalog.sort.${value}`);
  const [facetKey] = FACETS[key] || [];
  const list = facetKey ? (state.catalogView.facets?.[facetKey] || []) : [];
  const it = list.find((f) => String(f.value).toLowerCase() === String(value).toLowerCase());
  return it?.label || value;
}

function activeFilterChipsHtml() {
  const cv = state.catalogView;
  const keys = activeFilterKeys();
  if (!keys.length) return '';
  const chips = keys.map((key) => {
    let text;
    if (key === 'favoritesOnly') text = t('catalog.favoritesFilter');
    else if (key === 'sort') text = `${t('catalog.filter.sort')} : ${facetLabelFor(key, cv.sort)}`;
    else text = `${t(`catalog.filter.${key}`)} : ${facetLabelFor(key, cv[key])}`;
    return `<button class="filter-chip" type="button" data-action="clear-filter" data-filter-key="${esc(key)}" title="${esc(t('catalog.removeFilter'))}" aria-label="${esc(t('catalog.removeFilter'))} : ${esc(text)}"><span>${esc(text)}</span>${icon('X')}</button>`;
  }).join('');
  return `<span class="active-filters-label">${icon('SlidersHorizontal')} ${esc(t('catalog.filters'))}</span>${chips}<button class="filter-chip filter-chip-clear" type="button" data-action="reset-filters">${icon('RotateCcw')} ${esc(t('catalog.resetFilters'))}</button>`;
}

// Tabs de la barre de catégories : sous-catalogues (sources) quand une console est
// choisie, plateformes sinon. Aucune plateforme concurrente n'apparaît dans le
// catalogue d'une console.
function categoryTabsData() {
  const cv = state.catalogView;
  if (cv.category) {
    const catKey = String(cv.category).toLowerCase();
    const cat = catalogCategoryItems().find((c) => String(c.value).toLowerCase() === catKey);
    const total = Number(cat?.count) || 0;
    const subs = subCatalogsFor(cv.category) || [];
    return [
      { kind: 'source', value: '', label: t('catalog.subAll'), count: total, pf: platformClass(cv.category) },
      ...subs.map((s) => ({ kind: 'source', value: s.value, label: s.label || s.value, count: s.count || 0 })),
    ];
  }
  const cats = catalogCategoryItems();
  const total = cats.reduce((sum, c) => sum + (Number(c.count) || 0), 0);
  return [
    { kind: 'category', value: '', label: t('catalog.all'), count: total },
    ...cats.map((c) => ({ kind: 'category', value: c.value, label: c.label || c.value, count: c.count || 0, pf: platformClass(c.value) })),
  ];
}

export function catalogTabValues() {
  return categoryTabsData().map((x) => x.value || '');
}

function tabsSignature(tabs) {
  return tabs.map((x) => `${x.kind}:${x.value}:${x.label}:${x.count}`).join('|');
}

function categoryTabsHtml() {
  const cv = state.catalogView;
  const isConsole = !!cv.category;
  const current = String((isConsole ? cv.source : cv.category) || '').toLowerCase();
  const tabs = categoryTabsData();
  return tabs.map((it) => {
    const active = String(it.value || '').toLowerCase() === current;
    const isRoot = it.value === '';
    const dot = !isConsole && it.value ? `<span class="cat-dot pf-${it.pf}"></span>` : '';
    const iconHtml = isConsole && isRoot ? icon('LayoutGrid') : (isConsole ? icon('Boxes') : '');
    return `<button class="cat-tab ${active ? 'is-active' : ''}" type="button" role="tab" aria-selected="${active}" data-action="${isConsole ? 'catalog-source' : 'catalog-category'}" data-value="${esc(it.value || '')}">${dot}${iconHtml}<span class="cat-tab-label">${esc(it.label)}</span><span class="cat-tab-count">${esc(formatNumber(it.count || 0))}</span></button>`;
  }).join('');
}

function scrollTabIntoView(btn) {
  try {
    const host = btn.parentElement;
    if (!host) return;
    const target = btn.offsetLeft - host.clientWidth / 2 + btn.clientWidth / 2;
    host.scrollTo({ left: Math.max(0, target), behavior: prefersReducedMotion() ? 'auto' : 'smooth' });
  } catch { /* rien */ }
}

export function refreshCategoryBar() {
  const host = $('#catalog-tabs');
  if (!host) return;
  const tabs = categoryTabsData();
  const sig = tabsSignature(tabs);
  if (host.dataset.sig !== sig) {
    host.dataset.sig = sig;
    host.innerHTML = categoryTabsHtml();
    refreshIcons(host);
  }
  const cv = state.catalogView;
  const isConsole = !!cv.category;
  const key = isConsole ? 'value' : 'value';
  const current = String((isConsole ? cv.source : cv.category) || '').toLowerCase();
  let activeBtn = null;
  for (const btn of host.querySelectorAll('.cat-tab')) {
    const active = String(btn.dataset[key] || '').toLowerCase() === current;
    btn.classList.toggle('is-active', active);
    btn.setAttribute('aria-selected', String(active));
    if (active) activeBtn = btn;
  }
  if (activeBtn) scrollTabIntoView(activeBtn);
}

export function refreshCatalogActiveFilters() {
  const host = $('#catalog-active-filters');
  if (host) {
    const html = activeFilterChipsHtml();
    if (host.dataset.html !== html) {
      host.dataset.html = html;
      host.innerHTML = html;
      host.classList.toggle('hidden', !html);
      refreshIcons(host);
    }
  }
  const btn = $('#catalog-filters-open');
  if (btn) {
    const count = activeFilterKeys().length;
    btn.classList.toggle('has-active', count > 0);
    const badge = btn.querySelector('.tool-badge');
    if (badge) {
      badge.textContent = String(count);
      badge.classList.toggle('hidden', count === 0);
    }
  }
  const view = $('#catalog-view-toggle');
  if (view) {
    const layout = state.catalogView.layout || 'grid';
    const labels = { grid: t('catalog.viewGrid'), rail: t('catalog.viewRail'), list: t('catalog.viewList') };
    const icons = { grid: 'LayoutGrid', rail: 'GalleryHorizontalEnd', list: 'List' };
    view.title = t('catalog.toggleView');
    view.setAttribute('aria-label', t('catalog.toggleView'));
    view.innerHTML = `${icon(icons[layout] || 'LayoutGrid')}<span class="tool-label">${esc(labels[layout] || labels.grid)}</span>${padGlyph('□', 'X')}`;
    refreshIcons(view);
  }
}

function catalogHintsHtml() {
  return `<div class="catalog-hints" role="toolbar" aria-label="${esc(t('catalog.hintsLabel'))}">
    <span class="hint-item">${padGlyph('✕', 'A')}<span>${esc(t('catalog.hintOpen'))}</span></span>
    <button class="hint-item hint-btn" type="button" data-action="open-filters">${padGlyph('△', 'Y')}<span>${esc(t('catalog.hintFilters'))}</span></button>
    <button class="hint-item hint-btn" type="button" data-action="toggle-catalog-view">${padGlyph('□', 'X')}<span>${esc(t('catalog.hintView'))}</span></button>
    <button class="hint-item hint-btn" type="button" data-action="toggle-sidebar">${padGlyph('OPTIONS', 'START')}<span>${esc(t('catalog.hintMenu'))}</span></button>
    <button class="hint-item hint-btn" type="button" data-action="nav" data-view="dashboard">${padGlyph('○', 'B')}<span>${esc(t('catalog.hintBack'))}</span></button>
  </div>`;
}

export function filterModalHtml() {
  const cv = state.catalogView;
  const sortOpts = SORTS.map((s) => `<option value="${s}" ${cv.sort === s ? 'selected' : ''}>${esc(t(`catalog.sort.${s}`))}</option>`).join('');
  return `<div class="modal-backdrop filter-backdrop">
    <div class="modal-card filter-modal" role="dialog" aria-modal="true" aria-label="${esc(t('catalog.filtersTitle'))}">
      <div class="filter-modal-head">
        <div><p class="eyebrow">${esc(t('catalog.eyebrow'))}</p><h2>${esc(t('catalog.filtersTitle'))}</h2></div>
        <button class="icon-btn" type="button" data-action="close-filters" data-modal-cancel aria-label="${esc(t('common.close'))}" title="${esc(t('common.close'))}">${icon('X')}</button>
      </div>
      <div class="filter-grid">
        <label class="filter-field"><span>${esc(t('catalog.filter.category'))}</span>${facetSelectHtml('category')}</label>
        <label class="filter-field"><span>${esc(t('catalog.filter.source'))}</span>${facetSelectHtml('source')}</label>
        <label class="filter-field"><span>${esc(t('catalog.filter.npsType'))}</span>${facetSelectHtml('npsType')}</label>
        <label class="filter-field"><span>${esc(t('catalog.filter.genre'))}</span>${facetSelectHtml('genre')}</label>
        <label class="filter-field filter-field-wide"><span>${esc(t('catalog.filter.sort'))}</span><select class="select" data-filter="sort" id="filter-sort" aria-label="${esc(t('catalog.filter.sort'))}">${sortOpts}</select></label>
        <div class="filter-field-wide">
          <button class="chip-btn ${cv.favoritesOnly ? 'is-active' : ''}" type="button" data-action="toggle-fav-filter" aria-pressed="${cv.favoritesOnly}">${icon('Heart')} <span>${esc(t('catalog.favoritesFilter'))}</span></button>
        </div>
      </div>
      <div class="filter-modal-foot">
        <button class="btn btn-ghost" type="button" data-action="reset-filters">${icon('RotateCcw')} ${esc(t('catalog.resetFilters'))}</button>
        <button class="btn btn-primary" type="button" data-action="close-filters">${padGlyph('○', 'B')} ${esc(t('common.close'))}</button>
      </div>
    </div>
  </div>`;
}

export function catalogResultsHtml() {
  const cv = state.catalogView;
  if (cv.loading && !cv.items.length) {
    return `<div class="loading-state">${icon('LoaderCircle', 'spin')} <span>${esc(t('catalog.loading'))}</span></div>`;
  }
  if (cv.error && !cv.items.length) {
    return `<section class="panel error-panel">${icon('CircleAlert')}<div><h2>${esc(t('common.error'))}</h2><p>${esc(cv.error)}</p></div><button class="btn btn-primary" type="button" data-action="catalog-retry">${icon('RefreshCw')} ${esc(t('common.retry'))}</button></section>`;
  }
  if (!cv.items.length) {
    return emptyState('Search', t('catalog.emptyTitle'), t('catalog.emptyText'), `<button class="btn btn-primary" type="button" data-action="reset-filters">${icon('RotateCcw')} ${esc(t('catalog.resetFilters'))}</button>`);
  }
  const startNew = cv.items.length - (cv.lastBatch || 0);
  const newOnly = cv.lastBatch > 0 && cv.lastBatch < cv.items.length;
  const cards = cv.items.map((item, idx) => cardHtml(item, { isNew: newOnly && idx >= startNew })).join('');
  const g = gridAttrs();
  return `<div class="results-head">
      <span class="results-count">${icon('ListFilter')} ${esc(t('catalog.count', { count: formatNumber(cv.total) }))}</span>
      <span class="results-mode muted small">${esc(state.catalog.mode === 'full' ? t('dashboard.modeFull') : t('dashboard.modeLight'))}</span>
    </div>
    <div class="${g.cls}" id="catalog-grid" style="${g.style}">${cards}</div>
    ${cv.items.length < cv.total ? `<div class="load-more-wrap"><button class="btn btn-ghost" type="button" data-action="load-more" ${cv.loadingMore ? 'disabled' : ''}>${icon(cv.loadingMore ? 'LoaderCircle' : 'ChevronDown', cv.loadingMore ? 'spin' : '')} ${esc(t('catalog.loadMore'))}</button><span class="muted small">${esc(formatNumber(cv.items.length))} / ${esc(formatNumber(cv.total))}</span></div>` : ''}`;
}

export function renderCatalogViewHtml() {
  const c = state.catalog;
  const cv = state.catalogView;
  const busy = state.catalogBusy ? 'disabled' : '';
  const isConsole = !!cv.category;
  const pf = isConsole ? platformClass(cv.category) : 'all';
  const cLabel = isConsole ? consoleLabelFor(cv.category) : '';
  const loadBtn = c.mode === 'full'
    ? `<button class="btn btn-ghost btn-sm" type="button" data-action="load-light" ${busy}>${icon('Layers')} ${esc(t('catalog.loadLight'))}</button>`
    : `<button class="btn btn-primary btn-sm" type="button" data-action="load-full" ${busy} title="${esc(t('catalog.loadFullHint'))}">${icon('DownloadCloud')} ${esc(t('catalog.loadFull'))}</button>`;
  const chips = activeFilterChipsHtml();
  return `<div class="catalog-page" data-pf="${esc(pf)}">
    <header class="cat-head">
      <div class="cat-head-row">
        <button class="icon-btn cat-back" type="button" data-action="nav" data-view="dashboard" title="${esc(t('catalog.hintBack'))}" aria-label="${esc(t('catalog.hintBack'))}">${icon('ArrowLeft')}</button>
        <div class="cat-title">
          <p class="eyebrow">${esc(t('catalog.eyebrow'))}</p>
          <h1>${isConsole ? `<span class="cat-dot pf-${esc(pf)}"></span>${esc(cLabel)}` : esc(t('catalog.title'))}</h1>
        </div>
        <div class="cat-tools">
          <div class="search-box">${icon('Search')}<input id="catalog-search" type="search" placeholder="${esc(t('catalog.searchPlaceholder'))}" value="${esc(cv.search)}" autocomplete="off" spellcheck="false" aria-label="${esc(t('catalog.searchPlaceholder'))}"></div>
          <button class="tool-btn ${activeFilterKeys().length ? 'has-active' : ''}" id="catalog-filters-open" type="button" data-action="open-filters" title="${esc(t('catalog.filters'))}">${icon('SlidersHorizontal')}<span class="tool-label">${esc(t('catalog.filters'))}</span><span class="tool-badge ${activeFilterKeys().length ? '' : 'hidden'}">${activeFilterKeys().length}</span>${padGlyph('△', 'Y')}</button>
          <button class="tool-btn" id="catalog-view-toggle" type="button" data-action="toggle-catalog-view" title="${esc(t('catalog.toggleView'))}" aria-label="${esc(t('catalog.toggleView'))}">${icon({ grid: 'LayoutGrid', rail: 'GalleryHorizontalEnd', list: 'List' }[cv.layout] || 'LayoutGrid')}<span class="tool-label">${esc({ grid: t('catalog.viewGrid'), rail: t('catalog.viewRail'), list: t('catalog.viewList') }[cv.layout] || t('catalog.viewGrid'))}</span>${padGlyph('□', 'X')}</button>
          ${loadBtn}
        </div>
      </div>
      <div class="cat-switcher">
        <button class="bumper-btn" type="button" data-action="catalog-category-step" data-dir="-1" title="${esc(t('catalog.categoryPrev'))}" aria-label="${esc(t('catalog.categoryPrev'))}">${padGlyph('L1', 'LB')}</button>
        <div class="cat-tabs" id="catalog-tabs" role="tablist" aria-label="${esc(isConsole ? t('catalog.subCatalogs') : t('catalog.filter.category'))}">${categoryTabsHtml()}</div>
        <button class="bumper-btn" type="button" data-action="catalog-category-step" data-dir="1" title="${esc(t('catalog.categoryNext'))}" aria-label="${esc(t('catalog.categoryNext'))}">${padGlyph('R1', 'RB')}</button>
      </div>
    </header>
    <div class="active-filters ${chips ? '' : 'hidden'}" id="catalog-active-filters" data-html="${esc(chips)}">${chips}</div>
    <div id="catalog-results" class="cat-results">${catalogResultsHtml()}</div>
    ${state.uiPrefs.showHints ? catalogHintsHtml() : ''}
  </div>`;
}

export function refreshCatalogFacetOptions() {
  for (const key of Object.keys(FACETS)) {
    const select = document.getElementById(`filter-${key}`);
    if (!select || document.activeElement === select) continue;
    const cv = state.catalogView;
    const [facetKey] = FACETS[key];
    const items = cv.facets?.[facetKey] || [];
    const html = facetOptionsHtml(key);
    if (select.dataset.facetHtml !== html) {
      select.dataset.facetHtml = html;
      select.innerHTML = html;
    }
    const current = cv[key] || '';
    if (current && items.length && !items.some((it) => String(it.value).toLowerCase() === current.toLowerCase())) {
      const opt = document.createElement('option');
      opt.value = current;
      opt.textContent = current;
      opt.selected = true;
      select.appendChild(opt);
    }
  }
  const favBtn = $('[data-action="toggle-fav-filter"]');
  if (favBtn) {
    favBtn.classList.toggle('is-active', state.catalogView.favoritesOnly);
    favBtn.setAttribute('aria-pressed', String(state.catalogView.favoritesOnly));
  }
}

// ---------------------------------------------------------------- favoris

export function favoritesResultsHtml() {
  const fv = state.favoritesView;
  if (fv.loading) return `<div class="loading-state">${icon('LoaderCircle', 'spin')} <span>${esc(t('common.loading'))}</span></div>`;
  if (!fv.items.length) {
    return emptyState('Heart', t('favorites.emptyTitle'), t('favorites.emptyText'), `<button class="btn btn-primary" type="button" data-action="nav" data-view="dashboard">${icon('Home')} ${esc(t('nav.dashboard'))}</button>`);
  }
  const g = gridAttrs();
  return `<div class="results-head"><span class="results-count">${icon('Heart')} ${esc(t('favorites.count', { count: formatNumber(fv.total) }))}</span></div>
  <div class="${g.cls}" id="fav-grid" style="${g.style}">${fv.items.map((item) => cardHtml(item)).join('')}</div>`;
}

export function renderFavoritesViewHtml() {
  const fv = state.favoritesView;
  return `<div class="page fit-page">
    <header class="fit-head">
      <button class="icon-btn cat-back" type="button" data-action="nav" data-view="dashboard" title="${esc(t('catalog.hintBack'))}" aria-label="${esc(t('catalog.hintBack'))}">${icon('ArrowLeft')}</button>
      <div class="fit-title"><p class="eyebrow">${esc(t('favorites.eyebrow'))}</p><h1>${esc(t('favorites.title'))}</h1></div>
      <div class="search-box fit-search">${icon('Search')}<input id="favorites-search" type="search" placeholder="${esc(t('favorites.searchPlaceholder'))}" value="${esc(fv.search)}" autocomplete="off" spellcheck="false" aria-label="${esc(t('favorites.searchPlaceholder'))}"></div>
    </header>
    <div id="fav-results" class="cat-results">${favoritesResultsHtml()}</div>
  </div>`;
}

// Réexport pour compatibilité (pageHead utilisé par views-b).
export { pageHead };
