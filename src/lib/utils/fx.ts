const SURFACES = '.card, .glass, [data-light]';
const NEAR = 240;

export function motionOn(): boolean {
  if (typeof document === 'undefined') return false;
  return document.documentElement.dataset.motion !== 'off';
}

export function installFx(): () => void {
  if (typeof window === 'undefined' || typeof document === 'undefined') {
    return () => {};
  }

  const html = document.documentElement;
  html.classList.add('fx');

  const fine =
    typeof window.matchMedia === 'function'
      ? window.matchMedia('(hover: hover) and (pointer: fine)').matches
      : false;

  const onScreen = new Set<Element>();
  const surfaceIo =
    typeof IntersectionObserver !== 'undefined'
      ? new IntersectionObserver((entries) => {
          for (const e of entries) {
            if (e.isIntersecting) onScreen.add(e.target);
            else onScreen.delete(e.target);
          }
        })
      : null;

  const scan = (root: Node) => {
    if (!(root instanceof Element)) return;
    if (surfaceIo && root.matches(SURFACES)) surfaceIo.observe(root);
    if (surfaceIo) {
      root.querySelectorAll(SURFACES).forEach((n) => surfaceIo.observe(n));
    }
  };

  if (document.body) {
    scan(document.body);
  }

  const mo =
    typeof MutationObserver !== 'undefined' && document.body
      ? new MutationObserver((records) => {
          for (const r of records) {
            r.addedNodes.forEach(scan);
            r.removedNodes.forEach((node) => {
              if (!(node instanceof Element)) return;
              onScreen.delete(node);
              node.querySelectorAll?.(SURFACES).forEach((n) => onScreen.delete(n));
            });
          }
        })
      : null;

  if (mo && document.body) {
    mo.observe(document.body, { childList: true, subtree: true });
  }

  let frame = 0;
  let magnet: HTMLElement | null = null;
  let last: PointerEvent | null = null;

  const resetMagnet = () => {
    if (magnet) magnet.style.translate = '';
    magnet = null;
  };

  const resetHighlights = () => {
    for (const el of onScreen) {
      (el as HTMLElement).style.setProperty('--hl-on', '0.2');
    }
  };

  const update = () => {
    frame = 0;
    const e = last;
    if (!e || document.hidden || !motionOn()) {
      resetMagnet();
      return;
    }

    for (const el of onScreen) {
      const r = el.getBoundingClientRect();
      const px = e.clientX - r.left;
      const py = e.clientY - r.top;
      const dx = Math.max(r.left - e.clientX, 0, e.clientX - r.right);
      const dy = Math.max(r.top - e.clientY, 0, e.clientY - r.bottom);
      const near = Math.max(0, 1 - Math.hypot(dx, dy) / NEAR);
      const htmlEl = el as HTMLElement;
      htmlEl.style.setProperty('--px', `${px.toFixed(0)}px`);
      htmlEl.style.setProperty('--py', `${py.toFixed(0)}px`);
      htmlEl.style.setProperty('--hl-on', (0.2 + near * 0.8).toFixed(2));
    }

    const target = e.target instanceof Element ? e.target : null;
    const nextMagnet = (target?.closest('[data-magnetic]') as HTMLElement | null) ?? null;
    if (magnet && magnet !== nextMagnet) resetMagnet();
    magnet = nextMagnet;
    if (magnet) {
      const r = magnet.getBoundingClientRect();
      const x = e.clientX - (r.left + r.width / 2);
      const y = e.clientY - (r.top + r.height / 2);
      magnet.style.translate = `${(x * 0.18).toFixed(1)}px ${(y * 0.26).toFixed(1)}px`;
    }
  };

  const onMove = (e: PointerEvent) => {
    if (document.hidden || !motionOn()) return;
    last = e;
    if (!frame && typeof requestAnimationFrame === 'function') {
      frame = requestAnimationFrame(update);
    }
  };

  const onLeave = () => {
    last = null;
    resetMagnet();
    resetHighlights();
  };

  const onTheme = () => {
    if (!motionOn()) {
      last = null;
      resetMagnet();
      resetHighlights();
    }
  };

  const onScroll = () => {
    if (last && !frame && !document.hidden && motionOn() && typeof requestAnimationFrame === 'function') {
      frame = requestAnimationFrame(update);
    }
  };

  if (fine) {
    document.addEventListener('pointermove', onMove, { passive: true });
    document.addEventListener('pointerleave', onLeave);
    window.addEventListener('blur', onLeave);
    window.addEventListener('scroll', onScroll, { passive: true, capture: true });
    window.addEventListener('um:theme', onTheme);
  }

  return () => {
    if (frame && typeof cancelAnimationFrame === 'function') cancelAnimationFrame(frame);
    frame = 0;
    resetMagnet();
    onScreen.clear();
    surfaceIo?.disconnect();
    mo?.disconnect();
    document.removeEventListener('pointermove', onMove);
    document.removeEventListener('pointerleave', onLeave);
    window.removeEventListener('blur', onLeave);
    window.removeEventListener('scroll', onScroll, { capture: true });
    window.removeEventListener('um:theme', onTheme);
    html.classList.remove('fx');
  };
}
