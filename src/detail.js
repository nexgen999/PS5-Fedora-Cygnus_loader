// Rendu HTML de la fiche d'un jeu (avec groupe titleId) et de la galerie d'images.

import { hostLabelFromUrl, formatDuration } from './ui.js';
import {
  state, t, icon, esc, formatBytes, formatDate, yearOf, platformBadge, kindLabel, kindFor,
  favBtnHtml, pickPrimaryLink, chooseCover, chooseBanner, fallbackCover, fallbackBanner, plainText,
} from './state.js';

function badgeForKind(kind) {
  return `<span class="badge badge-kind kind-${kind}">${esc(kindLabel(kind))}</span>`;
}

function groupRowHtml(g, mainId) {
  const kind = kindFor(g);
  const links = g.links || [];
  const checked = state.detail.selected.has(g.id);
  const isMain = g.id === mainId;
  const updateBadge = g.hasUpdates && kind !== 'update'
    ? `<span class="badge badge-update">${icon('Sparkles')} ${esc(t('catalog.badgeUpdateAvailable'))}</span>` : '';
  return `<div class="group-row ${isMain ? 'is-main' : ''} ${g.hasUpdates ? 'has-update' : ''}" data-group-row="${esc(g.id)}">
    <label class="check-wrap" title="${esc(t('detail.downloadSelected', { count: 1 }))}">
      <input type="checkbox" data-group-check="${esc(g.id)}" ${checked ? 'checked' : ''} ${links.length ? '' : 'disabled'} aria-label="${esc(g.title)}">
      <span class="checkmark">${icon('Check')}</span>
    </label>
    <div class="group-art"><img data-src="${esc(chooseCover(g))}" data-fallback="${fallbackCover}" alt="" draggable="false"></div>
    <div class="group-info">
      <div class="group-title-row"><strong>${esc(g.title)}</strong>${badgeForKind(kind)}${updateBadge}${isMain ? `<span class="badge badge-soft">${esc(t('detail.preview'))}</span>` : ''}</div>
      <div class="group-meta">
        ${g.catalogSourceName ? `<span>${esc(g.catalogSourceName)}</span>` : ''}
        ${g.version ? `<span>${esc(t('detail.version'))} ${esc(g.version)}</span>` : ''}
        ${g.size ? `<span>${esc(g.size)}</span>` : ''}
        <span>${esc(t('detail.linksCount', { count: links.length }))}</span>
      </div>
    </div>
    <div class="group-actions">
      ${links.length ? `<button class="btn btn-ghost btn-sm" type="button" data-action="download-entry" data-id="${esc(g.id)}">${icon('Download')} <span>${esc(t('dashboard.downloadNow'))}</span></button>` : ''}
    </div>
  </div>`;
}

function linksHtml(entry) {
  const links = entry.links || [];
  if (!links.length) return `<div class="mini-empty">${icon('Info')} <span>${esc(t('detail.noLinks'))}</span></div>`;
  return `<div class="link-list">${links.map((l) => `<div class="link-row">
    <div class="link-icon">${icon('Link2')}</div>
    <div class="link-info">
      <strong>${esc(l.name || l.type || 'Lien')}</strong>
      <span class="link-meta">
        ${l.type ? `<span class="badge badge-soft">${esc(l.type)}</span>` : ''}
        ${l.size ? `<span>${esc(l.size)}</span>` : ''}
        ${l.version ? `<span>${esc(l.version)}</span>` : ''}
        <span class="link-host">${esc(hostLabelFromUrl(l.url))}</span>
      </span>
    </div>
    <div class="link-actions">
      <button class="btn btn-primary btn-sm" type="button" data-action="download-link" data-entry-id="${esc(entry.id)}" data-url="${esc(l.url)}">${icon('Download')} <span>${esc(t('dashboard.downloadNow'))}</span></button>
      <button class="icon-btn" type="button" data-action="copy-link" data-url="${esc(l.url)}" title="${esc(t('detail.copyLink'))}" aria-label="${esc(t('detail.copyLink'))}">${icon('Copy')}</button>
      <button class="icon-btn" type="button" data-action="open-link" data-url="${esc(l.url)}" title="${esc(t('detail.openExternal'))}" aria-label="${esc(t('detail.openExternal'))}">${icon('ExternalLink')}</button>
    </div>
  </div>`).join('')}</div>`;
}

