<script>
  import { store } from '$lib/store.svelte.js';
  import { api } from '$lib/api.js';

  let { html = '', paperMode = false } = $props();

  let hostEl = $state(null);
  let shadow = null;

  $effect(() => {
    if (!hostEl) return;
    if (!shadow) {
      shadow = hostEl.attachShadow({ mode: 'open' });
      shadow.addEventListener('click', (e) => {
        const anchor = e.target?.closest?.('a');
        if (!anchor) return;
        e.preventDefault();
        const href = anchor.getAttribute('href') || '';
        if (href.startsWith('https://') || href.startsWith('http://') || href.startsWith('mailto:')) {
          void api.openExternal(href).catch(() => {});
        }
      });
    }

    const isLight = paperMode || store.settings.theme === 'light';
    const bg = paperMode ? '#ffffff' : 'transparent';
    const fg = isLight ? '#0a0a0b' : '#ededed';
    const muted = isLight ? '#56565d' : '#afafb5';
    const link = isLight ? '#0a6fe0' : '#52a8ff';
    const codeBg = isLight ? 'rgba(10,10,12,0.05)' : 'rgba(255,255,255,0.07)';
    const pad = paperMode ? '20px 24px' : '2px 0';
    const rad = paperMode ? '14px' : '0';

    shadow.innerHTML = `
      <style>
        :host { display: block; width: 100%; }
        .lm-mail-root {
          background: ${bg};
          color: ${fg};
          padding: ${pad};
          border-radius: ${rad};
          font-family: "Geist Sans", "Geist", -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif;
          font-size: 14.5px;
          line-height: 1.68;
          word-break: break-word;
          overflow-x: auto;
        }
        p { margin: 0 0 12px 0; }
        p:last-child { margin-bottom: 0; }
        a { color: ${link}; text-decoration: underline; text-underline-offset: 2px; }
        ul, ol { margin: 0 0 12px 0; padding-left: 22px; }
        li { margin-bottom: 4px; }
        blockquote {
          border-left: 2px solid ${muted};
          margin: 12px 0;
          padding-left: 14px;
          color: ${muted};
        }
        pre, code {
          font-family: "Geist Mono", Consolas, monospace;
          background: ${codeBg};
          border-radius: 6px;
          font-size: 13px;
        }
        code { padding: 2px 6px; }
        pre { padding: 12px 14px; overflow-x: auto; }
        img { max-width: 100%; height: auto; border-radius: 8px; }
        img[data-umail-blocked="1"] {
          display: inline-flex;
          width: 28px;
          height: 28px;
          border: 1px dashed rgba(10, 10, 12, 0.25);
          border-radius: 6px;
          background: rgba(10, 10, 12, 0.04);
          vertical-align: middle;
        }
        table { max-width: 100%; border-collapse: collapse; }
      </style>
      <div class="lm-mail-root">${html || ''}</div>
    `;
  });
</script>

<div bind:this={hostEl} class="w-full min-w-0"></div>
