/*
 * Graphite interaction layer:
 *  - Surface light: every glass surface (.card, .glass, [data-light]) gets --px/--py and --hl-on.
 *  - Reveals: [data-reveal] elements rise out of a soft blur when entering the viewport.
 *  - Tilt: [data-tilt] cards lean towards the pointer in 3D.
 *  - Magnetic: [data-magnetic] buttons drift slightly towards the pointer.
 */
import { motionOn } from './theme.js';

const SURFACES = '.card, .glass, [data-light]';
const NEAR = 240;

export function installFx() {
  const html = document.documentElement;
  html.classList.add('fx');
  const fine = window.matchMedia('(hover: hover) and (pointer: fine)').matches;

  const reveal = new IntersectionObserver(
    (entries) => {
      for (const e of entries) {
        if (!e.isIntersecting) continue;
        e.target.classList.add('is-visible');
        reveal.unobserve(e.target);
      }
    },
    { rootMargin: '0px 0px -4% 0px', threshold: 0.04 }
  );

  const onScreen = new Set();
  const surfaceIo = new IntersectionObserver((entries) => {
    for (const e of entries) {
      if (e.isIntersecting) onScreen.add(e.target);
      else onScreen.delete(e.target);
    }
  });

  const scan = (root) => {
    if (!(root instanceof Element)) return;
    if (root.matches('[data-reveal]') && !root.classList.contains('is-visible')) reveal.observe(root);
    if (root.matches(SURFACES)) surfaceIo.observe(root);
    root.querySelectorAll('[data-reveal]:not(.is-visible)').forEach((n) => reveal.observe(n));
    root.querySelectorAll(SURFACES).forEach((n) => surfaceIo.observe(n));
  };
  scan(document.body);

  const mo = new MutationObserver((records) => {
    for (const r of records) {
      r.addedNodes.forEach(scan);
      r.removedNodes.forEach((node) => {
        if (!(node instanceof Element)) return;
        onScreen.delete(node);
        node.querySelectorAll?.(SURFACES).forEach((n) => onScreen.delete(n));
      });
    }
  });
  mo.observe(document.body, { childList: true, subtree: true });

  let frame = 0;
  let magnet = null;
  let tilted = null;
  let last = null;

  const resetMagnet = () => {
    if (magnet) magnet.style.translate = '';
    magnet = null;
  };
  const resetTilt = () => {
    if (!tilted) return;
    tilted.classList.remove('is-tilting');
    tilted.style.setProperty('--rx', '0deg');
    tilted.style.setProperty('--ry', '0deg');
    tilted = null;
  };

  const update = () => {
    frame = 0;
    const e = last;
    if (!e) return;
    for (const el of onScreen) {
      const r = el.getBoundingClientRect();
      const px = e.clientX - r.left;
      const py = e.clientY - r.top;
      const dx = Math.max(r.left - e.clientX, 0, e.clientX - r.right);
      const dy = Math.max(r.top - e.clientY, 0, e.clientY - r.bottom);
      const near = Math.max(0, 1 - Math.hypot(dx, dy) / NEAR);
      el.style.setProperty('--px', `${px.toFixed(0)}px`);
      el.style.setProperty('--py', `${py.toFixed(0)}px`);
      el.style.setProperty('--hl-on', (0.2 + near * 0.8).toFixed(2));
    }
    if (!motionOn()) {
      resetMagnet();
      resetTilt();
      return;
    }
    const target = e.target instanceof Element ? e.target : null;
    const nextMagnet = target?.closest('[data-magnetic]') ?? null;
    if (magnet && magnet !== nextMagnet) resetMagnet();
    magnet = nextMagnet;
    if (magnet) {
      const r = magnet.getBoundingClientRect();
      const x = e.clientX - (r.left + r.width / 2);
      const y = e.clientY - (r.top + r.height / 2);
      magnet.style.translate = `${(x * 0.16).toFixed(1)}px ${(y * 0.24).toFixed(1)}px`;
    }
    const nextTilt = target?.closest('[data-tilt]') ?? null;
    if (tilted && tilted !== nextTilt) resetTilt();
    tilted = nextTilt;
    if (tilted) {
      const r = tilted.getBoundingClientRect();
      const px = (e.clientX - r.left) / r.width - 0.5;
      const py = (e.clientY - r.top) / r.height - 0.5;
      tilted.classList.add('is-tilting');
      tilted.style.setProperty('--rx', `${(-py * 5).toFixed(2)}deg`);
      tilted.style.setProperty('--ry', `${(px * 7).toFixed(2)}deg`);
    }
  };

  const onMove = (e) => {
    last = e;
    if (!frame) frame = requestAnimationFrame(update);
  };
  const onLeave = () => {
    last = null;
    resetMagnet();
    resetTilt();
    for (const el of onScreen) el.style.setProperty('--hl-on', '0.2');
  };
  const onScroll = () => {
    if (last && !frame) frame = requestAnimationFrame(update);
  };

  if (fine) {
    document.addEventListener('pointermove', onMove, { passive: true });
    document.addEventListener('pointerleave', onLeave);
    window.addEventListener('scroll', onScroll, { passive: true, capture: true });
  }

  return () => {
    cancelAnimationFrame(frame);
    reveal.disconnect();
    surfaceIo.disconnect();
    mo.disconnect();
    document.removeEventListener('pointermove', onMove);
    document.removeEventListener('pointerleave', onLeave);
    window.removeEventListener('scroll', onScroll, { capture: true });
    html.classList.remove('fx');
  };
}
