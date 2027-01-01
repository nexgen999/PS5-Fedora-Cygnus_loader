// Rendu HTML : tableau de bord, catalogue, favoris.

import {
  state, $, t, icon, esc, formatNumber, formatBytes, formatSpeed, formatDate, yearOf,
  platformClass, platformBadge, kindLabel, cardHtml, favBtnHtml, emptyState, pageHead,
  fallbackCover, fallbackBanner, chooseCover, chooseBanner, updateCount, completedStats,
  progressPct, statusLabel, plainText,
} from './state.js';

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
  const featured = state.featured || [];
  if (!featured.length) return heroEmpty();
  const idx = Math.min(state.featuredIndex, featured.length - 1);
  const e = featured[idx];
  const desc = plainText(e.description);
  const descShort = desc.length > 260 ? `${desc.slice(0, 260).trimEnd()}…` : desc;
  const meta = [
    e.metacritic ? `<span class="meta-item">${icon('Gauge')} Metacritic ${esc(String(e.metacritic))}</span>` : '',
    e.rating ? `<span class="meta-item">${icon('Star')} ${Number(e.rating).toFixed(2)}/5</span>` : '',
    yearOf(e.releaseDate) ? `<span class="meta-item">${icon('Calendar')} ${esc(yearOf(e.releaseDate))}</span>` : '',
    e.size ? `<span class="meta-item">${icon('HardDrive')} ${esc(e.size)}</span>` : '',
    `<span class="meta-item">${icon('Database')} ${esc(e.catalogSourceName || e.catalogSource || '')}</span>`,
  ].filter(Boolean).join('');
  return `<section class="hero" data-entry-id="${esc(e.id)}">
    <div class="hero-bg"><img data-src="${esc(chooseBanner(e))}" data-fallback="${fallbackBanner}" alt="" draggable="false"></div>
    <div class="hero-shade"></div>
    <div class="hero-content">
      <div class="hero-cover"><img data-src="${esc(chooseCover(e))}" data-fallback="${fallbackCover}" alt="" draggable="false"></div>
      <div class="hero-text">
        <span class="hero-tag">${icon('Sparkles')} ${esc(t('dashboard.heroTag'))}</span>
        <h2 class="hero-title">${esc(e.title)}</h2>
        <div class="hero-badges">${platformBadge(e.category)}${e.hasUpdates ? `<span class="badge badge-update">${icon('Sparkles')} ${esc(t('catalog.badgeUpdateAvailable'))}</span>` : ''}</div>
        <div class="hero-meta">${meta}</div>
        ${descShort ? `<p class="hero-desc">${esc(descShort)}</p>` : ''}
        <div class="hero-actions">
          <button class="btn btn-primary btn-lg" type="button" data-action="hero-open" data-id="${esc(e.id)}" data-autofocus>${icon('Play')} ${esc(t('dashboard.viewGame'))}</button>
          <button class="btn btn-glass btn-lg" type="button" data-action="hero-download" data-id="${esc(e.id)}">${icon('Download')} ${esc(t('dashboard.downloadNow'))}</button>
          ${favBtnHtml(e.id, { labeled: true })}
        </div>
      </div>
    </div>
    <div class="hero-dots">${featured.map((_, i) => `<button class="hero-dot ${i === idx ? 'is-active' : ''}" type="button" data-action="hero-dot" data-index="${i}" aria-label="${i + 1} / ${featured.length}"></button>`).join('')}</div>
  </section>`;
}

export function dashActiveHtml() {
  const items = state.downloads.items || [];
  const order = { running: 0, paused: 1, queued: 2 };
  const active = items.filter((i) => i.status in order).sort((a, b) => order[a.status] - order[b.status]).slice(0, 4);
  if (!active.length) {
    return `<div class="mini-empty">${icon('Inbox')} <span>${esc(t('dashboard.activeEmpty'))}</span></div>`;
  }
  return `<div class="dash-dl-list">${active.map((item) => {
    const pct = progressPct(item);
    const running = item.status === 'running';
    const eta = item.etaSecs != null ? t('downloads.eta', { time: formatTime(item.etaSecs) }) : t('downloads.etaCalculating');
    return `<div class="dash-dl" data-dash-id="${esc(item.id)}">
      <div class="dash-dl-head"><span class="dash-dl-name" title="${esc(item.name)}">${esc(item.name)}</span><span class="status-chip st-${esc(item.status)}">${esc(statusLabel(item.status))}</span></div>
      <div class="progress"><span class="progress-bar" style="width:${pct.toFixed(1)}%"></span></div>
      <div class="dash-dl-meta">${esc(formatBytes(item.received))} / ${item.total > 0 ? esc(formatBytes(item.total)) : '—'}${running ? ` · <span class="dl-speed">${icon('Zap')} ${esc(formatSpeed(item.speedBps))}</span> · ${esc(eta)}` : ''}</div>
    </div>`;
  }).join('')}</div>`;
}

