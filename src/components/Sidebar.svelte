<script>
  import { store } from '$lib/store.svelte.js';
  import { api } from '$lib/api.js';
  import {
    AlertTriangle,
    Archive,
    Calendar,
    Clock,
    FileEdit,
    Inbox,
    Layers,
    RefreshCw,
    Send,
    Star,
    Trash2
  } from 'lucide-svelte';

  const folders = [
    { id: 'inbox', label: 'Inbox', icon: Inbox },
    { id: 'starred', label: 'Starred', icon: Star },
    { id: 'snoozed', label: 'Snoozed', icon: Clock },
    { id: 'sent', label: 'Sent', icon: Send },
    { id: 'drafts', label: 'Drafts', icon: FileEdit },
    { id: 'archive', label: 'Archive', icon: Archive },
    { id: 'spam', label: 'Spam', icon: AlertTriangle },
    { id: 'trash', label: 'Trash', icon: Trash2 }
  ];

  const providerMeta = {
    google: { label: 'Gmail', color: '#EA4335' },
    apple: { label: 'iCloud', color: '#0a6fe0' },
    outlook: { label: 'Outlook', color: '#0EA5E9' },
    hostinger: { label: 'Hostinger', color: '#8347c1' },
    zoho: { label: 'Zoho', color: '#b07a00' },
    privateemail: { label: 'PrivateEmail', color: '#d9621a' },
    custom: { label: 'IMAP', color: '#6b6b73' }
  };

  let rootEl = $state(null);
  let thumb = $state(null);
  let syncingAll = $state(false);

  $effect(() => {
    const root = rootEl;
    const _vm = store.viewMode;
    const _af = store.activeFolder;
    if (!root) return;
    const place = () => {
      const el = root.querySelector('[data-nav-on="true"]');
      if (el) thumb = { y: el.offsetTop, h: el.offsetHeight };
      else thumb = null;
    };
    place();
    if (typeof ResizeObserver === 'undefined') return;
    const ro = new ResizeObserver(place);
    ro.observe(root);
    return () => ro.disconnect();
  });

  async function handleSyncAll() {
    syncingAll = true;
    try {
      await api.syncAll();
      store.showToast('Syncing all connected mailboxes');
    } catch (e) {
      store.showToast(e.message);
    } finally {
      setTimeout(() => (syncingAll = false), 900);
    }
  }

  function toggleProvider(providerId) {
    store.providerFilter = store.providerFilter === providerId ? 'all' : providerId;
    void store.fetchMessages(0, false);
  }

  const sparkPath = $derived.by(() => {
    const values = (store.stats.dailyActivity || []).map((d) => d.count);
    if (values.length < 2) return null;
    const max = Math.max(1, ...values);
    const w = 100;
    const h = 28;
    const pts = values.map((v, i) => [(i / (values.length - 1)) * w, h - 3 - (v / max) * (h - 7)]);
    const line = pts.map(([x, y], i) => `${i ? 'L' : 'M'}${x.toFixed(1)} ${y.toFixed(1)}`).join(' ');
    const last = pts[pts.length - 1];
    return { line, area: `${line} L${w} ${h} L0 ${h} Z`, lastX: last[0], lastY: last[1] };
  });
</script>

<aside
  style={`width: ${store.sidebarWidth}px; min-width: 196px; max-width: 340px;`}
  class="glass shrink-0 rounded-[24px] overflow-hidden flex flex-col select-none"
