<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { mailStore } from '$lib/stores/mailStore.svelte';
  import type { MailboxFolder } from '$lib/types/mail';
  import {
    AlertTriangle,
    Archive,
    BookmarkCheck,
    Clock,
    FileEdit,
    Inbox,
    Layers,
    Mail,
    MessageSquare,
    Pause,
    PenSquare,
    Play,
    RefreshCw,
    Send,
    Sparkles,
    Star,
    Trash2,
    Users
  } from 'lucide-svelte';

  const navItems: { id: MailboxFolder; label: string; icon: typeof Inbox }[] = [
    { id: 'unified', label: 'Unified Inbox', icon: Layers },
    { id: 'all', label: 'All Mail', icon: Mail },
    { id: 'inbox', label: 'Inbox', icon: Inbox },
    { id: 'starred', label: 'Starred', icon: Star },
    { id: 'important', label: 'Important', icon: BookmarkCheck },
    { id: 'snoozed', label: 'Snoozed', icon: Clock },
    { id: 'sent', label: 'Sent', icon: Send },
    { id: 'drafts', label: 'Drafts', icon: FileEdit },
    { id: 'archive', label: 'Archive', icon: Archive },
    { id: 'spam', label: 'Spam', icon: AlertTriangle },
    { id: 'trash', label: 'Trash', icon: Trash2 }
  ];

  const categoryItems: { id: MailboxFolder; label: string; color: string; icon: typeof Inbox }[] = [
    { id: 'cat_primary', label: 'Primary', color: '#0a6fe0', icon: Inbox },
    { id: 'cat_social', label: 'Social', color: '#8347c1', icon: Users },
    { id: 'cat_promotions', label: 'Promotions', color: '#178a4a', icon: Sparkles },
    { id: 'cat_updates', label: 'Updates', color: '#d9621a', icon: RefreshCw },
    { id: 'cat_forums', label: 'Forums', color: '#7a7a83', icon: MessageSquare }
  ];

  let navContainer: HTMLDivElement | undefined = $state();
  let thumb = $state<{ y: number; h: number } | null>(null);

  function updateThumb() {
    if (!navContainer) {
      thumb = null;
      return;
    }
    const el = navContainer.querySelector<HTMLElement>('[data-nav-on="true"]');
    if (!el) {
      thumb = null;
      return;
    }
    const containerRect = navContainer.getBoundingClientRect();
    const elRect = el.getBoundingClientRect();
    thumb = {
      y: Math.round(elRect.top - containerRect.top + navContainer.scrollTop),
      h: Math.round(elRect.height)
    };
  }

  onMount(() => {
    updateThumb();
    if (!navContainer || typeof ResizeObserver === 'undefined') return;
    const ro = new ResizeObserver(updateThumb);
    ro.observe(navContainer);
    return () => ro.disconnect();
  });

  $effect(() => {
    const _v = mailStore.viewMode;
    const _f = mailStore.activeNavState.folder;
    const _l = mailStore.activeNavState.selectedLabelId;
    const _s = mailStore.showSettings;
    void [_v, _f, _l, _s];
    void tick().then(updateThumb);
  });

  function getBadgeCount(folder: MailboxFolder): number {
    if (folder === 'unified') return mailStore.totalUnreadCount;
    if (folder === 'inbox' && mailStore.activeAccount) {
      return mailStore.getUnreadCountForAccount(mailStore.activeAccount.id);
    }
    return 0;
  }

  function statusTextColor(status: string): string {
    if (status === 'needs_reconnect' || status === 'error') return 'text-[var(--st-warn)]';
    if (status === 'offline') return 'text-fg-3';
    return 'text-[var(--st-done)]';
  }
</script>

