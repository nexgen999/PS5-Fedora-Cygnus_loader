// Utilitaires d'interface : icônes, formatage, images, toasts, dialogues.

import {
  createIcons, Home, Library, Heart, Download, History, Settings, Search, SlidersHorizontal,
  Star, Gamepad2, Monitor, Play, Pause, X, RotateCw, FolderOpen, ExternalLink, Maximize2,
  Minimize2, RefreshCw, ChevronLeft, ChevronRight, ChevronDown, Trash2, Check, HardDrive,
  Database, Gauge, Clock, Film, ArrowLeft, Plus, Globe, WifiOff, ListFilter, Package, Layers,
  Calendar, Building2, Info, Sparkles, CircleAlert, CircleCheck, LoaderCircle, Link2, Image,
  Zap, ArrowUpRight, Disc3, Copy, Folder, ArrowDownWideNarrow, ShieldCheck, Server, Activity,
  CloudDownload, CircleX, Tv, Save, Gamepad, Wifi, Rocket, RotateCcw, Square, CheckCircle2,
  CirclePlay, Cpu, Inbox, MoreHorizontal, ArrowUpDown, BadgeInfo, DownloadCloud, HeartOff,
  LayoutGrid, List, Menu, GalleryHorizontalEnd, Rows3, Columns3, Palette, Boxes, Tag, Briefcase,
} from 'lucide';
import { cmd, isTauri } from './api.js';
import { t, formatNumber, localeTag } from './i18n.js';
import fallbackCover from './assets/fallback-cover.svg';
import fallbackBanner from './assets/fallback-banner.svg';

export { fallbackCover, fallbackBanner };

const iconSet = {
  Home, Library, Heart, Download, History, Settings, Search, SlidersHorizontal, Star, Gamepad2,
  Monitor, Play, Pause, X, RotateCw, FolderOpen, ExternalLink, Maximize2, Minimize2, RefreshCw,
  ChevronLeft, ChevronRight, ChevronDown, Trash2, Check, HardDrive, Database, Gauge, Clock, Film,
  ArrowLeft, Plus, Globe, WifiOff, ListFilter, Package, Layers, Calendar, Building2, Info, Sparkles,
  CircleAlert, CircleCheck, LoaderCircle, Link2, Image, Zap, ArrowUpRight, Disc3, Copy, Folder,
  ArrowDownWideNarrow, ShieldCheck, Server, Activity, CloudDownload, CircleX, Tv, Save, Gamepad, Wifi,
  Rocket, RotateCcw, Square, CheckCircle2, CirclePlay, Cpu, Inbox, MoreHorizontal, ArrowUpDown,
  BadgeInfo, DownloadCloud, HeartOff, LayoutGrid, List, Menu, GalleryHorizontalEnd, Rows3,
  Columns3, Palette, Boxes, Tag, Briefcase,
};

export function refreshIcons(root = document) {
  try {
    createIcons({
      icons: iconSet,
      root: root || document,
      attrs: { 'stroke-width': '1.8', 'aria-hidden': 'true' },
    });
  } catch (err) {
    console.warn('Icônes :', err);
  }
}

export function icon(name, extra = '') {
  return `<i data-lucide="${name}" class="icon ${extra}"></i>`;
}

export function esc(value) {
  return String(value ?? '')
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&#39;');
}

export function prefersReducedMotion() {
  return typeof window !== 'undefined' && window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches;
}

export function formatBytes(bytes, digits) {
  const n = Number(bytes) || 0;
  if (n <= 0) return getLangUnitZero();
  const units = localeTag().startsWith('fr') ? ['o', 'Ko', 'Mo', 'Go', 'To'] : ['B', 'KB', 'MB', 'GB', 'TB'];
  let value = n;
  let idx = 0;
  while (value >= 1024 && idx < units.length - 1) {
    value /= 1024;
    idx += 1;
  }
  const max = digits !== undefined ? digits : value >= 100 ? 0 : value >= 10 ? 1 : 2;
  return `${formatNumber(value, { minimumFractionDigits: 0, maximumFractionDigits: max })} ${units[idx]}`;
}

function getLangUnitZero() {
  return localeTag().startsWith('fr') ? '0 o' : '0 B';
}

export function formatSpeed(bps) {
  return `${formatBytes(Math.max(0, Number(bps) || 0), 1)}/s`;
}

export function formatDuration(seconds) {
  const s = Math.max(0, Math.round(Number(seconds) || 0));
  if (s >= 3600) {
    const h = Math.floor(s / 3600);
    const m = Math.round((s % 3600) / 60);
    return `${h} h ${m} min`;
  }
  if (s >= 60) {
    const m = Math.floor(s / 60);
    return `${m} min ${s % 60} s`;
  }
  return `${s} s`;
}

