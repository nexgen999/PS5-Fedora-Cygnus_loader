// Pont entre l'interface et le backend.
// Dans Tauri : commandes et événements réels (Rust).
// Dans un navigateur en développement : pont de démonstration local.

import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

export const isTauri = typeof window !== 'undefined' && !!window.__TAURI_INTERNALS__;

let demo = null;
let bridgeKind = 'none';

export async function initBridge() {
  if (isTauri) {
    bridgeKind = 'tauri';
    return { kind: 'tauri', demo: false };
  }
  if (import.meta.env.DEV) {
    const mod = await import('./demo.js');
    demo = mod.createDemoBridge();
    bridgeKind = 'demo';
    return { kind: 'demo', demo: true };
  }
  bridgeKind = 'browser';
  return { kind: 'browser', demo: false };
}

export function getBridgeKind() { return bridgeKind; }

export function cmd(name, args = {}) {
  if (bridgeKind === 'tauri') return invoke(name, args);
  if (demo) return demo.invoke(name, args);
  return Promise.reject(new Error('Interface ouverte hors de l’application Tauri. Lance Cygnus Loader pour utiliser le catalogue.'));
}

export function onEvent(name, callback) {
  if (bridgeKind === 'tauri') return listen(name, (event) => callback(event.payload));
  if (demo) return Promise.resolve(demo.listen(name, callback));
  return Promise.resolve(() => {});
}

export async function setFullscreenFlag(value) {
  if (!isTauri) {
    try {
      if (value) {
        if (!document.fullscreenElement) await document.documentElement.requestFullscreen();
      } else if (document.fullscreenElement) {
        await document.exitFullscreen();
      }
      return !!document.fullscreenElement;
    } catch {
      return false;
    }
  }
  const { getCurrentWindow } = await import('@tauri-apps/api/window');
  const win = getCurrentWindow();
  await win.setFullscreen(value);
  return value;
}

export async function pickFolder(defaultPath) {
  if (!isTauri) return null;
  const { open } = await import('@tauri-apps/plugin-dialog');
  const result = await open({ directory: true, multiple: false, defaultPath: defaultPath || undefined });
  if (Array.isArray(result)) return result[0] || null;
  return result || null;
}
