// Navigation clavier et manette : déplacement spatial du focus, boutons, retour.

import { prefersReducedMotion } from './ui.js';

const FOCUSABLE = 'a[href], button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]';

export function createNavigation(callbacks = {}) {
  let gamepadName = null;
  let previousFocus = null;

  function topScope() {
    const modals = document.querySelectorAll('.modal-backdrop');
    if (modals.length) return modals[modals.length - 1];
    const gallery = document.querySelector('.gallery-overlay');
    if (gallery) return gallery;
    const detail = document.querySelector('.detail-overlay');
    if (detail) return detail;
    return document.getElementById('app') || document.body;
  }

  function focusableIn(scope) {
    if (!scope) return [];
    const out = [];
    for (const el of scope.querySelectorAll(FOCUSABLE)) {
      if (el.disabled) continue;
      if (el.tabIndex < 0) continue;
      if (el.closest('[hidden]')) continue;
      if (el.closest('.hidden')) continue;
      const rects = el.getClientRects();
      if (!rects.length) continue;
      const rect = rects[0];
      if (rect.width < 2 || rect.height < 2) continue;
      const style = window.getComputedStyle(el);
      if (style.visibility === 'hidden' || style.display === 'none' || style.pointerEvents === 'none' && el.tagName !== 'INPUT') continue;
      out.push(el);
    }
    return out;
  }

  function focusElement(el) {
    if (!el) return;
    try {
      el.focus({ preventScroll: true });
    } catch {
      el.focus();
    }
    try {
      el.scrollIntoView({ block: 'center', inline: 'nearest', behavior: prefersReducedMotion() ? 'auto' : 'smooth' });
    } catch {
      el.scrollIntoView();
    }
  }

  function focusFirst(scope) {
    const root = scope || topScope();
    const preferred = root.querySelector('[data-autofocus]');
    if (preferred && preferred.getClientRects().length) {
      focusElement(preferred);
      return;
    }
    const els = focusableIn(root);
    if (els.length) focusElement(els[0]);
  }

  function focusSearch() {
    const input = document.querySelector('#catalog-search') || document.querySelector('#favorites-search') || document.querySelector('#view input[type="search"]');
    if (input) {
      input.focus();
      input.select?.();
      input.scrollIntoView({ block: 'center', behavior: prefersReducedMotion() ? 'auto' : 'smooth' });
    }
  }

  function moveFocus(dir) {
    const scope = topScope();
    const els = focusableIn(scope);
    if (!els.length) return;
    const current = document.activeElement;
    const index = els.indexOf(current);
    if (index < 0) {
      focusElement(dir === 'down' || dir === 'right' ? els[0] : els[els.length - 1]);
      return;
    }
    // Depuis le menu latéral, la flèche droite entre directement dans le contenu.
    if (dir === 'right' && current.classList?.contains('nav-item')) {
      const view = document.getElementById('view');
      const target = view?.querySelector('.card') || view?.querySelector('[data-autofocus]') || view?.querySelector('.btn, input, select');
      if (target) {
        focusElement(target);
        return;
      }
    }
    const cur = current.getBoundingClientRect();
    const cx = cur.left + cur.width / 2;
    const cy = cur.top + cur.height / 2;
    let best = null;
    let bestScore = Infinity;
    for (const el of els) {
      if (el === current) continue;
      const r = el.getBoundingClientRect();
      const dx = r.left + r.width / 2 - cx;
      const dy = r.top + r.height / 2 - cy;
      let primary;
      let perp;
      if (dir === 'down') {
        primary = dy;
        const overlap = Math.min(r.right, cur.right) - Math.max(r.left, cur.left);
        perp = overlap > 0 ? 0 : Math.abs(dx);
      } else if (dir === 'up') {
        primary = -dy;
        const overlap = Math.min(r.right, cur.right) - Math.max(r.left, cur.left);
        perp = overlap > 0 ? 0 : Math.abs(dx);
      } else if (dir === 'right') {
        primary = dx;
        const overlap = Math.min(r.bottom, cur.bottom) - Math.max(r.top, cur.top);
        perp = overlap > 0 ? 0 : Math.abs(dy);
      } else {
        primary = -dx;
        const overlap = Math.min(r.bottom, cur.bottom) - Math.max(r.top, cur.top);
        perp = overlap > 0 ? 0 : Math.abs(dy);
      }
      if (primary <= 3) continue;
      const score = primary + perp * 2.6;
      if (score < bestScore) {
        bestScore = score;
        best = el;
      }
    }
    if (best) focusElement(best);
  }

  function clickFocused() {
    const el = document.activeElement;
    if (!el || el === document.body) {
      focusFirst();
      return;
    }
    const tag = el.tagName;
    if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT') {
      if (el.type === 'checkbox' || el.type === 'radio' || el.type === 'button') el.click();
      else if (el.type === 'search' || el.type === 'text') focusSearchInput(el);
      return;
    }
    el.click();
  }

  function focusSearchInput(el) {
    el.focus();
  }

  function favoriteTargetId() {
    const el = document.activeElement;
    if (!el) return null;
    const holder = el.closest('[data-entry-id]');
    if (holder && holder.dataset.entryId) return holder.dataset.entryId;
    if (el.dataset && el.dataset.favId) return el.dataset.favId;
    return null;
  }

  function handleButton(button) {
    if (button === 'A') clickFocused();
    else if (button === 'B') callbacks.onBack?.();
    else if (button === 'X') {
      if (callbacks.onToggleView) callbacks.onToggleView();
      else callbacks.onToggleFullscreen?.();
    } else if (button === 'Y') {
      if (callbacks.onFilter && callbacks.onFilter() === true) return;
      const id = favoriteTargetId();
      if (id) callbacks.onToggleFavorite?.(id);
    } else if (button === 'LB' || button === 'RB') {
      const dir = button === 'LB' ? -1 : 1;
      if (callbacks.onStepCategory && callbacks.onStepCategory(dir) === true) return;
      callbacks.onShiftView?.(dir);
    } else if (button === 'Start') callbacks.onToggleSidebar?.();
    else if (button === 'Select') focusSearch();
  }

  // ------------------------------------------------------------ clavier

  function isTypingTarget(target) {
    if (!target) return false;
    if (target.isContentEditable) return true;
    if (target.tagName === 'TEXTAREA') return true;
    if (target.tagName === 'INPUT') {
      return !['checkbox', 'radio', 'button', 'submit', 'range', 'color', 'file'].includes(target.type);
    }
    return false;
  }

  function onKeyDown(event) {
    if (event.defaultPrevented) return;
    const key = event.key;
    const target = event.target;

    if (key === 'F11') {
      event.preventDefault();
      callbacks.onToggleFullscreen?.();
      return;
    }

    const typing = isTypingTarget(target);

    if (key === 'Escape') {
      if (typing) {
        target.blur();
        return;
      }
      event.preventDefault();
      callbacks.onBack?.();
      return;
    }

    if (typing) {
      if (key === 'ArrowDown' && target.tagName === 'INPUT') {
        event.preventDefault();
        target.blur();
        const scope = topScope();
        const first = scope.querySelector('.card, .list-row, .btn');
        if (first) focusElement(first);
      }
      return;
    }

    if (event.altKey || event.ctrlKey || event.metaKey) return;

    if (key === 'PageUp' || key === 'PageDown') {
      event.preventDefault();
      callbacks.onStepCategory?.(key === 'PageUp' ? -1 : 1);
      return;
    }
    if (key === 'v' || key === 'V') {
      event.preventDefault();
      callbacks.onToggleView?.();
      return;
    }
    if (key === 'm' || key === 'M') {
      event.preventDefault();
      callbacks.onToggleSidebar?.();
      return;
    }

    if (key === 'ArrowUp' || key === 'ArrowDown' || key === 'ArrowLeft' || key === 'ArrowRight') {
      event.preventDefault();
      moveFocus(key === 'ArrowUp' ? 'up' : key === 'ArrowDown' ? 'down' : key === 'ArrowLeft' ? 'left' : 'right');
      return;
    }
    if ((key === 'Enter' || key === ' ') && !typing) {
      const el = document.activeElement;
      if (el && el.matches && el.matches('.card, [role="button"]')) {
        event.preventDefault();
        el.click();
        return;
      }
    }
    if (key === 'Backspace') {
      event.preventDefault();
      callbacks.onBack?.();
      return;
    }
    if (key === '/') {
      const search = document.querySelector('#catalog-search') || document.querySelector('#favorites-search') || document.querySelector('#history-search') || document.querySelector('#view input[type="search"]');
      if (search) {
        event.preventDefault();
        search.focus();
        search.select?.();
      }
      return;
    }
    if (key === 'f' || key === 'F') {
      const id = favoriteTargetId();
      if (id) {
        event.preventDefault();
        callbacks.onToggleFavorite?.(id);
      }
    }
  }

  // ------------------------------------------------------------ manette

  const dirState = { dir: null, since: 0, last: 0 };
  const pressedPrev = {};

  function readGamepads() {
    try {
      return navigator.getGamepads ? Array.from(navigator.getGamepads()).filter(Boolean) : [];
    } catch {
      return [];
    }
  }

  function buttonDown(pad, index) {
    const b = pad.buttons[index];
    if (!b) return false;
    return typeof b === 'object' ? b.pressed || b.value > 0.5 : b > 0.5;
  }

  const BUTTON_MAP = { 0: 'A', 1: 'B', 2: 'X', 3: 'Y', 4: 'LB', 5: 'RB', 8: 'Select', 9: 'Start' };

  function poll() {
    const pads = readGamepads();
    const pad = pads[0] || null;
    const name = pad ? (pad.id || 'Manette') : null;
    if (name !== gamepadName) {
      gamepadName = name;
      callbacks.onGamepad?.(name);
    }
    if (!pad) {
      dirState.dir = null;
      return;
    }
    let dir = null;
    if (buttonDown(pad, 12)) dir = 'up';
    else if (buttonDown(pad, 13)) dir = 'down';
    else if (buttonDown(pad, 14)) dir = 'left';
    else if (buttonDown(pad, 15)) dir = 'right';
    if (!dir) {
      const axes = pad.axes || [];
      let hx = axes[0] || 0;
      let hy = axes[1] || 0;
      if (Math.abs(axes[2] || 0) > Math.abs(hx)) hx = axes[2] || 0;
      if (Math.abs(axes[3] || 0) > Math.abs(hy)) hy = axes[3] || 0;
      if (Math.abs(hx) > 0.55 || Math.abs(hy) > 0.55) {
        dir = Math.abs(hx) > Math.abs(hy) ? (hx > 0 ? 'right' : 'left') : (hy > 0 ? 'down' : 'up');
      }
    }
    const now = performance.now();
    if (dir) {
      if (dir !== dirState.dir) {
        dirState.dir = dir;
        dirState.since = now;
        dirState.last = now;
        moveFocus(dir);
      } else if (now - dirState.since > 360 && now - dirState.last > 140) {
        dirState.last = now;
        moveFocus(dir);
      }
    } else {
      dirState.dir = null;
    }
    for (const [idx, key] of Object.entries(BUTTON_MAP)) {
      const down = buttonDown(pad, Number(idx));
      if (down && !pressedPrev[key]) {
        pressedPrev[key] = true;
        handleButton(key);
      } else if (!down) {
        pressedPrev[key] = false;
      }
    }
  }

  function onFocusIn(event) {
    const prev = previousFocus;
    if (prev && prev !== event.target) prev.classList.remove('is-focused');
    if (event.target && event.target.classList) event.target.classList.add('is-focused');
    previousFocus = event.target;
  }

  window.addEventListener('keydown', onKeyDown);
  document.addEventListener('focusin', onFocusIn);
  const timer = window.setInterval(poll, 35);

  return {
    focusFirst,
    focusScope: focusFirst,
    moveFocus,
    focusSearch,
    getGamepadName: () => gamepadName,
    refresh: () => poll(),
    stop: () => {
      window.removeEventListener('keydown', onKeyDown);
      document.removeEventListener('focusin', onFocusIn);
      window.clearInterval(timer);
    },
  };
}