function shotsHtml() {
  const shots = state.detail?.shots || [];
  if (!shots.length) return `<div class="mini-empty">${icon('Image')} <span>${esc(t('detail.noScreenshots'))}</span></div>`;
  return `<div class="shots">${shots.map((shot, i) => `<button class="shot" type="button" data-action="open-shot" data-index="${i}" aria-label="${esc(t('detail.screenshots'))} ${i + 1}">
    <img data-src="${esc(shot)}" data-fallback="${fallbackCover}" alt="" draggable="false">
    <span class="shot-zoom">${icon('Maximize2')}</span>
  </button>`).join('')}</div>`;
}

function factsHtml(entry) {
  const rows = [];
  const devs = (entry.developers || []).filter(Boolean).join(', ');
  const pubs = (entry.publishers || []).filter(Boolean).join(', ');
  if (devs) rows.push([t('detail.developers'), devs]);
  if (pubs) rows.push([t('detail.publishers'), pubs]);
  rows.push([t('detail.releaseDate'), entry.releaseDate ? formatDate(entry.releaseDate) : '—']);
  rows.push([t('detail.size'), entry.size || (entry.sizeBytes ? formatBytes(entry.sizeBytes) : '—')]);
  if (entry.version) rows.push([t('detail.version'), entry.version]);
  const ratingParts = [];
  if (entry.metacritic) ratingParts.push(`Metacritic ${entry.metacritic}`);
  if (entry.rating) ratingParts.push(`${Number(entry.rating).toFixed(2)}/5`);
  if (ratingParts.length) rows.push([t('detail.rating'), ratingParts.join(' · ')]);
  if ((entry.genres || []).length) rows.push([t('detail.genres'), entry.genres.join(', ')]);
  rows.push([t('detail.source'), entry.catalogSourceName || entry.catalogSource || '—']);
  rows.push([t('detail.titleId'), entry.titleId || '—']);
  if (entry.rap) rows.push([t('detail.rap'), entry.rap]);
  return `<dl class="fact-list">${rows.map(([k, v]) => `<div><dt>${esc(k)}</dt><dd>${esc(v)}</dd></div>`).join('')}</dl>`;
}

function selectedCount() {
  const d = state.detail;
  if (!d) return 0;
  return d.group.filter((g) => d.selected.has(g.id) && (g.links || []).length).length;
}

export function detailSelectionLabel() {
  return `${selectedCount()} ${t('detail.selected')}`;
}

