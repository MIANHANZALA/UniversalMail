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
    (mailStore.settings.compact_density ? 76 : 94) + (mailStore.viewMode === 'unified' ? 26 : 0)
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

<section class="w-[380px] xl:w-[420px] bg-[var(--um-bg-list)] border-r border-[var(--um-border-subtle)] flex flex-col shrink-0 min-h-0 transition-colors">
  <!-- Header -->
  <div class="px-4 py-3 border-b border-[var(--um-border-subtle)] shrink-0">
    <div class="flex items-center justify-between">
      <div>
        <h1 class="text-sm font-semibold text-[var(--um-text-primary)]">{headingTitle()}</h1>
        <p class="text-[11px] text-[var(--um-text-muted)] mt-0.5">
          {mailStore.filteredEmails.length} conversations
          {#if mailStore.viewMode === 'unified'}
            across {mailStore.accounts.length} Gmail accounts
          {:else if mailStore.activeAccount}
            in {mailStore.activeAccount.customLabel}
          {/if}
        </p>
      </div>
    </div>

    <!-- Bulk Selection Action Bar -->
    {#if mailStore.selectedEmailIds.length > 0}
      <div class="mt-2.5 px-2.5 py-1.5 rounded-md bg-[var(--um-bg-active)] border border-[var(--um-border-strong)] flex items-center justify-between gap-2 text-[11px]">
        <span class="font-semibold text-[var(--um-text-primary)]">
          {mailStore.selectedEmailIds.length} selected
        </span>
        <div class="flex items-center gap-1">
          <button
            type="button"
            onclick={() => mailStore.bulkMarkRead(true)}
            title="Mark selected read"
            class="p-1 rounded hover:bg-[var(--um-bg-hover)] text-[var(--um-text-secondary)] hover:text-[var(--um-text-primary)] cursor-pointer"
          >
            <MailOpen class="w-3.5 h-3.5" />
          </button>
          <button
            type="button"
            onclick={() => mailStore.bulkArchive()}
            title="Archive selected"
            class="p-1 rounded hover:bg-[var(--um-bg-hover)] text-[var(--um-text-secondary)] hover:text-[var(--um-text-primary)] cursor-pointer"
          >
            <Archive class="w-3.5 h-3.5" />
          </button>
          <button
            type="button"
            onclick={() => mailStore.bulkTrash()}
            title="Move selected to Trash"
            class="p-1 rounded hover:bg-[var(--um-bg-hover)] text-[var(--um-text-secondary)] hover:text-[#ef4444] cursor-pointer"
          >
            <Trash2 class="w-3.5 h-3.5" />
          </button>
          <button
            type="button"
            onclick={() => mailStore.clearSelection()}
            title="Clear selection"
            class="p-1 rounded hover:bg-[var(--um-bg-hover)] text-[var(--um-text-muted)] hover:text-[var(--um-text-primary)] cursor-pointer"
          >
            <X class="w-3.5 h-3.5" />
          </button>
        </div>
      </div>
    {/if}

    <!-- Account-Specific Connection / Offline Banner (Isolated) -->
    {#if mailStore.viewMode === 'account' && mailStore.activeAccount?.status === 'needs_reconnect'}
      <div class="mt-2.5 p-2.5 rounded-md bg-[var(--um-bg-banner-warn)] border border-[var(--um-border-warn)] text-[11px] text-[var(--um-text-warn)] flex items-start gap-2">
        <AlertTriangle class="w-4 h-4 shrink-0 mt-0.5" />
        <div class="flex-1">
          <div class="font-semibold">Account Reconnection Needed</div>
          <p class="text-[var(--um-text-warn-sub)] mt-0.5">{mailStore.activeAccount.lastError}</p>
          <button
            type="button"
            onclick={() => {
              mailStore.editingAccountId = null;
              mailStore.showAccountModal = true;
            }}
            class="mt-1.5 px-2 py-0.5 rounded bg-[#f59e0b] text-[#0b0d11] font-semibold text-[10px] cursor-pointer"
          >
            Reconnect via Google OAuth
          </button>
        </div>
      </div>
    {:else if mailStore.viewMode === 'account' && mailStore.activeAccount?.status === 'offline'}
      <div class="mt-2.5 p-2 rounded-md bg-[var(--um-bg-elevated)] border border-[var(--um-border-strong)] text-[11px] text-[var(--um-text-secondary)] flex items-center gap-2">
        <WifiOff class="w-3.5 h-3.5 shrink-0" />
        <span>Offline — showing cached encrypted messages. Will resume sync automatically.</span>
      </div>
    {/if}

    <!-- Unified Inbox Filter Bar -->
    {#if mailStore.viewMode === 'unified'}
      <div class="mt-2.5 flex flex-wrap items-center gap-1.5">
        <select
          bind:value={mailStore.unifiedFilters.accountId}
          aria-label="Filter by Gmail account"
          class="h-6 px-2 rounded bg-[var(--um-bg-elevated)] border border-[var(--um-border-strong)] text-[11px] text-[var(--um-text-body)] focus:outline-none focus:border-[var(--um-accent)]"
        >
          <option value="all">All accounts</option>
          {#each mailStore.accounts as acc (acc.id)}
            <option value={acc.id}>{acc.customLabel}</option>
          {/each}
        </select>

        <button
          type="button"
          onclick={() => (mailStore.unifiedFilters.unreadOnly = !mailStore.unifiedFilters.unreadOnly)}
          class="h-6 px-2 rounded text-[11px] border transition-colors cursor-pointer {mailStore.unifiedFilters.unreadOnly
            ? 'bg-[var(--um-accent)]/15 border-[var(--um-accent)] text-[var(--um-accent)] font-medium'
            : 'bg-[var(--um-bg-elevated)] border-[var(--um-border-strong)] text-[var(--um-text-secondary)] hover:text-[var(--um-text-primary)]'}"
        >
          Unread
        </button>

        <button
          type="button"
          onclick={() => (mailStore.unifiedFilters.starredOnly = !mailStore.unifiedFilters.starredOnly)}
          class="h-6 px-2 rounded text-[11px] border transition-colors cursor-pointer {mailStore.unifiedFilters.starredOnly
            ? 'bg-[var(--um-accent)]/15 border-[var(--um-accent)] text-[var(--um-accent)] font-medium'
            : 'bg-[var(--um-bg-elevated)] border-[var(--um-border-strong)] text-[var(--um-text-secondary)] hover:text-[var(--um-text-primary)]'}"
        >
          Starred
        </button>

        <button
          type="button"
          onclick={() =>
            (mailStore.unifiedFilters.hasAttachmentsOnly = !mailStore.unifiedFilters.hasAttachmentsOnly)}
          class="h-6 px-2 rounded text-[11px] border transition-colors cursor-pointer {mailStore.unifiedFilters.hasAttachmentsOnly
            ? 'bg-[var(--um-accent)]/15 border-[var(--um-accent)] text-[var(--um-accent)] font-medium'
            : 'bg-[var(--um-bg-elevated)] border-[var(--um-border-strong)] text-[var(--um-text-secondary)] hover:text-[var(--um-text-primary)]'}"
        >
          Attachments
        </button>

        <select
          bind:value={mailStore.unifiedFilters.dateRange}
          aria-label="Filter by date range"
          class="h-6 px-2 rounded bg-[var(--um-bg-elevated)] border border-[var(--um-border-strong)] text-[11px] text-[var(--um-text-body)] focus:outline-none focus:border-[var(--um-accent)]"
        >
          <option value="any">Any time</option>
          <option value="today">Today</option>
          <option value="7d">Last 7 days</option>
          <option value="30d">Last 30 days</option>
        </select>
      </div>
    {/if}
  </div>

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
    class="flex-1 overflow-y-auto divide-y divide-[var(--um-border-divider)]"
  >
    {#if mailStore.filteredEmails.length === 0}
      <div class="h-full flex flex-col items-center justify-center text-center p-8 text-[var(--um-text-muted)]">
        <p class="text-sm font-medium text-[var(--um-text-secondary)]">No messages match your view</p>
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
          class="group px-4 {mailStore.settings.compact_density ? 'py-2' : 'py-3'} cursor-pointer transition-colors relative border-l-2 {isSelected
            ? 'bg-[var(--um-bg-selected)] border-l-[var(--um-accent)]'
            : 'bg-transparent border-l-transparent hover:bg-[var(--um-bg-hover)]'}"
        >
          <div class="flex items-center justify-between gap-2 mb-1">
            <div class="flex items-center gap-2 min-w-0">
              <button
                type="button"
                onclick={(e) => {
                  e.stopPropagation();
                  mailStore.toggleSelectEmail(email.id);
                }}
                aria-label="Select conversation"
                class="w-4 h-4 rounded border flex items-center justify-center shrink-0 transition-colors cursor-pointer {isBulkChecked
                  ? 'bg-[var(--um-accent)] border-[var(--um-accent)] text-white'
                  : 'border-[var(--um-border-strong)] opacity-40 group-hover:opacity-100'}"
              >
                {#if isBulkChecked}
                  <Check class="w-3 h-3" />
                {/if}
              </button>

              {#if email.isUnread}
                <span class="w-2 h-2 rounded-full bg-[var(--um-accent)] shrink-0" title="Unread"></span>
              {/if}
              <span
                class="text-xs truncate {email.isUnread
                  ? 'font-semibold text-[var(--um-text-primary)]'
                  : 'font-medium text-[var(--um-text-secondary)]'}"
              >
                {email.fromName}
              </span>
            </div>
            <div class="flex items-center gap-1.5 shrink-0">
              {#if email.attachments.length > 0}
                <Paperclip class="w-3 h-3 text-[var(--um-text-muted)]" />
              {/if}
              <span class="text-[11px] text-[var(--um-text-muted)]">{formatRelativeDate(email.internalDate)}</span>
              <button
                type="button"
                onclick={(e) => {
                  e.stopPropagation();
                  mailStore.toggleStar(email.id);
                }}
                aria-label={email.isStarred ? 'Unstar message' : 'Star message'}
                class="p-0.5 text-[var(--um-text-muted)] hover:text-[#f59e0b] cursor-pointer"
              >
                <Star
                  class="w-3.5 h-3.5 {email.isStarred ? 'fill-[#f59e0b] text-[#f59e0b]' : ''}"
                />
              </button>
            </div>
          </div>

          <div
            class="text-xs truncate pl-6 {email.isUnread
              ? 'font-semibold text-[var(--um-text-primary)]'
              : 'text-[var(--um-text-body)]'}"
          >
            {email.subject}
          </div>

          <div class="text-[11px] text-[var(--um-text-muted)] line-clamp-1 mt-0.5 pl-6">
            {email.snippet}
          </div>

          {#if originAcc && mailStore.viewMode === 'unified'}
            <div class="mt-2 pl-6 flex items-center gap-1.5">
              <span
                class="inline-flex items-center gap-1.5 px-1.5 py-0.5 rounded bg-[var(--um-bg-elevated)] border border-[var(--um-border-subtle)] text-[10px] font-medium text-[var(--um-text-secondary)]"
              >
                <span
                  class="w-1.5 h-1.5 rounded-full"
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
            class="px-3 py-1.5 rounded-md bg-[var(--um-bg-elevated)] border border-[var(--um-border-strong)] text-[11px] text-[var(--um-text-secondary)] hover:text-[var(--um-text-primary)] disabled:opacity-50 cursor-pointer"
          >
            {mailStore.isLoadingMore ? 'Loading more...' : 'Load older conversations'}
          </button>
        </div>
      {/if}
    {/if}
  </div>
</section>