function formatTime(seconds) {
  const s = Math.max(0, Math.round(Number(seconds) || 0));
  if (s >= 3600) return `${Math.floor(s / 3600)} h ${Math.round((s % 3600) / 60)} min`;
  if (s >= 60) return `${Math.floor(s / 60)} min ${s % 60} s`;
  return `${s} s`;
}

function distPanel(title, items, kind) {
  let list = Array.isArray(items) ? [...items] : [];
  if (kind === 'source') list = list.sort((a, b) => b.count - a.count).slice(0, 7);
  const max = Math.max(1, ...list.map((i) => i.count || 0));
  const rows = list.length
    ? list.map((it) => {
        const pct = Math.max(3, Math.round(((it.count || 0) / max) * 100));
        const lead = kind === 'platform'
          ? `<span class="dist-dot pf-${platformClass(it.value)}"></span>`
          : '';
        return `<div class="dist-row">${lead}<span class="dist-label" title="${esc(it.label || it.value || '')}">${esc(it.label || it.value || '')}</span><span class="dist-count">${esc(formatNumber(it.count || 0))}</span><span class="dist-bar"><span style="width:${pct}%" class="${kind === 'platform' ? `pf-bg-${platformClass(it.value)}` : 'src-bg'}"></span></span></div>`;
      }).join('')
    : `<div class="mini-empty">${icon('Layers')} <span>${esc(t('common.loading'))}</span></div>`;
  return `<section class="panel dist-panel"><div class="panel-head"><h2>${esc(title)}</h2></div><div class="dist-list">${rows}</div></section>`;
}

function catalogStatusPanelHtml() {
  const c = state.catalog;
  const modeLabel = c.mode === 'full' ? t('dashboard.modeFull') : t('dashboard.modeLight');
  const busy = state.catalogBusy ? 'disabled' : '';
  return `<section class="panel catalog-panel">
    <div class="panel-head"><h2>${esc(t('dashboard.catalogTitle'))}</h2><span class="status-dot ${c.offline ? 'off' : 'on'}" title="${esc(c.offline ? t('topbar.catalogOffline') : t('topbar.catalogReady', { date: formatDate(c.generatedAt) }))}"></span></div>
    <dl class="fact-list">
      <div><dt>${esc(t('dashboard.catalogGenerated'))}</dt><dd>${esc(formatDate(c.generatedAt, true))}</dd></div>
      <div><dt>${esc(t('dashboard.catalogMode'))}</dt><dd>${esc(modeLabel)}</dd></div>
      <div><dt>${esc(t('dashboard.catalogEntries'))}</dt><dd>${esc(formatNumber(c.entryCount || 0))}</dd></div>
      <div><dt>${esc(t('dashboard.catalogFiles'))}</dt><dd>${esc(String(c.filesLoaded || 0))} / ${esc(String(c.filesTotal || 0))}</dd></div>
    </dl>
    ${c.updateAvailable ? `<p class="hint-line">${icon('Sparkles')} ${esc(t('dashboard.checkFound', { count: updateCount() }))}</p>` : ''}
    <div class="button-row">
      ${c.updateAvailable
        ? `<button class="btn btn-primary btn-sm" type="button" data-action="update-now" ${busy}>${icon('RefreshCw')} ${esc(t('dashboard.updateNow'))}</button>`
        : `<button class="btn btn-ghost btn-sm" type="button" data-action="check-update" ${busy}>${icon('RefreshCw')} ${esc(t('dashboard.checkNow'))}</button>`}
      ${c.mode === 'full'
        ? `<button class="btn btn-ghost btn-sm" type="button" data-action="load-light" ${busy}>${icon('Layers')} ${esc(t('dashboard.loadLight'))}</button>`
        : `<button class="btn btn-ghost btn-sm" type="button" data-action="load-full" ${busy}>${icon('Layers')} ${esc(t('dashboard.loadFull'))}</button>`}
    </div>
    <p class="muted small auto-update-note">${icon('Clock')} ${esc(state.settings?.autoUpdateCatalog ? t('dashboard.autoUpdateOn') : t('dashboard.autoUpdateOff'))}</p>
  </section>`;
}