export function formatDate(iso, withTime = false) {
  if (!iso) return '—';
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return '—';
  try {
    return new Intl.DateTimeFormat(localeTag(), withTime
      ? { day: '2-digit', month: 'short', year: 'numeric', hour: '2-digit', minute: '2-digit' }
      : { day: '2-digit', month: 'short', year: 'numeric' }).format(date);
  } catch {
    return date.toLocaleString();
  }
}

export function yearOf(iso) {
  if (!iso) return '';
  const y = String(iso).slice(0, 4);
  return /^\d{4}$/.test(y) ? y : '';
}

export function platformClass(category) {
  const key = String(category || '').toLowerCase();
  if (key === 'ps5') return 'ps5';
  if (key === 'ps4') return 'ps4';
  if (key === 'ps3') return 'ps3';
  if (key === 'psv') return 'psv';
  if (key === 'psp') return 'psp';
  if (key === 'psx') return 'psx';
  if (key === 'psm') return 'psm';
  if (key === 'homebrew') return 'homebrew';
  return 'other';
}

export function kindKey(kind) {
  if (kind === 'game') return 'common.game';
  if (kind === 'dlc') return 'common.dlc';
  if (kind === 'update') return 'common.update';
  return 'common.other';
}

export function kindLabel(kind) {
  return t(kindKey(kind));
}

export function statusLabel(status) {
  return t(`downloads.status.${status || 'queued'}`);
}

export function hostLabelFromUrl(url) {
  try {
    const host = new URL(url).hostname.toLowerCase();
    if (host === 'archive.org' || host.endsWith('.archive.org')) return 'Internet Archive';
    if (host === 'zeus.dl.playstation.net') return 'PlayStation CDN · Zeus';
    if (host === 'gs.ww.np.dl.playstation.net') return 'PlayStation CDN · GS';
    if (host === 'raw.githubusercontent.com') return 'GitHub (raw)';
    return host;
  } catch {
    return '—';
  }
}

// ---------------------------------------------------------------- images

const imageCache = new Map();
const imageInflight = new Map();

export async function resolveImage(url, fallback = fallbackCover) {
  if (!url) return fallback;
  if (!isTauri) return url;
  if (imageCache.has(url)) return imageCache.get(url);
  if (imageInflight.has(url)) return imageInflight.get(url);
  const promise = cmd('cache_image', { url })
    .then((res) => {
      const out = res && res.dataUrl ? res.dataUrl : fallback;
      imageCache.set(url, out);
      return out;
    })
    .catch(() => fallback)
    .finally(() => imageInflight.delete(url));
  imageInflight.set(url, promise);
  return promise;
}

export function clearImageMemoryCache() {
  imageCache.clear();
  imageInflight.clear();
}

export function hydrateImages(root) {
  if (!root) return;
  for (const img of root.querySelectorAll('img[data-src]')) {
    const url = img.dataset.src;
    const fallback = img.dataset.fallback || fallbackCover;
    img.removeAttribute('data-src');
    const markLoaded = () => img.classList.add('is-loaded');
    img.addEventListener('load', markLoaded, { once: true });
    img.addEventListener('error', () => {
      markLoaded();
      const absoluteFallback = new URL(fallback, window.location.href).href;
      if (img.src !== absoluteFallback) img.src = fallback;
    }, { once: true });
    resolveImage(url, fallback).then((resolved) => {
      const fallbackUrl = new URL(fallback, window.location.href).href;
      img.src = resolved || fallback;
      if (resolved === fallback && !url) img.classList.add('is-loaded');
      if (img.complete && img.naturalWidth > 0) img.classList.add('is-loaded');
      // Certains navigateurs ne déclenchent pas load sur une image déjà en cache.
      setTimeout(() => {
        if (img.complete && img.naturalWidth > 0) markLoaded();
        else if (img.src === fallbackUrl) markLoaded();
      }, 120);
    });
  }
}

// ---------------------------------------------------------------- toasts

