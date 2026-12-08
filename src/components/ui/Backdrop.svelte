<script>
  import { onMount } from 'svelte';
  import { motionOn, onThemeChange } from '$lib/theme.js';

  let canvasEl = $state(null);

  onMount(() => {
    const canvas = canvasEl;
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    const mouse = { x: null, y: null };
    let width = 0;
    let height = 0;
    let nodes = [];
    let raf = 0;
    let rgb = '58 58 66';

    const readColor = () => {
      rgb = getComputedStyle(document.documentElement).getPropertyValue('--g-net').trim() || '58 58 66';
    };

    const resize = () => {
      width = window.innerWidth;
      height = window.innerHeight;
      canvas.width = Math.round(width * dpr);
      canvas.height = Math.round(height * dpr);
      canvas.style.width = `${width}px`;
      canvas.style.height = `${height}px`;
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      const count = Math.min(38, Math.max(18, Math.floor((width * height) / 42000)));
      nodes = Array.from({ length: count }, () => {
        const x = Math.random() * width;
        const y = Math.random() * height;
        return {
          x,
          y,
          hx: x,
          hy: y,
          vx: 0,
          vy: 0,
          dx: (Math.random() - 0.5) * 9,
          dy: (Math.random() - 0.5) * 9,
          r: Math.random() * 1.1 + 0.7
        };
      });
    };

    const step = (dt) => {
      for (const p of nodes) {
        p.hx += p.dx * dt;
        p.hy += p.dy * dt;
        if (p.hx < -20) p.hx += width + 40;
        if (p.hx > width + 20) p.hx -= width + 40;
        if (p.hy < -20) p.hy += height + 40;
        if (p.hy > height + 20) p.hy -= height + 40;
        if (Math.abs(p.hx - p.x) > width * 0.6 || Math.abs(p.hy - p.y) > height * 0.6) {
          p.x = p.hx;
          p.y = p.hy;
        }
        p.vx += ((p.hx - p.x) * 1.6 - p.vx * 2.4) * dt;
        p.vy += ((p.hy - p.y) * 1.6 - p.vy * 2.4) * dt;
        if (mouse.x !== null) {
          const mx = mouse.x - p.x;
          const my = mouse.y - p.y;
          const d = Math.hypot(mx, my);
          if (d < 220 && d > 26) {
            const s = (1 - d / 220) * 2.4;
            p.vx += mx * s * dt;
            p.vy += my * s * dt;
          }
        }
        p.x += p.vx * dt;
        p.y += p.vy * dt;
      }
    };

    const draw = () => {
      ctx.clearRect(0, 0, width, height);
      for (let i = 0; i < nodes.length; i++) {
        const p = nodes[i];
        for (let j = i + 1; j < nodes.length; j++) {
          const q = nodes[j];
          const dist = Math.hypot(p.x - q.x, p.y - q.y);
          if (dist < 150) {
            ctx.strokeStyle = `rgb(${rgb} / ${0.11 * (1 - dist / 150)})`;
            ctx.lineWidth = 1;
            ctx.beginPath();
            ctx.moveTo(p.x, p.y);
            ctx.lineTo(q.x, q.y);
            ctx.stroke();
          }
        }
        if (mouse.x !== null) {
          const md = Math.hypot(p.x - mouse.x, p.y - mouse.y);
          if (md < 180) {
            ctx.strokeStyle = `rgb(${rgb} / ${0.2 * (1 - md / 180)})`;
            ctx.beginPath();
            ctx.moveTo(p.x, p.y);
            ctx.lineTo(mouse.x, mouse.y);
            ctx.stroke();
          }
        }
        ctx.fillStyle = `rgb(${rgb} / 0.32)`;
        ctx.beginPath();
        ctx.arc(p.x, p.y, p.r, 0, Math.PI * 2);
        ctx.fill();
      }
    };

    let last = 0;
    const loop = (now) => {
      const dt = Math.min(0.05, (now - (last || now)) / 1000);
      last = now;
      step(dt);
      draw();
      raf = requestAnimationFrame(loop);
    };

    const start = () => {
      cancelAnimationFrame(raf);
      readColor();
      last = 0;
      if (motionOn() && !document.hidden) raf = requestAnimationFrame(loop);
      else draw();
    };

    const onMove = (e) => {
      mouse.x = e.clientX;
      mouse.y = e.clientY;
    };
    const onLeave = () => {
      mouse.x = null;
      mouse.y = null;
    };
    const onResize = () => {
      resize();
      start();
    };

    resize();
    start();
    const off = onThemeChange(start);
    window.addEventListener('resize', onResize);
    window.addEventListener('pointermove', onMove, { passive: true });
    document.addEventListener('pointerleave', onLeave);
    document.addEventListener('visibilitychange', start);

    return () => {
      cancelAnimationFrame(raf);
      off();
      window.removeEventListener('resize', onResize);
      window.removeEventListener('pointermove', onMove);
      document.removeEventListener('pointerleave', onLeave);
      document.removeEventListener('visibilitychange', start);
    };
  });
</script>

<div aria-hidden="true" class="pointer-events-none fixed inset-0 z-0 overflow-hidden">
  <span
    class="absolute -bottom-[45vh] -left-[25vw] size-[95vw] rounded-full [animation:drift-a_46s_ease-in-out_infinite_alternate] max-md:[animation:none]"
    style="background: radial-gradient(closest-side, var(--g-f1), transparent)"
  ></span>
  <span
    class="absolute -top-[40vh] -right-[30vw] size-[90vw] rounded-full [animation:drift-b_58s_ease-in-out_infinite_alternate] max-md:[animation:none]"
    style="background: radial-gradient(closest-side, var(--g-f2), transparent)"
  ></span>
  <span
    class="absolute top-[30vh] left-[30vw] size-[50vw] rounded-full [animation:drift-c_38s_ease-in-out_infinite_alternate] max-md:[animation:none]"
    style="background: radial-gradient(closest-side, var(--g-f3), transparent)"
  ></span>
  <span
    class="absolute inset-0"
    style="
      background-image: linear-gradient(var(--g-grid) 1px, transparent 1px), linear-gradient(90deg, var(--g-grid) 1px, transparent 1px);
      background-size: 72px 72px;
      background-position: center top;
      mask-image: radial-gradient(ellipse 85% 70% at 50% 40%, #000 20%, transparent 100%);
      -webkit-mask-image: radial-gradient(ellipse 85% 70% at 50% 40%, #000 20%, transparent 100%);
    "
  ></span>
  <canvas bind:this={canvasEl} class="absolute inset-0"></canvas>
  <span
    class="absolute inset-0 mix-blend-overlay"
    style="
      opacity: var(--g-grain);
      background-image: url(&quot;data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='120' height='120'%3E%3Cfilter id='n'%3E%3CfeTurbulence type='fractalNoise' baseFrequency='0.85' numOctaves='2' stitchTiles='stitch'/%3E%3C/filter%3E%3Crect width='120' height='120' filter='url(%23n)'/%3E%3C/svg%3E&quot;);
    "
  ></span>
</div>
