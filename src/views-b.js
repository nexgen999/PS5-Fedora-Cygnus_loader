// Rendu HTML : téléchargements, historique, réglages.

import { LANGUAGES } from './i18n.js';
import { formatDuration, hostLabelFromUrl } from './ui.js';
import {
  state, t, icon, esc, formatNumber, formatBytes, formatSpeed, formatDate, statusLabel,
  progressPct, shortPath, emptyState, updateCount, kindFor,
} from './state.js';

// ---------------------------------------------------------------- téléchargements

export function dlMetaHtml() {
  const s = state.settings || {};
  return `<span class="meta-chip" title="${esc(s.destDir || '')}">${icon('Folder')} ${esc(t('downloads.destDir'))} : <strong>${esc(shortPath(s.destDir))}</strong></span>
    <span class="meta-chip">${icon('Layers')} ${esc(t('downloads.maxConcurrent'))} : <strong>${esc(String(s.maxConcurrent ?? '—'))}</strong></span>
    <span class="meta-chip">${icon('Zap')} ${esc(t('downloads.segmented'))} : <strong>${s.segmented ? 'ON' : 'OFF'}</strong></span>`;
}

function actionBtn(action, id, iconName, label, cls = 'btn btn-ghost btn-sm', extra = '') {
  return `<button class="${cls}" type="button" data-action="${action}" data-id="${esc(id)}" title="${esc(label)}" aria-label="${esc(label)}" ${extra}>${icon(iconName)}<span>${esc(label)}</span></button>`;
}

function iconBtn(action, iconName, label, attrs = '') {
  return `<button class="icon-btn" type="button" data-action="${action}" title="${esc(label)}" aria-label="${esc(label)}" ${attrs}>${icon(iconName)}</button>`;
}

export function dlRowHtml(item) {
  const pct = progressPct(item);
  const st = item.status;
  const iconName = { running: 'Download', queued: 'Clock', paused: 'Pause', completed: 'CircleCheck', failed: 'CircleAlert', cancelled: 'CircleX' }[st] || 'Download';
  const received = item.total > 0 ? `${formatBytes(item.received)} / ${formatBytes(item.total)}` : formatBytes(item.received || 0);
  const running = st === 'running';
  const eta = item.etaSecs != null ? t('downloads.eta', { time: formatDuration(item.etaSecs) }) : t('downloads.etaCalculating');
  let actions = '';
  if (st === 'running' || st === 'queued') {
    actions += actionBtn('dl-pause', item.id, 'Pause', t('downloads.pause'));
    actions += actionBtn('dl-cancel', item.id, 'X', t('downloads.cancel'));
  } else if (st === 'paused') {
    actions += actionBtn('dl-resume', item.id, 'Play', t('downloads.resume'), 'btn btn-primary btn-sm');
    actions += actionBtn('dl-cancel', item.id, 'X', t('downloads.cancel'));
  } else if (st === 'failed' || st === 'cancelled') {
    actions += actionBtn('dl-retry', item.id, 'RotateCw', t('downloads.retry'), 'btn btn-primary btn-sm');
    actions += actionBtn('dl-remove', item.id, 'Trash2', t('downloads.remove'));
  } else if (st === 'completed') {
    actions += actionBtn('open-folder', '', 'FolderOpen', t('downloads.openFolder'), 'btn btn-ghost btn-sm', `data-path="${esc(item.destDir || '')}"`);
    actions += actionBtn('dl-remove', item.id, 'Trash2', t('downloads.remove'));
  }
  actions += iconBtn('open-link', 'ExternalLink', t('downloads.openExternal'), `data-url="${esc(item.url)}"`);
  return `<article class="dl-row status-${esc(st)}" data-dl-id="${esc(item.id)}">
    <div class="dl-status-icon">${icon(iconName)}</div>
    <div class="dl-body">
      <div class="dl-top">
        <div class="dl-title-wrap"><span class="dl-name" title="${esc(item.name)}">${esc(item.name)}</span>${item.title ? `<span class="dl-title">${esc(item.title)}</span>` : ''}</div>
        <span class="status-chip st-${esc(st)}">${esc(statusLabel(st))}</span>
      </div>
      <div class="progress"><span class="progress-bar" data-dl-bar style="width:${pct.toFixed(1)}%"></span></div>
      <div class="dl-stats">
        <span data-dl-received>${esc(received)}${st === 'running' ? '' : ''}</span>
        ${running ? `<span class="dl-speed" data-dl-speed>${icon('Zap')} <span data-dl-speed-v>${esc(formatSpeed(item.speedBps || 0))}</span></span><span data-dl-eta>${esc(eta)}</span>` : ''}
        ${item.segmentCount > 1 ? `<span>${esc(t('downloads.segmentedParts', { count: item.segmentCount }))}</span>` : ''}
        <span class="dl-host" title="${esc(item.url)}">${icon('Server')} ${esc(hostLabelFromUrl(item.url) || item.hostName || '')}</span>
        <span class="dl-pct" data-dl-pct>${item.total > 0 ? `${pct.toFixed(1)} %` : ''}</span>
      </div>
      ${st === 'failed' && item.error ? `<p class="dl-error">${icon('CircleAlert')} ${esc(t('downloads.errorLabel'))} : ${esc(item.error)}</p>` : ''}
    </div>
    <div class="dl-actions">${actions}</div>
  </article>`;
}