<aside class="card w-60 rounded-[20px] flex flex-col justify-between shrink-0 select-none overflow-hidden">
  <div bind:this={navContainer} class="relative p-3 overflow-y-auto flex-1">
    <!-- Gliding Graphite Active Indicator Thumb -->
    {#if thumb}
      <span
        aria-hidden="true"
        class="pointer-events-none absolute right-3 left-3 z-0 rounded-xl border border-[var(--g-chip-border)] bg-bg shadow-[inset_0_1px_0_var(--g-rim),0_6px_18px_-6px_rgb(0_0_0/0.25)] transition-[transform,height] duration-500 ease-brand"
        style="top: 0; height: {thumb.h}px; transform: translateY({thumb.y}px);"
      >
        <span class="absolute top-2 bottom-2 -left-px w-[3px] rounded-r-full bg-fg"></span>
      </span>
    {/if}

    <!-- Primary Compose Button -->
    <button
      type="button"
      data-magnetic
      onclick={() => mailStore.openComposeNew()}
      class="btn-ink relative z-10 w-full flex items-center justify-center gap-2 h-9.5 rounded-xl text-[13px] font-semibold transition-[transform,translate,box-shadow,background] duration-300 ease-brand hover:-translate-y-px active:scale-[0.98] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent cursor-pointer mb-4"
    >
      <PenSquare class="size-3.5" />
      <span>Compose</span>
    </button>

    <!-- Primary Folders -->
    <p class="mb-1.5 px-3 text-[12px] font-medium text-fg-3">Mailbox</p>
    <nav class="space-y-0.5" aria-label="Mailbox folders">
      {#each navItems as item (item.id)}
        {@const Icon = item.icon}
        {@const isActive =
          !mailStore.showSettings &&
          ((item.id === 'unified' && mailStore.viewMode === 'unified') ||
            (item.id !== 'unified' &&
              mailStore.viewMode === 'account' &&
              mailStore.activeNavState.selectedLabelId === null &&
              mailStore.activeNavState.folder === item.id))}
        {@const count = getBadgeCount(item.id)}
        <button
          type="button"
          data-nav-on={isActive ? 'true' : undefined}
          onclick={() => mailStore.selectFolder(item.id)}
          class="group relative z-10 flex h-9 w-full items-center gap-3 rounded-xl px-3 text-[13px] font-medium transition-[color,background,transform] duration-300 ease-brand active:scale-[0.98] cursor-pointer {isActive
            ? 'text-fg'
            : 'text-fg-2 hover:bg-[var(--g-ghost-hover)] hover:text-fg'}"
        >
          <Icon class="size-4 transition-[color,transform] duration-300 ease-brand group-hover:scale-110 {isActive ? 'text-fg' : 'text-fg-3 group-hover:text-fg-2'}" />
          <span class="truncate">{item.label}</span>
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

    <!-- Gmail Categories -->
    <div class="mt-5">
      <p class="mb-1.5 px-3 text-[12px] font-medium text-fg-3">Categories</p>
      <div class="space-y-0.5">
        {#each categoryItems as cat (cat.id)}
          {@const isSelected =
            mailStore.viewMode === 'account' &&
            mailStore.activeNavState.selectedLabelId === null &&
            mailStore.activeNavState.folder === cat.id &&
            !mailStore.showSettings}
          <button
            type="button"
            data-nav-on={isSelected ? 'true' : undefined}
            onclick={() => mailStore.selectFolder(cat.id)}
            class="group relative z-10 flex h-8.5 w-full items-center gap-3 rounded-xl px-3 text-[13px] font-medium transition-[color,background,transform] duration-300 ease-brand active:scale-[0.98] cursor-pointer {isSelected
              ? 'text-fg'
              : 'text-fg-2 hover:bg-[var(--g-ghost-hover)] hover:text-fg'}"
          >
            <span class="flex size-4 items-center justify-center">
              <span
                class="size-2 rounded-full transition-transform duration-300 {isSelected ? 'scale-150' : ''}"
                style="background-color: {cat.color};"
              ></span>
            </span>
            <span>{cat.label}</span>
          </button>
        {/each}
      </div>
    </div>

    <!-- Labels Section -->
    <div class="mt-5">
      <div class="mb-1.5 px-3 flex items-center justify-between">
        <span class="text-[12px] font-medium text-fg-3">Labels</span>
        <span class="font-mono text-[10.5px] text-fg-3 tabular-nums">{mailStore.activeAccountLabels.length}</span>
      </div>
      <div class="space-y-0.5">
        {#each mailStore.activeAccountLabels as lbl (lbl.id)}
          {@const isSelected =
            mailStore.viewMode === 'account' &&
            mailStore.activeNavState.selectedLabelId === lbl.id &&
            !mailStore.showSettings}
          <button
            type="button"
            data-nav-on={isSelected ? 'true' : undefined}
            onclick={() => mailStore.selectLabel(lbl.id)}
            class="group relative z-10 flex h-8.5 w-full items-center gap-3 rounded-xl px-3 text-[13px] font-medium transition-[color,background,transform] duration-300 ease-brand active:scale-[0.98] cursor-pointer {isSelected
              ? 'text-fg'
              : 'text-fg-2 hover:bg-[var(--g-ghost-hover)] hover:text-fg'}"
          >
            <span class="flex size-4 items-center justify-center shrink-0">
              <span
                class="size-2 rounded-full transition-transform duration-300 {isSelected ? 'scale-150' : ''}"
                style={`background-color: ${lbl.color}`}
              ></span>
            </span>
            <span class="truncate">{lbl.name}</span>
            {#if lbl.unreadCount > 0}
              <span
                class="ml-auto min-w-5 rounded-full px-1.5 text-center font-mono text-[10px] leading-5 tabular-nums {isSelected
                  ? 'bg-fg text-bg'
                  : 'text-fg-3'}"
              >
                {lbl.unreadCount}
              </span>
            {/if}
          </button>
        {/each}
      </div>
    </div>
  </div>

  <!-- Bottom Account Sync Status & Shortcuts -->
  {#if mailStore.activeAccount}
    {@const acc = mailStore.activeAccount}
    <div class="p-3 border-t border-line space-y-2.5 bg-bg/35">
      <div class="rounded-2xl border border-line bg-bg/60 p-3">
        <div class="flex items-center justify-between mb-1">
          <div class="flex items-center gap-2 min-w-0">
            <span class="relative flex size-2 shrink-0">
              {#if acc.status === 'connected' || acc.status === 'syncing'}
                <span class="absolute inset-0 rounded-full bg-[var(--st-done)] motion-safe:animate-[ping_2.4s_var(--ease-brand)_infinite]"></span>
                <span class="relative size-2 rounded-full bg-[var(--st-done)]"></span>
              {:else}
                <span class="relative size-2 rounded-full" style={`background-color: ${acc.color}`}></span>
              {/if}
            </span>
            <span class="text-[12px] font-semibold text-fg truncate">{acc.customLabel}</span>
          </div>
          <div class="flex items-center gap-0.5 shrink-0">
            <button
              type="button"
              onclick={() => mailStore.triggerSyncNow(acc.id)}
              title="Sync now"
              class="p-1.5 rounded-lg hover:bg-[var(--g-ghost-hover)] text-fg-2 hover:text-fg transition-colors cursor-pointer"
            >
              <RefreshCw class="size-3.5 {acc.status === 'syncing' ? 'animate-spin text-fg' : ''}" />
            </button>
            <button
              type="button"
              onclick={() => mailStore.togglePauseSync(acc.id)}
              title={acc.status === 'paused' ? 'Resume sync' : 'Pause sync'}
              class="p-1.5 rounded-lg hover:bg-[var(--g-ghost-hover)] text-fg-2 hover:text-fg transition-colors cursor-pointer"
            >
              {#if acc.status === 'paused'}
                <Play class="size-3.5 text-[var(--st-done)]" />
              {:else}
                <Pause class="size-3.5" />
              {/if}
            </button>
          </div>
        </div>
        <div class="text-[11px] text-fg-3 truncate">{acc.email}</div>
        <div class="text-[11px] mt-1.5 flex items-center justify-between text-fg-3">
          <span class="font-mono text-[10px]">Poll {mailStore.settings.default_sync_interval_secs}s</span>
          <span class="capitalize font-medium {statusTextColor(acc.status)}">
            {acc.status === 'connected' ? 'Up to date' : acc.status.replace('_', ' ')}
          </span>
        </div>
      </div>

      <div class="hidden xl:flex items-center justify-between px-1 text-[11px] text-fg-3">
        <span>Search</span>
        <kbd class="rounded-md border border-line-2 bg-bg/70 px-1.5 font-mono text-[10px] leading-5 text-fg-2 shadow-[0_1px_0_var(--g-line-strong)]">Ctrl K</kbd>
      </div>
    </div>
  {/if}
</aside>