function statCard(iconName, label, value, sub, idValue = '', idSub = '') {
  return `<article class="stat-card">
    <div class="stat-top"><span class="stat-icon">${icon(iconName)}</span><span class="stat-label">${esc(label)}</span></div>
    <strong class="stat-value" ${idValue ? `id="${idValue}"` : ''}>${esc(value)}</strong>
    <span class="stat-sub" ${idSub ? `id="${idSub}"` : ''}>${sub}</span>
  </article>`;
}

export function renderDashboardHtml() {
  const c = state.catalog;
  const sys = state.system || {};
  const ev = state.downloads;
  const done = completedStats();
  const loaded = c.entryCount || 0;
  const entriesSub = c.mode === 'full' && c.totalEntries
    ? esc(t('dashboard.statsEntriesSub', { loaded: formatNumber(loaded), total: formatNumber(c.totalEntries) }))
    : esc(t('dashboard.statsEntriesSubLight', { loaded: formatNumber(loaded) }));
  const speedSub = ev.activeCount > 0
    ? t('dashboard.statsSpeedActive', { count: ev.activeCount, queued: ev.queuedCount || 0 })
    : t('dashboard.statsSpeedIdle');
  const free = Number(sys.diskFreeBytes) || 0;
  const total = Number(sys.diskTotalBytes) || 0;
  const freePct = total > 0 ? Math.round((free / total) * 100) : 0;
  return `${pageHead(t('dashboard.eyebrow'), t('dashboard.title'))}
  <div id="dash-hero">${heroHtml()}</div>
  <div class="stats-grid">
    ${statCard('Database', t('dashboard.statsEntries'), formatNumber(loaded), entriesSub)}
    ${statCard('Zap', t('dashboard.statsSpeed'), formatSpeed(ev.aggregateSpeedBps || 0), esc(speedSub), 'stat-speed', 'stat-speed-sub')}
    ${statCard('HardDrive', t('dashboard.statsDisk'), formatBytes(free), `${esc(t('dashboard.statsDiskSub', { total: formatBytes(total) }))}${total > 0 ? `<span class="meter"><span style="width:${freePct}%"></span></span>` : ''}`)}
    ${statCard('Image', t('dashboard.statsCache'), formatBytes(sys.cacheBytes || 0), esc(t('dashboard.statsCacheSub', { count: formatNumber(sys.cacheFiles || 0) })))}
    ${statCard('CloudDownload', t('dashboard.statsDownloaded'), formatBytes(done.bytes), esc(t('dashboard.statsDownloadedSub', { count: formatNumber(done.count) })), 'stat-downloaded', 'stat-downloaded-sub')}
  </div>
  <div class="dash-columns">
    <div class="dash-col-main">
      <section class="panel chart-panel">
        <div class="panel-head"><h2>${esc(t('dashboard.speedTitle'))}</h2><span class="live-badge"><i></i>${esc(t('dashboard.speedLive'))}</span></div>
        <div class="chart-wrap" id="chart-wrap"><canvas id="speed-chart" aria-label="${esc(t('dashboard.speedTitle'))}"></canvas><div class="chart-empty">${esc(t('dashboard.speedEmpty'))}</div></div>
      </section>
      <section class="panel">
        <div class="panel-head"><h2>${esc(t('dashboard.activeTitle'))}</h2><button class="btn btn-ghost btn-sm" type="button" data-action="nav" data-view="downloads">${esc(t('dashboard.seeAll'))} ${icon('ArrowUpRight')}</button></div>
        <div id="dash-active-list">${dashActiveHtml()}</div>
      </section>
    </div>
    <div class="dash-col-side">
      ${distPanel(t('dashboard.platformsTitle'), c.indexByCategory, 'platform')}
      ${distPanel(t('dashboard.sourcesTitle'), c.indexBySource, 'source')}
      ${catalogStatusPanelHtml()}
    </div>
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
  return `<div class="results-head">
      <span class="results-count">${icon('ListFilter')} ${esc(t('catalog.count', { count: formatNumber(cv.total) }))}</span>
      <span class="results-mode muted small">${esc(state.catalog.mode === 'full' ? t('dashboard.modeFull') : t('dashboard.modeLight'))}</span>
    </div>
    <div class="card-grid" id="catalog-grid">${cards}</div>
    ${cv.items.length < cv.total ? `<div class="load-more-wrap"><button class="btn btn-ghost btn-lg" type="button" data-action="load-more" ${cv.loadingMore ? 'disabled' : ''}>${icon(cv.loadingMore ? 'LoaderCircle' : 'ChevronDown', cv.loadingMore ? 'spin' : '')} ${esc(t('catalog.loadMore'))}</button><span class="muted small">${esc(formatNumber(cv.items.length))} / ${esc(formatNumber(cv.total))}</span></div>` : ''}`;
}

export function renderCatalogViewHtml() {
  const cv = state.catalogView;
  const c = state.catalog;
  const busy = state.catalogBusy ? 'disabled' : '';
  const actions = c.mode === 'full'
    ? `<button class="btn btn-ghost" type="button" data-action="load-light" ${busy}>${icon('Layers')} ${esc(t('catalog.loadLight'))}</button>`
    : `<div class="load-full-wrap"><button class="btn btn-primary" type="button" data-action="load-full" ${busy}>${icon('DownloadCloud')} ${esc(t('catalog.loadFull'))}</button><span class="field-hint">${esc(t('catalog.loadFullHint'))}</span></div>`;
  const sortOpts = SORTS.map((s) => `<option value="${s}" ${cv.sort === s ? 'selected' : ''}>${esc(t(`catalog.sort.${s}`))}</option>`).join('');
  return `${pageHead(t('catalog.eyebrow'), t('catalog.title'), t('catalog.subtitle'), actions)}
  <div class="catalog-toolbar panel">
    <div class="search-box">${icon('Search')}<input id="catalog-search" type="search" placeholder="${esc(t('catalog.searchPlaceholder'))}" value="${esc(cv.search)}" autocomplete="off" spellcheck="false" aria-label="${esc(t('catalog.searchPlaceholder'))}"></div>
    <div class="filters-row">
      ${facetSelectHtml('category')}
      ${facetSelectHtml('source')}
      ${facetSelectHtml('npsType')}
      ${facetSelectHtml('genre')}
      <select class="select" data-filter="sort" id="filter-sort" aria-label="${esc(t('catalog.filter.sort'))}">${sortOpts}</select>
      <button class="chip-btn ${cv.favoritesOnly ? 'is-active' : ''}" type="button" data-action="toggle-fav-filter" aria-pressed="${cv.favoritesOnly}">${icon('Heart')} <span>${esc(t('catalog.favoritesFilter'))}</span></button>
    </div>
  </div>
  <div id="catalog-results">${catalogResultsHtml()}</div>`;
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
  const view = $('#view');
  if (fv.loading) return `<div class="loading-state">${icon('LoaderCircle', 'spin')} <span>${esc(t('common.loading'))}</span></div>`;
  if (!fv.items.length) {
    return emptyState('Heart', t('favorites.emptyTitle'), t('favorites.emptyText'), `<button class="btn btn-primary" type="button" data-action="nav" data-view="catalog">${icon('Library')} ${esc(t('nav.catalog'))}</button>`);
  }
  return `<div class="results-head"><span class="results-count">${icon('Heart')} ${esc(t('favorites.count', { count: formatNumber(fv.total) }))}</span></div>
  <div class="card-grid" id="fav-grid">${fv.items.map((item) => cardHtml(item)).join('')}</div>`;
}

export function renderFavoritesViewHtml() {
  const fv = state.favoritesView;
  return `${pageHead(t('favorites.eyebrow'), t('favorites.title'), t('favorites.subtitle'))}
  <div class="catalog-toolbar panel">
    <div class="search-box">${icon('Search')}<input id="favorites-search" type="search" placeholder="${esc(t('favorites.searchPlaceholder'))}" value="${esc(fv.search)}" autocomplete="off" spellcheck="false" aria-label="${esc(t('favorites.searchPlaceholder'))}"></div>
  </div>
  <div id="fav-results">${favoritesResultsHtml()}</div>`;
}