export function detailOverlayHtml() {
  const d = state.detail;
  if (!d) return '';
  const entry = d.entry;
  const group = d.group;
  const kind = kindFor(entry);
  const primary = pickPrimaryLink(entry);
  const noLinks = !primary;
  const selected = selectedCount();
  const anyLinks = group.some((g) => (g.links || []).length);
  return `<div class="detail-overlay" data-entry-id="${esc(entry.id)}" role="dialog" aria-modal="true" aria-label="${esc(entry.title)}">
    <div class="detail-scroll" id="detail-scroll">
      <div class="detail-hero">
        <div class="detail-hero-bg"><img data-src="${esc(chooseBanner(entry))}" data-fallback="${fallbackBanner}" alt="" draggable="false"></div>
        <div class="detail-hero-shade"></div>
        <div class="detail-topbar">
          <button class="btn btn-glass btn-sm" type="button" data-action="close-detail" data-autofocus>${icon('ArrowLeft')} <span>${esc(t('detail.back'))}</span></button>
          <div class="detail-topbar-right">${favBtnHtml(entry.id, { labeled: true })}</div>
        </div>
        <div class="detail-hero-inner">
          <div class="detail-cover"><img data-src="${esc(chooseCover(entry))}" data-fallback="${fallbackCover}" alt="" draggable="false"></div>
          <div class="detail-headline">
            <div class="detail-badges">${platformBadge(entry.category)}${badgeForKind(kind)}${entry.hasUpdates ? `<span class="badge badge-update">${icon('Sparkles')} ${esc(t('catalog.badgeUpdateAvailable'))}</span>` : ''}</div>
            <h1>${esc(entry.title)}</h1>
            <div class="detail-meta">
              ${entry.metacritic ? `<span class="meta-item">${icon('Gauge')} Metacritic ${esc(String(entry.metacritic))}</span>` : ''}
              ${entry.rating ? `<span class="meta-item">${icon('Star')} ${Number(entry.rating).toFixed(2)}/5</span>` : ''}
              ${yearOf(entry.releaseDate) ? `<span class="meta-item">${icon('Calendar')} ${esc(yearOf(entry.releaseDate))}</span>` : ''}
              ${entry.size ? `<span class="meta-item">${icon('HardDrive')} ${esc(entry.size)}</span>` : ''}
              <span class="meta-item">${icon('Database')} ${esc(entry.catalogSourceName || entry.catalogSource || '')}</span>
            </div>
            ${(entry.genres || []).length ? `<div class="genre-chips">${entry.genres.slice(0, 5).map((g) => `<span class="genre-chip">${esc(g)}</span>`).join('')}</div>` : ''}
          </div>
        </div>
      </div>
      <div class="detail-content">
        <div class="detail-grid">
          <div class="detail-col-main">
            <section class="panel">
              <h2>${icon('Info')} ${esc(t('detail.about'))}</h2>
              <p class="detail-desc">${esc(plainText(entry.description) || '—')}</p>
            </section>
            <section class="panel">
              <h2>${icon('Film')} ${esc(t('detail.screenshots'))}</h2>
              ${shotsHtml()}
            </section>
            <section class="panel" id="detail-links">
              <h2>${icon('Link2')} ${esc(t('detail.linksCount', { count: (entry.links || []).length }))}</h2>
              ${linksHtml(entry)}
            </section>
          </div>
          <aside class="detail-col-side">
            <section class="panel detail-facts">
              ${factsHtml(entry)}
            </section>
          </aside>
        </div>
        <section class="panel detail-group" id="detail-group">
          <div class="panel-head">
            <div>
              <h2>${icon('Layers')} ${esc(t('detail.groupTitle'))}</h2>
              <p class="field-hint">${esc(t('detail.groupCount', { count: group.length, titleId: entry.titleId || '—' }))}</p>
            </div>
            <span class="group-selected muted small">${esc(detailSelectionLabel())}</span>
          </div>
          <div class="group-list">${group.map((g) => groupRowHtml(g, entry.id)).join('')}</div>
        </section>
      </div>
      <div class="detail-footer">
        <div class="detail-footer-info">
          <span class="group-selected muted small">${esc(detailSelectionLabel())}</span>
        </div>
        <div class="detail-footer-actions">
          <button class="btn btn-ghost" type="button" data-action="open-link" data-url="${esc(primary?.url || '')}" ${noLinks ? 'disabled' : ''}>${icon('ExternalLink')} <span>${esc(t('detail.openExternal'))}</span></button>
          <button class="btn btn-ghost" type="button" data-action="copy-link" data-url="${esc(primary?.url || '')}" ${noLinks ? 'disabled' : ''}>${icon('Copy')} <span>${esc(t('detail.copyLink'))}</span></button>
          <button class="btn btn-glass" type="button" data-action="download-all" ${anyLinks ? '' : 'disabled'}>${icon('DownloadCloud')} <span>${esc(t('detail.downloadAll'))}</span></button>
          <button class="btn btn-primary" type="button" data-action="download-selected" id="btn-download-selected" ${selected ? '' : 'disabled'}>${icon('Download')} <span>${esc(t('detail.downloadSelected', { count: selected }))}</span></button>
        </div>
      </div>
    </div>
  </div>`;
}

export function galleryHtml() {
  const d = state.detail;
  const shots = d?.shots || [];
  if (!shots.length) return '';
  const idx = Math.max(0, Math.min(shots.length - 1, state.galleryIndex));
  return `<div class="gallery-stage">
    <img class="gallery-img" data-src="${esc(shots[idx])}" data-fallback="${fallbackCover}" alt="" draggable="false">
    <button class="icon-btn gallery-close" type="button" data-action="close-gallery" data-autofocus title="${esc(t('detail.closeGallery'))}" aria-label="${esc(t('detail.closeGallery'))}">${icon('X')}</button>
    ${shots.length > 1 ? `<button class="icon-btn gallery-nav prev" type="button" data-action="gallery-prev" title="${esc(t('detail.back'))}" aria-label="${esc(t('detail.back'))}">${icon('ChevronLeft')}</button><button class="icon-btn gallery-nav next" type="button" data-action="gallery-next" title="${esc(t('common.open'))}" aria-label="${esc(t('common.open'))}">${icon('ChevronRight')}</button>` : ''}
    <div class="gallery-count">${idx + 1} / ${shots.length}</div>
    <div class="gallery-hint">${esc(t('detail.galleryHint'))}</div>
  </div>`;
}