export function downloadRowsHtml() {
  const items = state.downloads.items || [];
  if (!items.length) return emptyState('Inbox', t('downloads.emptyTitle'), t('downloads.emptyText'));
  return `<div class="dl-list">${items.map(dlRowHtml).join('')}</div>`;
}

export function renderDownloadsViewHtml() {
  const s = state.settings || {};
  return `<div class="page fit-page">
  <header class="fit-head">
    <button class="icon-btn cat-back" type="button" data-action="nav" data-view="dashboard" title="${esc(t('catalog.hintBack'))}" aria-label="${esc(t('catalog.hintBack'))}">${icon('ArrowLeft')}</button>
    <div class="fit-title"><p class="eyebrow">${esc(t('downloads.eyebrow'))}</p><h1>${esc(t('downloads.title'))}</h1></div>
    <div class="fit-head-actions">
      <button class="btn btn-ghost btn-sm" type="button" data-action="open-folder" data-path="${esc(s.destDir || '')}">${icon('FolderOpen')} <span>${esc(t('downloads.openFolder'))}</span></button>
      <button class="btn btn-ghost btn-sm" type="button" data-action="clear-completed">${icon('Trash2')} <span>${esc(t('downloads.clearCompleted'))}</span></button>
    </div>
  </header>
  <section class="panel add-link-panel">
    <form id="download-form" class="add-form" autocomplete="off">
      <input id="dl-url" class="input grow" type="url" placeholder="${esc(t('downloads.urlPlaceholder'))}" aria-label="${esc(t('downloads.urlPlaceholder'))}" spellcheck="false">
      <input id="dl-name" class="input name-input" type="text" placeholder="${esc(t('downloads.namePlaceholder'))}" aria-label="${esc(t('downloads.namePlaceholder'))}" spellcheck="false">
      <button class="btn btn-primary" type="submit">${icon('Download')} ${esc(t('downloads.add'))}</button>
    </form>
  </section>
  <section class="panel dl-panel dl-panel-fit">
    <div class="dl-meta-bar" id="dl-meta-bar">${dlMetaHtml()}</div>
    <div id="downloads-list" class="fit-scroll">${downloadRowsHtml()}</div>
  </section>
  </div>`;
}

// ---------------------------------------------------------------- historique

