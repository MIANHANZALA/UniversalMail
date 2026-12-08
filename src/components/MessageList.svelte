<script>
  import { store, formatRelativeTime } from '$lib/store.svelte.js';
  import GlassSelect from './ui/GlassSelect.svelte';
  import ProviderIcon from './ui/ProviderIcon.svelte';
  import Segmented from './ui/Segmented.svelte';
  import { Archive, Check, Clock, Mail, Paperclip, Search, Star, Trash2, X } from 'lucide-svelte';

  let listEl = $state(null);
  let scrollTop = $state(0);
  let viewportHeight = $state(640);
  let searchDebounce = null;

  const PROVIDER_COLORS = {
    google: '#EA4335',
    apple: '#0a6fe0',
    outlook: '#0EA5E9',
    hostinger: '#8347c1',
    zoho: '#b07a00',
    privateemail: '#d9621a',
    custom: '#6b6b73'
  };

  function getInitials(name) {
    const parts = String(name || '?').trim().split(/\s+/);
    if (parts.length >= 2) return (parts[0][0] + parts[1][0]).toUpperCase();
    return (parts[0] || '?').slice(0, 2).toUpperCase();
  }

  $effect(() => {
    const el = listEl;
    if (!el || typeof ResizeObserver === 'undefined') return;
    viewportHeight = el.clientHeight || 640;
    const ro = new ResizeObserver((entries) => {
      for (const entry of entries) viewportHeight = entry.contentRect.height || 640;
    });
    ro.observe(el);
    return () => ro.disconnect();
  });

  const rowHeight = $derived(store.settings.compactDensity ? 88 : 106);
  const OVERSCAN = 6;

  const range = $derived.by(() => {
    const total = store.messages.length;
    if (total <= 50) return { start: 0, end: total, topPad: 0, bottomPad: 0 };
    const start = Math.max(0, Math.floor(scrollTop / rowHeight) - OVERSCAN);
    const visibleCount = Math.ceil(viewportHeight / rowHeight) + OVERSCAN * 2;
    const end = Math.min(total, start + visibleCount);
    return {
      start,
      end,
      topPad: start * rowHeight,
      bottomPad: (total - end) * rowHeight
    };
  });

  const visibleMessages = $derived(
    store.messages.length <= 50 ? store.messages : store.messages.slice(range.start, range.end)
  );

  function handleScroll(e) {
    const el = e.currentTarget;
    scrollTop = el.scrollTop;
    if (store.hasMore && !store.loadingMore && el.scrollTop + el.clientHeight >= el.scrollHeight - 280) {
      void store.loadMore();
    }
  }

  function handleSearchInput(val) {
    store.searchQuery = val;
    if (searchDebounce) clearTimeout(searchDebounce);
    searchDebounce = setTimeout(() => {
      void store.fetchMessages(0, false);
    }, 180);
  }

  const filterTab = $derived(
    store.filterUnread
      ? 'unread'
      : store.filterStarred
        ? 'starred'
        : store.filterAttachments
          ? 'files'
          : 'all'
  );

  const splitOptions = [
    { value: 'all', label: 'All' },
    { value: 'primary', label: 'Primary' },
    { value: 'payments', label: 'Payments' },
    { value: 'updates', label: 'Updates' },
    { value: 'promotions', label: 'Promos' },
    { value: 'social', label: 'Social' }
  ];

  function handleSplitChange(cat) {
    store.categoryFilter = cat;
    void store.fetchMessages(0, false);
  }

  const filterOptions = [
    { value: 'all', label: 'All' },
    { value: 'unread', label: 'Unread' },
    { value: 'starred', label: 'Starred' },
    { value: 'files', label: 'Files' }
  ];

  function handleFilterTabChange(tab) {
    store.filterUnread = tab === 'unread';
    store.filterStarred = tab === 'starred';
    store.filterAttachments = tab === 'files';
    void store.fetchMessages(0, false);
  }

  const dateOptions = [
    { value: 'any', label: 'Any time' },
    { value: 'today', label: 'Today' },
    { value: '7d', label: 'Last 7 days' },
    { value: '30d', label: 'Last 30 days' }
  ];

  const headingLabel = $derived.by(() => {
    if (store.viewMode === 'unified') return 'All Inboxes';
    return store.activeFolder.charAt(0).toUpperCase() + store.activeFolder.slice(1);
  });
</script>

<section
  style={`width: ${store.listWidth}px; min-width: 280px; max-width: 560px;`}
  class="glass rounded-[24px] overflow-hidden flex flex-col shrink-0 min-h-0"
