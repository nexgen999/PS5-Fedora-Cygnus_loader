import en from './locales/en.json';

const modules = import.meta.glob('./locales/*.json', { eager: true, import: 'default' });
const dictionaries = {};
for (const [path, data] of Object.entries(modules)) {
  const code = path.split('/').pop().replace('.json', '');
  dictionaries[code] = data;
}
dictionaries.en = en;

export const LANGUAGES = [
  { code: 'en', name: 'English' },
  { code: 'fr', name: 'Français' },
  { code: 'es', name: 'Español' },
  { code: 'de', name: 'Deutsch' },
  { code: 'it', name: 'Italiano' },
  { code: 'pt-BR', name: 'Português (Brasil)' },
  { code: 'es-AR', name: 'Español (Argentina)' },
  { code: 'ru', name: 'Русский' },
  { code: 'zh', name: '中文' },
  { code: 'ja', name: '日本語' },
  { code: 'ar', name: 'العربية' },
  { code: 'tr', name: 'Türkçe' },
  { code: 'ar-MA', name: 'العربية (Maroc)' },
];

const RTL = new Set(['ar', 'ar-MA']);
const LOCALE_TAGS = {
  en: 'en-GB', fr: 'fr-FR', es: 'es-ES', de: 'de-DE', it: 'it-IT', 'pt-BR': 'pt-BR',
  'es-AR': 'es-AR', ru: 'ru-RU', zh: 'zh-CN', ja: 'ja-JP', ar: 'ar', tr: 'tr-TR', 'ar-MA': 'ar-MA',
};

let active = 'en';

export function detectLanguage(pref) {
  if (pref && pref !== 'auto' && dictionaries[pref]) return pref;
  if (pref && pref !== 'auto') {
    const match = LANGUAGES.find((l) => l.code.toLowerCase() === String(pref).toLowerCase());
    if (match) return match.code;
  }
  const nav = typeof navigator !== 'undefined' ? navigator : { languages: [], language: 'en' };
  const list = [...(nav.languages || []), nav.language].filter(Boolean);
  for (const raw of list) {
    const tag = String(raw);
    if (dictionaries[tag]) return tag;
    const low = tag.toLowerCase();
    if (low.startsWith('ar-ma')) return 'ar-MA';
    if (low.startsWith('pt')) return 'pt-BR';
    if (low.startsWith('es-ar') || low.startsWith('es-419')) return 'es-AR';
    const base = low.split('-')[0];
    if (dictionaries[base]) return base;
  }
  return 'en';
}

export function setLanguage(pref) {
  active = detectLanguage(pref);
  if (typeof document !== 'undefined') {
    document.documentElement.lang = active;
    document.documentElement.dir = RTL.has(active) ? 'rtl' : 'ltr';
  }
  return active;
}

export function getLanguage() { return active; }
export function localeTag() { return LOCALE_TAGS[active] || active; }
export function isRtl() { return RTL.has(active); }

export function t(key, vars) {
  const dict = dictionaries[active] || dictionaries.en;
  let text = dict[key];
  if (text === undefined) text = dictionaries.en[key];
  if (text === undefined) text = key;
  if (vars) {
    text = String(text).replace(/\{(\w+)\}/g, (_, name) => (vars[name] !== undefined && vars[name] !== null ? String(vars[name]) : `{${name}}`));
  }
  return text;
}

export function hasKey(key) {
  return (dictionaries[active] && key in dictionaries[active]) || key in dictionaries.en;
}

export function numberLocale() { return localeTag(); }

export function formatNumber(value, options = {}) {
  try {
    return new Intl.NumberFormat(localeTag(), options).format(value);
  } catch {
    return String(value);
  }
}

export function languageName(code) {
  const found = LANGUAGES.find((l) => l.code === code);
  return found ? found.name : code;
}