export function historyRowHtml(h) {
  const host = hostLabelFromUrl(h.url) || h.host || '';
  return `<div class="history-row">
    <div class="h-col h-game"><strong>${esc(h.title || h.name || '—')}</strong><span class="h-file" title="${esc(h.name || '')}">${esc(h.name || '')}</span></div>
    <div class="h-col h-link"><button class="link-btn" type="button" data-action="open-link" data-url="${esc(h.url || '')}" title="${esc(h.url || '')}">${icon('ExternalLink')} <span>${esc(host || t('history.openLink'))}</span></button></div>
    <div class="h-col h-date">${esc(formatDate(h.date, true))}</div>
    <div class="h-col h-size">${esc(formatBytes(h.size || 0))}</div>
    <div class="h-col h-folder"><button class="link-btn" type="button" data-action="open-folder" data-path="${esc(h.folder || '')}" title="${esc(h.folder || '')}">${icon('FolderOpen')} <span>${esc(shortPath(h.folder))}</span></button></div>
    <div class="h-col h-state"><span class="status-chip st-${esc(h.status)}">${esc(statusLabel(h.status))}</span>${h.error ? `<span class="h-err" title="${esc(h.error)}">${esc(h.error)}</span>` : ''}</div>
    <div class="h-col h-actions">
      ${iconBtn('copy-link', 'Copy', t('detail.copyLink'), `data-url="${esc(h.url || '')}"`)}
      ${iconBtn('open-link', 'ExternalLink', t('history.openLink'), `data-url="${esc(h.url || '')}"`)}
    </div>
  </div>`;
}

export function historyBodyHtml() {
  const h = state.history || [];
  if (!h.length) return emptyState('Inbox', t('history.emptyTitle'), t('history.emptyText'));
  return `<div class="history-summary muted small">${esc(t('history.count', { count: formatNumber(h.length) }))}</div>
  <div class="history-head">
    <span>${esc(t('history.titleCol'))}</span><span>${esc(t('history.link'))}</span><span>${esc(t('history.date'))}</span><span>${esc(t('history.size'))}</span><span>${esc(t('history.folder'))}</span><span>${esc(t('history.state'))}</span><span>${esc(t('history.actions'))}</span>
  </div>
  <div class="history-list">${h.map(historyRowHtml).join('')}</div>`;
}

export function renderHistoryViewHtml() {
  const h = state.history || [];
  return `<div class="page fit-page">
  <header class="fit-head">
    <button class="icon-btn cat-back" type="button" data-action="nav" data-view="dashboard" title="${esc(t('catalog.hintBack'))}" aria-label="${esc(t('catalog.hintBack'))}">${icon('ArrowLeft')}</button>
    <div class="fit-title"><p class="eyebrow">${esc(t('history.eyebrow'))}</p><h1>${esc(t('history.title'))}</h1></div>
    <div class="fit-head-actions">
      <button class="btn btn-ghost btn-sm" type="button" data-action="clear-history" ${h.length ? '' : 'disabled'}>${icon('Trash2')} <span>${esc(t('history.clear'))}</span></button>
    </div>
  </header>
  <section class="panel history-panel fit-scroll" id="history-panel">${historyBodyHtml()}</section>
  </div>`;
}

// ---------------------------------------------------------------- réglages

function field(label, hint, control, htmlFor = '') {
  const lab = htmlFor ? `<label for="${htmlFor}">${esc(label)}</label>` : `<label>${esc(label)}</label>`;
  return `<div class="field"><div class="field-text">${lab}${hint ? `<p class="field-hint">${esc(hint)}</p>` : ''}</div>${control}</div>`;
}

function inlineField(label, hint, control, htmlFor = '') {
  const lab = htmlFor ? `<label for="${htmlFor}">${esc(label)}</label>` : `<label>${esc(label)}</label>`;
  return `<div class="field field-inline"><div class="field-text">${lab}${hint ? `<p class="field-hint">${esc(hint)}</p>` : ''}</div><div class="field-control">${control}</div></div>`;
}