>
  <!-- Stream Header -->
  <div class="px-4 pt-4 pb-3 border-b border-line space-y-3 shrink-0">
    <div class="flex items-center justify-between gap-2">
      <div>
        <h1 class="font-display text-[20px] font-bold tracking-[-0.025em] text-fg leading-none">{headingLabel}</h1>
        <p class="text-[12px] text-fg-3 mt-1 tabular-nums">
          {store.totalCount} conversation{store.totalCount === 1 ? '' : 's'}
        </p>
      </div>

      {#if store.selectedIds.length > 0}
        <div class="flex items-center gap-1 px-2.5 py-1 rounded-full border border-[var(--g-chip-border)] bg-bg shadow-card">
          <span class="text-xs font-semibold text-fg mr-1 tabular-nums">{store.selectedIds.length}</span>
          <button
            type="button"
            onclick={() => store.performAction(store.selectedIds, 'archive')}
            title="Archive selected"
            class="p-1 rounded-full hover:bg-[var(--g-ghost-hover)] text-fg cursor-pointer"
          >
            <Archive class="size-3.5" />
          </button>
          <button
            type="button"
            onclick={() => store.performAction(store.selectedIds, 'snooze', 4)}
            title="Snooze 4h"
            class="p-1 rounded-full hover:bg-[var(--g-ghost-hover)] text-fg cursor-pointer"
          >
            <Clock class="size-3.5" />
          </button>
          <button
            type="button"
            onclick={() => store.performAction(store.selectedIds, 'trash')}
            title="Trash selected"
            class="p-1 rounded-full hover:bg-hot/10 text-hot cursor-pointer"
          >
            <Trash2 class="size-3.5" />
          </button>
          <button
            type="button"
            onclick={() => (store.selectedIds = [])}
            title="Clear selection"
            class="p-1 rounded-full hover:bg-[var(--g-ghost-hover)] text-fg-3 cursor-pointer"
          >
            <X class="size-3.5" />
          </button>
        </div>
      {/if}
    </div>

    {#if store.viewMode === 'unified' || store.activeFolder === 'inbox'}
      <div class="flex items-center gap-1 overflow-x-auto no-scrollbar pb-0.5">
        {#each splitOptions as opt (opt.value)}
          <button
            type="button"
            onclick={() => handleSplitChange(opt.value)}
            class="h-7 px-2.5 rounded-full text-[11.5px] font-medium shrink-0 cursor-pointer border transition-colors {store.categoryFilter === opt.value
              ? 'border-[var(--g-chip-border)] bg-fg text-bg font-semibold'
              : 'border-line-2 bg-bg/50 text-fg-2 hover:text-fg hover:bg-[var(--g-ghost-hover)]'}"
          >
            {opt.label}
          </button>
        {/each}
      </div>
    {/if}

    <!-- Search Input (matching FilterBar.jsx) -->
    <div class="group relative">
      <Search class="pointer-events-none absolute top-1/2 left-3.5 z-10 size-3.5 -translate-y-1/2 text-fg-3 transition-colors group-focus-within:text-fg" />
      <input
        id="lm-search-input"
        type="search"
        value={store.searchQuery}
        oninput={(e) => handleSearchInput(e.currentTarget.value)}
        placeholder="Search mail (from:, has:attachment)"
        aria-label="Search mail"
        class="h-9 w-full rounded-full border border-line-2 bg-[var(--g-card)] pr-8 pl-9 text-[13px] text-fg backdrop-blur-md transition-[border-color,box-shadow] duration-300 placeholder:text-fg-3 hover:border-[var(--g-ghost-border)] focus:border-[var(--g-ghost-border)] focus:outline-none [&::-webkit-search-cancel-button]:hidden"
      />
      {#if store.searchQuery}
        <button
          type="button"
          onclick={() => handleSearchInput('')}
          aria-label="Clear search"
          class="absolute top-1/2 right-2.5 z-10 -translate-y-1/2 rounded p-0.5 text-fg-3 transition-colors hover:text-fg cursor-pointer"
        >
          <X class="size-3.5" />
        </button>
      {/if}
    </div>

    <!-- Segmented Filter + Date Select -->
    <div class="flex items-center justify-between gap-2">
      <Segmented
        label="Filter messages"
        size="sm"
        options={filterOptions}
        value={filterTab}
        onchange={handleFilterTabChange}
      />

      <GlassSelect
        compact
        ariaLabel="Date range"
        bind:value={store.dateRange}
        options={dateOptions}
        onchange={() => store.fetchMessages(0, false)}
      />
    </div>
  </div>

  <!-- Conversation Card Stream (TaskCard.jsx style) -->
  <div
    bind:this={listEl}
    onscroll={handleScroll}
    class="flex-1 overflow-y-auto px-3 py-2.5 space-y-2"
  >
    {#if store.messages.length === 0}
      <div class="h-full flex flex-col items-center justify-center p-8 text-center">
        <Mail class="size-8 text-fg-3 mb-2 opacity-60" />
        <p class="text-[13.5px] font-semibold text-fg">No conversations found</p>
        <p class="text-xs text-fg-3 mt-1">Adjust your filter or search terms.</p>
      </div>
    {:else}
      {#if range.topPad > 0}
        <div style={`height: ${range.topPad}px`} aria-hidden="true"></div>
      {/if}

      {#each visibleMessages as msg (msg.id)}
        {@const isSelected = store.selectedMessageId === msg.id}
        {@const isChecked = store.selectedIds.includes(msg.id)}
        {@const railColor = PROVIDER_COLORS[msg.provider] || PROVIDER_COLORS.custom}
        <div
          role="button"
          tabindex="0"
          onclick={() => store.selectMessage(msg)}
          onkeydown={(e) => e.key === 'Enter' && store.selectMessage(msg)}
          class="card group/row relative flex items-start gap-3 rounded-2xl {store.settings.compactDensity
            ? 'py-2.5 pr-3 pl-4'
            : 'py-3 pr-3.5 pl-4'} cursor-pointer transition-[transform,border-color,box-shadow,background-color] duration-300 ease-brand {isSelected
            ? 'border-[var(--g-chip-border)] bg-bg shadow-pop'
            : 'hover:-translate-y-px hover:border-line-2'}"
        >
          <!-- Left priority/provider rail (TaskCard.jsx style) -->
          <span
            aria-hidden="true"
            class="absolute top-3 bottom-3 left-0 w-[3px] rounded-r-full transition-opacity duration-300 {isSelected || msg.isUnread
              ? 'opacity-90'
              : 'opacity-25 group-hover/row:opacity-60'}"
            style={`background-color: ${railColor}; ${isSelected || msg.isUnread ? `box-shadow: 0 0 8px ${railColor};` : ''}`}
          ></span>

          <!-- Interactive Checkbox / Sender Initials -->
          <button
            type="button"
            onclick={(e) => {
              e.stopPropagation();
              store.toggleSelectId(msg.id);
            }}
            aria-label="Select conversation"
            class="relative size-9 rounded-xl flex items-center justify-center text-[11.5px] font-semibold shrink-0 cursor-pointer border transition-all duration-300 {isChecked
              ? 'border-transparent bg-[var(--st-done)] text-white shadow-[0_2px_10px_-2px_var(--st-done)]'
              : 'border-line-2 bg-bg text-fg hover:border-fg-3'}"
          >
            {#if isChecked}
              <Check class="size-4" />
            {:else}
              <span>{getInitials(msg.fromName)}</span>
            {/if}
            <span
              class="absolute -bottom-1 -right-1 size-4 rounded-full bg-bg border border-line-2 flex items-center justify-center shadow-sm"
              title={msg.accountLabel}
            >
              <ProviderIcon provider={msg.provider} size={10} />
            </span>
          </button>

          <!-- Message Content -->
          <div class="min-w-0 flex-1">
            <div class="flex items-center justify-between gap-2">
              <div class="flex items-center gap-1.5 min-w-0">
                {#if msg.isUnread}
                  <span class="size-2 rounded-full bg-fg shrink-0"></span>
                {/if}
                <span class="text-[13.5px] truncate {msg.isUnread ? 'font-semibold text-fg' : 'font-medium text-fg-2'}">
                  {msg.fromName}
                </span>
                {#if msg.threadCount > 1}
                  <span class="px-1.5 py-0.5 rounded-full bg-[var(--g-chip-on)] text-[10px] font-mono font-medium text-fg-2 tabular-nums leading-none">
                    {msg.threadCount}
                  </span>
                {/if}
              </div>

              <div class="flex items-center gap-1.5 shrink-0">
                {#if msg.hasAttachments}
                  <Paperclip class="size-3 text-fg-3" />
                {/if}
                <span class="font-mono text-[11px] text-fg-3 tabular-nums">
                  {formatRelativeTime(msg.internalDate)}
                </span>
              </div>
            </div>

            <div class="text-[13px] truncate mt-0.5 {msg.isUnread ? 'font-semibold text-fg' : 'text-fg-2'}">
              {msg.subject}
            </div>

            <div class="flex items-center justify-between gap-2 mt-0.5">
              <p class="text-[12px] text-fg-3 truncate">{msg.snippet}</p>
              <div class="hidden group-hover/row:flex items-center gap-0.5 shrink-0">
                <button
                  type="button"
                  onclick={(e) => {
                    e.stopPropagation();
                    void store.performAction([msg.id], msg.isStarred ? 'unstar' : 'star');
                  }}
                  title={msg.isStarred ? 'Remove star' : 'Star'}
                  class="p-1 rounded-md hover:bg-[var(--g-ghost-hover)] text-fg-3 hover:text-fg cursor-pointer"
                >
                  <Star class="size-3.5 {msg.isStarred ? 'fill-[var(--pr-medium)] text-[var(--pr-medium)]' : ''}" />
                </button>
                <button
                  type="button"
                  onclick={(e) => {
                    e.stopPropagation();
                    void store.performAction([msg.id], 'archive');
                  }}
                  title="Archive"
                  class="p-1 rounded-md hover:bg-[var(--g-ghost-hover)] text-fg-3 hover:text-fg cursor-pointer"
                >
                  <Archive class="size-3.5" />
                </button>
              </div>
            </div>
          </div>
        </div>
      {/each}

      {#if range.bottomPad > 0}
        <div style={`height: ${range.bottomPad}px`} aria-hidden="true"></div>
      {/if}

      {#if store.loadingMore}
        <div class="py-3 text-center text-xs text-fg-3">Loading more conversations...</div>
      {/if}
    {/if}
  </div>
</section>
