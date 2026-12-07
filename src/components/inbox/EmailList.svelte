<script lang="ts">
  import { mailStore } from '$lib/stores/mailStore.svelte';
  import { formatRelativeDate } from '$lib/utils/format';
  import { AlertTriangle, Archive, Check, MailOpen, Paperclip, Star, Trash2, WifiOff, X } from 'lucide-svelte';

  function headingTitle(): string {
    if (mailStore.viewMode === 'unified') return 'Unified Inbox';
    if (mailStore.activeNavState.selectedLabelId) {
      const lbl = mailStore.labels.find((l) => l.id === mailStore.activeNavState.selectedLabelId);
      return lbl ? `Label: ${lbl.name}` : 'Label';
    }
    const folder = mailStore.activeNavState.folder;
    if (folder.startsWith('cat_')) {
      return `Category: ${folder.slice(4).charAt(0).toUpperCase() + folder.slice(5)}`;
    }
    return folder.charAt(0).toUpperCase() + folder.slice(1);
  }

  let listEl = $state<HTMLDivElement | null>(null);
  let scrollTop = $state(0);
  let viewportHeight = $state(600);

  $effect(() => {
    const el = listEl;
    if (!el || typeof ResizeObserver === 'undefined') return;
    viewportHeight = el.clientHeight || 600;
    const ro = new ResizeObserver((entries) => {
      for (const entry of entries) {
        viewportHeight = entry.contentRect.height || 600;
      }
    });
    ro.observe(el);
    return () => ro.disconnect();
  });

  const VIRTUALIZE_THRESHOLD = 60;
  const OVERSCAN = 8;

  let rowHeight = $derived(
    (mailStore.settings.compact_density ? 84 : 104) + (mailStore.viewMode === 'unified' ? 28 : 0)
  );
  let isVirtualized = $derived(mailStore.filteredEmails.length > VIRTUALIZE_THRESHOLD);
  let visibleRange = $derived.by(() => {
    const total = mailStore.filteredEmails.length;
    if (!isVirtualized) {
      return { start: 0, end: total, topPad: 0, bottomPad: 0 };
    }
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
  let visibleEmails = $derived(
    isVirtualized
      ? mailStore.filteredEmails.slice(visibleRange.start, visibleRange.end)
      : mailStore.filteredEmails
  );
</script>

<section class="card w-[380px] xl:w-[420px] rounded-[20px] flex flex-col shrink-0 min-h-0 overflow-hidden">
  <!-- Header -->
  <div class="px-4 pt-4 pb-3 shrink-0">
    <div class="flex items-center justify-between gap-2">
      <div>
        <h1 class="font-display text-[17px] font-bold tracking-tight text-fg">{headingTitle()}</h1>
        <p class="font-mono text-[11px] text-fg-3 mt-0.5 tabular-nums">
          {mailStore.filteredEmails.length} conversations
          {#if mailStore.viewMode === 'unified'}
            · {mailStore.accounts.length} accounts
          {:else if mailStore.activeAccount}
            · {mailStore.activeAccount.customLabel}
          {/if}
        </p>
      </div>
    </div>

    <!-- Bulk Selection Action Bar -->
    {#if mailStore.selectedEmailIds.length > 0}
      <div class="mt-3 px-3 py-1.5 rounded-xl bg-bg border border-[var(--g-chip-border)] shadow-card flex items-center justify-between gap-2 text-xs">
        <span class="font-mono text-[11px] font-semibold text-fg tabular-nums">
          {mailStore.selectedEmailIds.length} selected
        </span>
        <div class="flex items-center gap-1">
          <button
            type="button"
            onclick={() => mailStore.bulkMarkRead(true)}
            title="Mark selected read"
            class="p-1.5 rounded-lg hover:bg-[var(--g-ghost-hover)] text-fg-2 hover:text-fg transition-colors cursor-pointer"
          >
            <MailOpen class="size-3.5" />
          </button>
          <button
            type="button"
            onclick={() => mailStore.bulkArchive()}
            title="Archive selected"
            class="p-1.5 rounded-lg hover:bg-[var(--g-ghost-hover)] text-fg-2 hover:text-fg transition-colors cursor-pointer"
          >
            <Archive class="size-3.5" />
          </button>
          <button
            type="button"
            onclick={() => mailStore.bulkTrash()}
            title="Move selected to Trash"
            class="p-1.5 rounded-lg hover:bg-[var(--g-ghost-hover)] text-fg-2 hover:text-hot transition-colors cursor-pointer"
          >
            <Trash2 class="size-3.5" />
          </button>
          <button
            type="button"
            onclick={() => mailStore.clearSelection()}
            title="Clear selection"
            class="p-1.5 rounded-lg hover:bg-[var(--g-ghost-hover)] text-fg-3 hover:text-fg transition-colors cursor-pointer"
          >
            <X class="size-3.5" />
          </button>
        </div>
      </div>
    {/if}

    <!-- Account-Specific Connection / Offline Banner -->
    {#if mailStore.viewMode === 'account' && mailStore.activeAccount?.status === 'needs_reconnect'}
      <div class="mt-3 p-3 rounded-2xl bg-[var(--um-bg-banner-warn)] border border-[var(--um-border-warn)] text-[11px] text-[var(--um-text-warn)] flex items-start gap-2.5">
        <AlertTriangle class="size-4 shrink-0 mt-0.5" />
        <div class="flex-1">
          <div class="font-semibold">Account Reconnection Needed</div>
          <p class="text-[var(--um-text-warn-sub)] mt-0.5">{mailStore.activeAccount.lastError}</p>
          <button
            type="button"
            onclick={() => {
              mailStore.editingAccountId = null;
              mailStore.showAccountModal = true;
            }}
            class="mt-2 px-3 py-1 rounded-full bg-[var(--st-warn)] text-[#0a0a0b] font-semibold text-[11px] cursor-pointer"
          >
            Reconnect via Google OAuth
          </button>
        </div>
      </div>
    {:else if mailStore.viewMode === 'account' && mailStore.activeAccount?.status === 'offline'}
      <div class="mt-3 p-2.5 rounded-2xl bg-bg/60 border border-line-2 text-[11px] text-fg-2 flex items-center gap-2">
        <WifiOff class="size-3.5 shrink-0 text-fg-3" />
        <span>Offline — showing cached encrypted messages. Will resume sync automatically.</span>
      </div>
    {/if}

    <!-- Unified Inbox Filter Bar -->
    {#if mailStore.viewMode === 'unified'}
      <div class="mt-3 flex flex-wrap items-center gap-1.5">
        <select
          bind:value={mailStore.unifiedFilters.accountId}
          aria-label="Filter by Gmail account"
          class="h-7 px-2.5 rounded-full bg-bg/60 border border-line-2 text-[11px] font-medium text-fg-2 focus:outline-none focus:border-[var(--g-chip-border)]"
        >
          <option value="all">All accounts</option>
          {#each mailStore.accounts as acc (acc.id)}
            <option value={acc.id}>{acc.customLabel}</option>
          {/each}
        </select>

        <button
          type="button"
          onclick={() => (mailStore.unifiedFilters.unreadOnly = !mailStore.unifiedFilters.unreadOnly)}
          class="h-7 px-2.5 rounded-full text-[11px] font-medium border transition-colors cursor-pointer {mailStore.unifiedFilters.unreadOnly
            ? 'bg-fg text-bg border-fg shadow-card'
            : 'bg-bg/50 border-line-2 text-fg-2 hover:text-fg hover:border-[var(--g-ghost-border)]'}"
        >
          Unread
        </button>

        <button
          type="button"
          onclick={() => (mailStore.unifiedFilters.starredOnly = !mailStore.unifiedFilters.starredOnly)}
          class="h-7 px-2.5 rounded-full text-[11px] font-medium border transition-colors cursor-pointer {mailStore.unifiedFilters.starredOnly
            ? 'bg-fg text-bg border-fg shadow-card'
            : 'bg-bg/50 border-line-2 text-fg-2 hover:text-fg hover:border-[var(--g-ghost-border)]'}"
        >
          Starred
        </button>

        <button
          type="button"
          onclick={() =>
            (mailStore.unifiedFilters.hasAttachmentsOnly = !mailStore.unifiedFilters.hasAttachmentsOnly)}
          class="h-7 px-2.5 rounded-full text-[11px] font-medium border transition-colors cursor-pointer {mailStore.unifiedFilters.hasAttachmentsOnly
            ? 'bg-fg text-bg border-fg shadow-card'
            : 'bg-bg/50 border-line-2 text-fg-2 hover:text-fg hover:border-[var(--g-ghost-border)]'}"
        >
          Attachments
        </button>

        <select
          bind:value={mailStore.unifiedFilters.dateRange}
          aria-label="Filter by date range"
          class="h-7 px-2.5 rounded-full bg-bg/60 border border-line-2 text-[11px] font-medium text-fg-2 focus:outline-none focus:border-[var(--g-chip-border)]"
        >
          <option value="any">Any time</option>
          <option value="today">Today</option>
          <option value="7d">Last 7 days</option>
          <option value="30d">Last 30 days</option>
        </select>
      </div>
    {/if}
  </div>

  <div class="divider-run shrink-0" aria-hidden="true"></div>

  <!-- Email List -->
  <div
    bind:this={listEl}
    onscroll={(e) => {
      const target = e.currentTarget as HTMLDivElement;
      scrollTop = target.scrollTop;
      if (
        mailStore.hasMoreEmails &&
        !mailStore.isLoadingMore &&
        target.scrollTop + target.clientHeight >= target.scrollHeight - 240
      ) {
        void mailStore.loadMoreEmails();
      }
    }}
    class="flex-1 overflow-y-auto px-2 py-2 space-y-1.5"
  >
    {#if mailStore.filteredEmails.length === 0}
      <div class="h-full flex flex-col items-center justify-center text-center p-8 text-fg-3">
        <p class="font-display text-sm font-semibold text-fg-2">No messages match your view</p>
        <p class="text-xs mt-1">Adjust search operators or filters to see more conversations.</p>
      </div>
    {:else}
      {#if visibleRange.topPad > 0}
        <div style={`height: ${visibleRange.topPad}px`} aria-hidden="true"></div>
      {/if}
      {#each visibleEmails as email (email.id)}
        {@const isSelected = mailStore.selectedEmail?.id === email.id}
        {@const isBulkChecked = mailStore.selectedEmailIds.includes(email.id)}
        {@const originAcc = mailStore.getAccountById(email.accountId)}
        <div
          role="button"
          tabindex="0"
          onclick={() => mailStore.selectEmail(email.id)}
          onkeydown={(e) => e.key === 'Enter' && mailStore.selectEmail(email.id)}
          class="group relative rounded-2xl border px-3.5 {mailStore.settings.compact_density ? 'py-2.5' : 'py-3'} cursor-pointer transition-all duration-300 ease-brand {isSelected
            ? 'bg-bg border-[var(--g-chip-border)] shadow-card'
            : 'bg-bg/25 border-transparent hover:bg-bg/55 hover:border-line-2'}"
        >
          <!-- Unread / Selected Left Accent Rail -->
          {#if email.isUnread || isSelected}
            <span
              aria-hidden="true"
              class="absolute top-3 bottom-3 left-0 w-[3px] rounded-r-full transition-all duration-300"
              style="background-color: {isSelected ? 'var(--g-fg)' : originAcc?.color ?? 'var(--st-progress)'};"
            ></span>
          {/if}

          <div class="flex items-center justify-between gap-2 mb-1">
            <div class="flex items-center gap-2 min-w-0">
              <button
                type="button"
                onclick={(e) => {
                  e.stopPropagation();
                  mailStore.toggleSelectEmail(email.id);
                }}
                aria-label="Select conversation"
                class="size-4 rounded-[5px] border flex items-center justify-center shrink-0 transition-all cursor-pointer {isBulkChecked
                  ? 'bg-fg border-fg text-bg'
                  : 'border-line-2 opacity-40 group-hover:opacity-100'}"
              >
                {#if isBulkChecked}
                  <Check class="size-3" strokeWidth={2.5} />
                {/if}
              </button>

              {#if email.isUnread}
                <span class="size-2 rounded-full bg-[var(--st-progress)] shrink-0" title="Unread"></span>
              {/if}
              <span
                class="text-[12.5px] truncate {email.isUnread
                  ? 'font-semibold text-fg'
                  : 'font-medium text-fg-2'}"
              >
                {email.fromName}
              </span>
            </div>
            <div class="flex items-center gap-1.5 shrink-0">
              {#if email.attachments.length > 0}
                <Paperclip class="size-3 text-fg-3" />
              {/if}
              <span class="font-mono text-[10.5px] text-fg-3 tabular-nums">{formatRelativeDate(email.internalDate)}</span>
              <button
                type="button"
                onclick={(e) => {
                  e.stopPropagation();
                  mailStore.toggleStar(email.id);
                }}
                aria-label={email.isStarred ? 'Unstar message' : 'Star message'}
                class="p-0.5 text-fg-3 hover:text-[var(--st-warn)] transition-colors cursor-pointer"
              >
                <Star
                  class="size-3.5 {email.isStarred ? 'fill-[var(--st-warn)] text-[var(--st-warn)]' : ''}"
                />
              </button>
            </div>
          </div>

          <div
            class="text-[12.5px] truncate pl-6 {email.isUnread
              ? 'font-semibold text-fg'
              : 'text-fg-2'}"
          >
            {email.subject}
          </div>

          <div class="text-[11.5px] text-fg-3 line-clamp-1 mt-0.5 pl-6">
            {email.snippet}
          </div>

          {#if originAcc && mailStore.viewMode === 'unified'}
            <div class="mt-2 pl-6 flex items-center gap-1.5">
              <span
                class="inline-flex items-center gap-1.5 px-2 py-0.5 rounded-full bg-[var(--g-chip-on)] border border-line text-[10.5px] font-medium text-fg-2"
              >
                <span
                  class="size-1.5 rounded-full"
                  style={`background-color: ${originAcc.color}`}
                ></span>
                {originAcc.customLabel}
              </span>
            </div>
          {/if}
        </div>
      {/each}
      {#if visibleRange.bottomPad > 0}
        <div style={`height: ${visibleRange.bottomPad}px`} aria-hidden="true"></div>
      {/if}
      {#if mailStore.hasMoreEmails}
        <div class="p-3 text-center">
          <button
            type="button"
            disabled={mailStore.isLoadingMore}
            onclick={() => mailStore.loadMoreEmails()}
            class="px-4 py-1.5 rounded-full bg-bg/60 border border-line-2 text-[11px] font-medium text-fg-2 hover:text-fg hover:border-[var(--g-ghost-border)] disabled:opacity-50 transition-colors cursor-pointer"
          >
            {mailStore.isLoadingMore ? 'Loading more...' : 'Load older conversations'}
          </button>
        </div>
      {/if}
    {/if}
  </div>
</section>