export function renderSettingsViewHtml() {
  const s = state.settings || {};
  const sys = state.system || {};
  const c = state.catalog;
  const busy = state.catalogBusy ? 'disabled' : '';
  const langOpts = `<option value="auto" ${s.language === 'auto' ? 'selected' : ''}>${esc(t('settings.languageAuto'))}</option>`
    + LANGUAGES.map((l) => `<option value="${esc(l.code)}" ${s.language === l.code ? 'selected' : ''}>${esc(l.name)}</option>`).join('');
  const concurrentOpts = [1, 2, 3, 4, 5, 6].map((n) => `<option value="${n}" ${Number(s.maxConcurrent) === n ? 'selected' : ''}>${n}</option>`).join('');
  const repoUrl = 'https://github.com/nexgen999/PS5-Fedora-Cygnus_loader';
  return `<div class="page fit-page">
  <header class="fit-head">
    <button class="icon-btn cat-back" type="button" data-action="nav" data-view="dashboard" title="${esc(t('catalog.hintBack'))}" aria-label="${esc(t('catalog.hintBack'))}">${icon('ArrowLeft')}</button>
    <div class="fit-title"><p class="eyebrow">${esc(t('settings.eyebrow'))}</p><h1>${esc(t('settings.title'))}</h1></div>
  </header>
  <div class="page-scroll"><div class="settings-grid">
    <section class="panel settings-card">
      <h2>${icon('Download')} ${esc(t('settings.downloadsSection'))}</h2>
      ${field(t('settings.destDir'), t('settings.destDirSub'), `<div class="input-row"><input id="settings-dest" class="input" type="text" value="${esc(s.destDir || '')}" spellcheck="false" autocomplete="off"><button class="btn btn-ghost" type="button" data-action="browse-folder">${icon('FolderOpen')} ${esc(t('common.browse'))}</button><button class="btn btn-primary" type="button" data-action="save-dest">${icon('Save')} ${esc(t('common.save'))}</button></div>`, 'settings-dest')}
      ${inlineField(t('settings.maxConcurrent'), t('settings.maxConcurrentSub'), `<select id="settings-concurrent" class="select" data-setting="maxConcurrent">${concurrentOpts}</select>`, 'settings-concurrent')}
      ${inlineField(t('settings.segmented'), t('settings.segmentedSub'), `<input id="settings-segmented" class="switch-input" type="checkbox" data-setting="segmented" ${s.segmented ? 'checked' : ''}>`, 'settings-segmented')}
    </section>

    <section class="panel settings-card">
      <h2>${icon('Database')} ${esc(t('settings.catalogSection'))}</h2>
      ${field(t('settings.baseUrl'), t('settings.baseUrlSub'), `<div class="input-row"><input id="settings-url" class="input" type="url" value="${esc(s.catalogBaseUrl || '')}" spellcheck="false" autocomplete="off"><button class="btn btn-ghost" type="button" data-action="save-url">${icon('Save')} ${esc(t('settings.saveUrl'))}</button></div>`, 'settings-url')}
      ${inlineField(t('settings.catalogState'), '', `<span class="status-pill ${c.offline ? 'warn' : 'ok'}">${icon(c.offline ? 'WifiOff' : 'Database')}<span>${esc(c.offline ? t('topbar.catalogOffline') : t('topbar.catalogReady', { date: formatDate(c.generatedAt) }))}</span></span>`)}
      <p class="field-hint catalog-state-line">${esc(c.mode === 'full' ? t('dashboard.modeFull') : t('dashboard.modeLight'))} · ${esc(formatNumber(c.entryCount || 0))} ${esc(t('dashboard.catalogEntries')).toLowerCase()} · ${esc(String(c.filesLoaded || 0))}/${esc(String(c.filesTotal || 0))} ${esc(t('dashboard.catalogFiles')).toLowerCase()}</p>
      ${inlineField(t('settings.autoUpdate'), t('settings.autoUpdateSub'), `<input id="settings-auto" class="switch-input" type="checkbox" data-setting="autoUpdateCatalog" ${s.autoUpdateCatalog ? 'checked' : ''}>`, 'settings-auto')}
      <div class="button-row">
        <button class="btn btn-primary" type="button" data-action="check-update" ${busy}>${icon('RefreshCw')} ${esc(t('settings.updateNow'))}</button>
        ${c.mode === 'full'
          ? `<button class="btn btn-ghost" type="button" data-action="load-light" ${busy}>${icon('Layers')} ${esc(t('settings.loadLight'))}</button>`
          : `<button class="btn btn-ghost" type="button" data-action="load-full" ${busy}>${icon('Layers')} ${esc(t('settings.loadFull'))}</button>`}
      </div>
      ${c.updateAvailable ? `<p class="hint-line">${icon('Sparkles')} ${esc(t('dashboard.checkFound', { count: updateCount() }))}</p>` : ''}
    </section>

    <section class="panel settings-card">
      <h2>${icon('Image')} ${esc(t('settings.cacheSection'))}</h2>
      <p class="field-hint">${esc(t('settings.cacheUsed', { size: formatBytes(sys.cacheBytes || 0), count: formatNumber(sys.cacheFiles || 0) }))}</p>
      <div class="button-row"><button class="btn btn-ghost" type="button" data-action="clear-cache">${icon('Trash2')} ${esc(t('settings.clearCache'))}</button></div>
    </section>

    <section class="panel settings-card">
      <h2>${icon('Monitor')} ${esc(t('settings.interfaceSection'))}</h2>
      ${inlineField(t('settings.language'), '', `<select id="settings-lang" class="select" data-setting="language">${langOpts}</select>`, 'settings-lang')}
      ${inlineField(t('settings.fullscreen'), t('settings.fullscreenSub'), `<button class="switch-input switch-btn ${state.fullscreen ? 'is-on' : ''}" type="button" role="switch" aria-checked="${state.fullscreen}" data-action="toggle-fullscreen" aria-label="${esc(t('settings.fullscreen'))}"><span></span></button>`)}
      <div class="field"><label>${esc(t('settings.gamepad'))}</label><p class="field-hint">${esc(t('settings.gamepadSub'))}</p><p class="gamepad-state">${icon('Gamepad2')} <span data-gamepad-state>${esc(state.gamepadName ? t('settings.gamepadDetected', { name: state.gamepadName.split(' (')[0] }) : t('settings.gamepadNone'))}</span></p></div>
    </section>

    <section class="panel settings-card settings-wide">
      <h2>${icon('Server')} ${esc(t('settings.pluginsSection'))}</h2>
      <p class="field-hint">${esc(t('settings.pluginsSub'))}</p>
      <div class="plugin-list">${(state.plugins || []).map((p) => `<div class="plugin-row">
        <div class="plugin-icon">${icon(p.generic ? 'Globe' : 'Server')}</div>
        <div class="plugin-info"><div class="plugin-title"><strong>${esc(p.displayName || p.id)}</strong><code>${esc(p.id)}</code></div><p>${esc(p.description || '')}</p></div>
        <span class="badge badge-soft">${p.generic ? 'HTTP' : 'Plugin'}</span>
      </div>`).join('')}</div>
    </section>

    <section class="panel settings-card">
      <h2>${icon('Info')} ${esc(t('settings.aboutSection'))}</h2>
      <dl class="fact-list">
        <div><dt>${esc(t('settings.version'))}</dt><dd>${esc(state.version || '0.0.1')}</dd></div>
        <div><dt>${esc(t('settings.dataDir'))}</dt><dd class="mono">${esc(sys.appDataDir || '—')}</dd></div>
        <div><dt>${esc(t('settings.repo'))}</dt><dd><button class="link-btn" type="button" data-action="open-link" data-url="${repoUrl}">${icon('ExternalLink')} <span>nexgen999/PS5-Fedora-Cygnus_loader</span></button></dd></div>
      </dl>
    </section>
  </div></div>
  </div>`;
}
