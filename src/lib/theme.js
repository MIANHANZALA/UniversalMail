// Colour mode (System / Light / Dark) and animations switch, matching Prop Firm Studios Graphite.
// Both are set on <html> before first paint by public/theme-init.js, then kept in sync here.

export const MODES = ['system', 'light', 'dark'];
export const MODE_KEY = 'lm-mode';
export const MOTION_KEY = 'lm-motion';
export const DEFAULT_MODE = 'light';

const systemPrefers = (q) => {
  try {
    return window.matchMedia(q).matches;
  } catch {
    return false;
  }
};

export function readModeChoice() {
  if (typeof document === 'undefined') return DEFAULT_MODE;
  const c = document.documentElement.dataset.modeChoice;
  return MODES.includes(c) ? c : DEFAULT_MODE;
}

export function readResolvedMode() {
  if (typeof document === 'undefined') return DEFAULT_MODE;
  return document.documentElement.dataset.mode === 'dark' ? 'dark' : 'light';
}

export function applyMode(choice) {
  if (typeof document === 'undefined') return 'light';
  const c = MODES.includes(choice) ? choice : DEFAULT_MODE;
  const resolved = c === 'system' ? (systemPrefers('(prefers-color-scheme: dark)') ? 'dark' : 'light') : c;
  const d = document.documentElement;
  d.dataset.modeChoice = c;
  d.dataset.mode = resolved;
  d.classList.toggle('dark', resolved === 'dark');
  try {
    localStorage.setItem(MODE_KEY, c);
  } catch {
    // ignore storage blocks
  }
  window.dispatchEvent(new Event('lm:mode'));
  return resolved;
}

export const motionOn = () =>
  typeof document === 'undefined' ? true : document.documentElement.dataset.motion !== 'off';

export function applyMotion(on) {
  if (typeof document === 'undefined') return;
  document.documentElement.dataset.motion = on ? 'on' : 'off';
  try {
    localStorage.setItem(MOTION_KEY, on ? 'on' : 'off');
  } catch {
    // ignore
  }
  window.dispatchEvent(new Event('lm:motion'));
}

export function onThemeChange(fn) {
  window.addEventListener('lm:mode', fn);
  window.addEventListener('lm:motion', fn);
  const mq = window.matchMedia('(prefers-color-scheme: dark)');
  const follow = () => {
    if (readModeChoice() === 'system') applyMode('system');
  };
  mq.addEventListener('change', follow);
  return () => {
    window.removeEventListener('lm:mode', fn);
    window.removeEventListener('lm:motion', fn);
    mq.removeEventListener('change', follow);
  };
}