>
  <div bind:this={rootEl} class="relative flex h-full flex-col px-3 py-4 overflow-y-auto no-scrollbar">
    <!-- Gliding active nav thumb (matching Sidebar.jsx) -->
    {#if thumb}
      <span
        aria-hidden="true"
        class="absolute right-3 left-3 z-0 rounded-xl border border-[var(--g-chip-border)] bg-bg shadow-[inset_0_1px_0_var(--g-rim),0_6px_18px_-6px_rgb(0_0_0/0.2)] transition-[transform,height] duration-500 ease-brand"
        style={`top: 0; height: ${thumb.h}px; transform: translateY(${thumb.y}px);`}
      >
        <span class="absolute top-2 bottom-2 -left-px w-[3px] rounded-r-full bg-fg"></span>
      </span>
    {/if}

    <p class="mb-1.5 px-3 text-[12px] font-medium text-fg-3">Mailboxes</p>
    <nav aria-label="Mail folders" class="space-y-0.5">
      <button
        type="button"
        data-nav-on={store.viewMode === 'unified' && store.activeFolder === 'inbox' ? 'true' : undefined}
        onclick={() => store.selectUnified()}
        class="group relative z-10 flex h-9 w-full items-center gap-3 rounded-xl px-3 text-[13.5px] font-medium transition-colors duration-300 ease-brand cursor-pointer {store.viewMode ===
          'unified' && store.activeFolder === 'inbox'
          ? 'text-fg font-semibold'
          : 'text-fg-2 hover:bg-[var(--g-ghost-hover)] hover:text-fg'}"
      >
        <Layers class="size-4 transition-transform duration-300 ease-brand group-hover:scale-110 {store.viewMode === 'unified' && store.activeFolder === 'inbox' ? 'text-fg' : 'text-fg-3 group-hover:text-fg-2'}" />
        <span>Unified Inbox</span>
        {#if store.stats.totalUnread > 0}
          <span
            class="ml-auto min-w-6 rounded-full px-1.5 text-center font-mono text-[10.5px] leading-5 tabular-nums transition-colors {store.viewMode ===
              'unified' && store.activeFolder === 'inbox'
              ? 'bg-fg text-bg'
              : 'text-fg-3 group-hover:text-fg-2'}"
          >
            {store.stats.totalUnread}
          </span>
        {/if}
      </button>

      <button
        type="button"
        data-nav-on={store.viewMode === 'calendar' ? 'true' : undefined}
        onclick={() => store.openCalendar()}
        class="group relative z-10 flex h-9 w-full items-center gap-3 rounded-xl px-3 text-[13.5px] font-medium transition-colors duration-300 ease-brand cursor-pointer {store.viewMode ===
        'calendar'
          ? 'text-fg font-semibold'
          : 'text-fg-2 hover:bg-[var(--g-ghost-hover)] hover:text-fg'}"
      >
        <Calendar class="size-4 transition-transform duration-300 ease-brand group-hover:scale-110 {store.viewMode === 'calendar' ? 'text-fg' : 'text-fg-3 group-hover:text-fg-2'}" />
        <span>Unified Calendar</span>
        {#if store.calendarEvents.length > 0}
          <span
            class="ml-auto min-w-6 rounded-full px-1.5 text-center font-mono text-[10.5px] leading-5 tabular-nums transition-colors {store.viewMode ===
            'calendar'
              ? 'bg-fg text-bg'
              : 'text-fg-3 group-hover:text-fg-2'}"
          >
            {store.calendarEvents.length}
          </span>
        {/if}
      </button>

      {#each folders as f (f.id)}
        {@const Icon = f.icon}
        {@const isActive =
          store.viewMode !== 'calendar' &&
          store.activeFolder === f.id &&
          !(store.viewMode === 'unified' && f.id === 'inbox')}
        {@const count = store.stats.folderCounts?.[f.id] || 0}
        <button
          type="button"
          data-nav-on={isActive ? 'true' : undefined}
          onclick={() => store.selectFolder(f.id)}
          class="group relative z-10 flex h-9 w-full items-center gap-3 rounded-xl px-3 text-[13.5px] font-medium transition-colors duration-300 ease-brand cursor-pointer {isActive
            ? 'text-fg font-semibold'
            : 'text-fg-2 hover:bg-[var(--g-ghost-hover)] hover:text-fg'}"
        >
          <Icon class="size-4 transition-transform duration-300 ease-brand group-hover:scale-110 {isActive ? 'text-fg' : 'text-fg-3 group-hover:text-fg-2'}" />
          <span>{f.label}</span>
          {#if count > 0}
            <span
              class="ml-auto min-w-6 rounded-full px-1.5 text-center font-mono text-[10.5px] leading-5 tabular-nums transition-colors {isActive
                ? 'bg-fg text-bg'
                : 'text-fg-3 group-hover:text-fg-2'}"
            >
              {count}
            </span>
          {/if}
        </button>
      {/each}
    </nav>

    {#if store.stats.byProvider && store.stats.byProvider.length > 0}
      <div class="mt-5">
        <p class="mb-1.5 px-3 text-[12px] font-medium text-fg-3">Providers</p>
        <div class="space-y-0.5">
          {#each store.stats.byProvider as bp (bp.provider)}
            {@const meta = providerMeta[bp.provider] || providerMeta.custom}
            {@const active = store.providerFilter === bp.provider}
            <button
              type="button"
              onclick={() => toggleProvider(bp.provider)}
              class="group relative z-10 flex h-8 w-full items-center gap-3 rounded-xl px-3 text-[13px] font-medium transition-colors duration-300 cursor-pointer {active
                ? 'bg-[var(--g-chip-on)] text-fg font-semibold'
                : 'text-fg-2 hover:bg-[var(--g-ghost-hover)] hover:text-fg'}"
            >
              <span class="flex size-4 items-center justify-center">
                <span
                  class="size-2 rounded-full transition-transform duration-300 {active ? 'scale-125' : ''}"
                  style={`background-color: ${meta.color};`}
                ></span>
              </span>
              <span>{meta.label}</span>
              <span class="ml-auto font-mono text-[10.5px] text-fg-3 tabular-nums">{bp.total}</span>
            </button>
          {/each}
        </div>
      </div>
    {/if}

    {#if store.labels && store.labels.length > 0}
      <div class="mt-4">
        <div class="mb-1.5 px-3 flex items-center justify-between">
          <p class="text-[12px] font-medium text-fg-3">Labels</p>
          <button
            type="button"
            onclick={() => (store.showSettingsModal = true)}
            class="text-[11px] text-fg-3 hover:text-fg cursor-pointer"
            title="Manage labels and filter rules"
          >
            + Edit
          </button>
        </div>
        <div class="space-y-0.5">
          {#each store.labels as lbl (lbl.id)}
            {@const active = store.labelFilter === lbl.id}
            <button
              type="button"
              onclick={() => store.selectLabel(lbl.id)}
              class="group relative z-10 flex h-8 w-full items-center gap-3 rounded-xl px-3 text-[13px] font-medium transition-colors duration-300 cursor-pointer {active
                ? 'bg-[var(--g-chip-on)] text-fg font-semibold'
                : 'text-fg-2 hover:bg-[var(--g-ghost-hover)] hover:text-fg'}"
            >
              <span class="flex size-4 items-center justify-center">
                <span class="size-2.5 rounded-sm" style={`background-color: ${lbl.color};`}></span>
              </span>
              <span class="truncate">{lbl.name}</span>
              {#if lbl.count > 0}
                <span class="ml-auto font-mono text-[10.5px] text-fg-3 tabular-nums">{lbl.count}</span>
              {/if}
            </button>
          {/each}
        </div>
      </div>
    {/if}

    <div class="mt-auto space-y-3 pt-6">
      <div class="card rounded-2xl p-3.5 space-y-2.5">
        <div class="flex items-center justify-between gap-2">
          <div>
            <p class="text-[12px] font-semibold text-fg">7-day mail flow</p>
            <p class="text-[11px] text-fg-3 tabular-nums">{store.stats.totalMessages} stored locally</p>
          </div>
          <button
            type="button"
            onclick={handleSyncAll}
            title="Sync all accounts now"
            class="flex size-7 items-center justify-center rounded-full border border-line bg-bg/60 text-fg-2 hover:border-[var(--g-ghost-border)] hover:text-fg cursor-pointer transition-colors"
          >
            <RefreshCw class="size-3.5 {syncingAll ? 'animate-spin text-fg' : ''}" />
          </button>
        </div>

        {#if sparkPath}
          <svg viewBox="0 0 100 28" preserveAspectRatio="none" class="h-[28px] w-full overflow-visible" aria-hidden="true">
            <defs>
              <linearGradient id="lm-spark-grad" x1="0" y1="0" x2="0" y2="1">
                <stop offset="0%" stop-color="var(--g-fg)" stop-opacity="0.18" />
                <stop offset="100%" stop-color="var(--g-fg)" stop-opacity="0" />
              </linearGradient>
            </defs>
            <path d={sparkPath.area} fill="url(#lm-spark-grad)" />
            <path
              d={sparkPath.line}
              fill="none"
              stroke="var(--g-fg)"
              stroke-width="1.5"
              stroke-linecap="round"
              stroke-linejoin="round"
              vector-effect="non-scaling-stroke"
            />
            <circle cx={sparkPath.lastX} cy={sparkPath.lastY} r="2.2" fill="var(--g-fg)" />
          </svg>
        {/if}

        <dl class="pt-1 border-t border-line space-y-1 text-[11.5px] text-fg-2">
          <div class="flex items-center justify-between">
            <dt>Compose</dt>
            <dd><kbd class="rounded-md border border-line-2 bg-bg/70 px-1.5 font-mono text-[10px] leading-4 text-fg-2">C</kbd></dd>
          </div>
          <div class="flex items-center justify-between">
            <dt>Command menu</dt>
            <dd><kbd class="rounded-md border border-line-2 bg-bg/70 px-1.5 font-mono text-[10px] leading-4 text-fg-2">Ctrl K</kbd></dd>
          </div>
        </dl>
      </div>

      <p class="flex items-center gap-2 px-1 text-[11px] text-fg-3 tabular-nums">
        <span class="relative flex size-2">
          <span class="absolute inset-0 rounded-full bg-[var(--st-done)] motion-safe:animate-[ping_2.4s_var(--ease-brand)_infinite]"></span>
          <span class="relative size-2 rounded-full bg-[var(--st-done)]"></span>
        </span>
        <span>Local vault · {store.memoryMb} MB</span>
      </p>
    </div>
  </div>
</aside>