export function toast(message, type = 'info', timeout = 3800) {
  const root = document.getElementById('toast-root');
  if (!root) return;
  const el = document.createElement('div');
  el.className = `toast toast-${type}`;
  const ic = type === 'error' ? 'circle-alert' : type === 'success' ? 'circle-check' : type === 'download' ? 'download' : 'sparkles';
  const iconName = { 'circle-alert': 'CircleAlert', 'circle-check': 'CircleCheck', download: 'Download', sparkles: 'Sparkles' }[ic];
  el.innerHTML = `<span class="toast-icon">${icon(iconName)}</span><span class="toast-text">${esc(message)}</span>`;
  root.appendChild(el);
  refreshIcons(el);
  while (root.children.length > 4) root.firstElementChild.remove();
  if (!prefersReducedMotion()) {
    el.animate(
      [{ opacity: 0, transform: 'translateY(16px) scale(.96)' }, { opacity: 1, transform: 'translateY(0) scale(1)' }],
      { duration: 280, easing: 'cubic-bezier(.2,.8,.2,1)' },
    );
  }
  setTimeout(() => {
    if (prefersReducedMotion()) { el.remove(); return; }
    const anim = el.animate(
      [{ opacity: 1, transform: 'translateY(0)' }, { opacity: 0, transform: 'translateY(8px)' }],
      { duration: 220, easing: 'ease-in', fill: 'forwards' },
    );
    anim.onfinish = () => el.remove();
  }, timeout);
}

// ---------------------------------------------------------------- dialogues

export function confirmDialog({ title, text, confirmLabel, cancelLabel, danger = false }) {
  return new Promise((resolve) => {
    const root = document.getElementById('modal-root');
    const backdrop = document.createElement('div');
    backdrop.className = 'modal-backdrop';
    backdrop.innerHTML = `
      <div class="modal-card" role="alertdialog" aria-modal="true" aria-label="${esc(title)}">
        <div class="modal-icon ${danger ? 'danger' : ''}">${icon(danger ? 'CircleAlert' : 'Info')}</div>
        <h2>${esc(title)}</h2>
        <p>${esc(text || '')}</p>
        <div class="modal-actions">
          <button class="btn btn-ghost" type="button" data-modal-cancel data-autofocus>${esc(cancelLabel || t('common.cancel'))}</button>
          <button class="btn ${danger ? 'btn-danger' : 'btn-primary'}" type="button" data-modal-ok>${esc(confirmLabel || t('common.confirm'))}</button>
        </div>
      </div>`;
    root.appendChild(backdrop);
    refreshIcons(backdrop);
    const finish = (value) => {
      backdrop.remove();
      resolve(value);
    };
    backdrop.querySelector('[data-modal-cancel]').addEventListener('click', () => finish(false));
    backdrop.querySelector('[data-modal-ok]').addEventListener('click', () => finish(true));
    backdrop.addEventListener('mousedown', (event) => {
      if (event.target === backdrop) finish(false);
    });
    backdrop.addEventListener('keydown', (event) => {
      if (event.key === 'Escape') {
        event.preventDefault();
        event.stopPropagation();
        finish(false);
      }
    });
    if (!prefersReducedMotion()) {
      backdrop.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 180 });
      const card = backdrop.querySelector('.modal-card');
      card.animate(
        [{ opacity: 0, transform: 'translateY(18px) scale(.96)' }, { opacity: 1, transform: 'translateY(0) scale(1)' }],
        { duration: 300, easing: 'cubic-bezier(.2,.9,.25,1)' },
      );
    }
    setTimeout(() => backdrop.querySelector('[data-autofocus]')?.focus(), 30);
  });
}

// ---------------------------------------------------------------- système

export async function copyText(text) {
  try {
    await navigator.clipboard.writeText(text);
    toast(t('toast.copied'), 'success', 2200);
  } catch {
    const area = document.createElement('textarea');
    area.value = text;
    area.style.position = 'fixed';
    area.style.opacity = '0';
    document.body.appendChild(area);
    area.select();
    try { document.execCommand('copy'); toast(t('toast.copied'), 'success', 2200); } catch { /* rien */ }
    area.remove();
  }
}

export async function openExternal(url) {
  if (!url) return;
  try {
    if (isTauri) await cmd('open_external', { url });
    else window.open(url, '_blank', 'noopener,noreferrer');
  } catch (err) {
    toast(t('toast.error', { message: err?.message || String(err) }), 'error');
  }
}

export async function openFolder(path) {
  if (!path) return;
  try {
    if (isTauri) await cmd('open_folder', { path });
    else toast(path, 'info');
  } catch (err) {
    toast(t('toast.error', { message: err?.message || String(err) }), 'error');
  }
}

export function debounce(fn, ms = 140) {
  let timer = null;
  const wrapped = (...args) => {
    clearTimeout(timer);
    timer = setTimeout(() => fn(...args), ms);
  };
  wrapped.cancel = () => clearTimeout(timer);
  return wrapped;
}

export function chooseCover(entry) {
  if (!entry || entry.iconIsDefault) return '';
  return entry.icon || '';
}

export function chooseBanner(entry) {
  if (!entry) return '';
  return entry.banner || chooseCover(entry);
}
