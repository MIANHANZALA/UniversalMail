<script>
  import { store } from '$lib/store.svelte.js';
  import { api } from '$lib/api.js';
  import BrandLogo from './ui/BrandLogo.svelte';
  import ModeSwitch from './ui/ModeSwitch.svelte';
  import ProviderIcon from './ui/ProviderIcon.svelte';
  import {
    Check,
    ChevronDown,
    Layers,
    Lock,
    Minus,
    Plus,
    RefreshCw,
    Search,
    Settings,
    UserPlus
  } from 'lucide-svelte';

  let showAccountMenu = $state(false);
  let accountSearch = $state('');

  const activeAccount = $derived(
    store.viewMode === 'account'
      ? store.accounts.find((a) => a.id === store.activeAccountId) || null
      : null
  );

  const filteredAccounts = $derived.by(() => {
    const q = accountSearch.trim().toLowerCase();
    if (!q) return store.accounts;
    return store.accounts.filter(
      (a) =>
        (a.email || '').toLowerCase().includes(q) ||
        (a.customLabel || '').toLowerCase().includes(q) ||
        (a.provider || '').toLowerCase().includes(q)
    );
  });

  function pickAllInboxes() {
    showAccountMenu = false;
    void store.selectUnified();
  }

  function pickAccount(id) {
    showAccountMenu = false;
    void store.selectAccount(id);
  }
</script>

<svelte:window
  onclick={(e) => {
    if (showAccountMenu && !e.target?.closest?.('[data-account-switcher]')) {
      showAccountMenu = false;
    }
  }}
/>

<header class="sticky top-0 z-30 px-3 pt-3 shrink-0 select-none">
  <div class="glass flex h-14 items-center gap-2.5 rounded-full pr-2.5 pl-4 transition-[background-color,box-shadow] duration-500 ease-brand sm:pl-5">
    <!-- Brand -->
    <button
      type="button"
      onclick={pickAllInboxes}
      class="flex items-center gap-2.5 shrink-0 cursor-pointer text-left"
      title={`Local vault encrypted (${store.memoryMb} MB RAM)`}
    >
      <BrandLogo size={28} subtitle="" />
      <span class="hidden h-4 w-px bg-line-2 sm:block"></span>
    </button>

    <!-- Advanced Account Switcher + Always-Visible Add Account -->
    <div class="flex items-center gap-1.5 min-w-0 flex-1" data-account-switcher>
      <button
        type="button"
        onclick={pickAllInboxes}
        class="h-8 px-3 rounded-full flex items-center gap-1.5 text-[12.5px] font-semibold shrink-0 cursor-pointer border transition-all duration-300 ease-brand {store.viewMode ===
        'unified'
          ? 'border-[var(--g-chip-border)] bg-bg text-fg shadow-card'
          : 'border-transparent text-fg-2 hover:bg-[var(--g-ghost-hover)] hover:text-fg'}"
      >
        <Layers class="size-3.5" />
        <span>All Inboxes</span>
        {#if store.stats.totalUnread > 0}
          <span class="min-w-5 rounded-full bg-fg text-bg px-1.5 py-0.5 text-center font-mono text-[10.5px] leading-none tabular-nums">
            {store.stats.totalUnread}
          </span>
        {/if}
      </button>

      <!-- Clean Dropdown for 11+ Mailboxes -->
      <div class="relative min-w-0">
        <button
          type="button"
          onclick={() => {
            showAccountMenu = !showAccountMenu;
            accountSearch = '';
          }}
          class="h-8 px-3 rounded-full flex items-center gap-2 text-[12.5px] font-medium cursor-pointer border transition-colors max-w-[260px] {activeAccount
            ? 'border-[var(--g-chip-border)] bg-bg text-fg font-semibold shadow-card'
            : 'border-line-2 bg-bg/50 text-fg-2 hover:text-fg hover:border-[var(--g-ghost-border)]'}"
        >
          {#if activeAccount}
            <ProviderIcon provider={activeAccount.provider} size={13} />
            <span class="truncate">{activeAccount.customLabel || activeAccount.email}</span>
          {:else}
            <span class="flex -space-x-1 shrink-0">
              {#each store.accounts.slice(0, 4) as dot (dot.id)}
                <span class="size-2.5 rounded-full ring-1 ring-bg" style={`background:${dot.color || '#CFA867'}`}></span>
              {/each}
            </span>
            <span class="truncate">{store.accounts.length} Accounts</span>
          {/if}
          <ChevronDown class="size-3.5 shrink-0 text-fg-3 transition-transform {showAccountMenu ? 'rotate-180' : ''}" />
        </button>

        {#if showAccountMenu}
          <div class="glass animate-pop-in absolute left-0 top-10 z-50 w-80 rounded-[22px] border border-line-2 bg-bg/95 p-2 shadow-2xl space-y-2">
            <div class="px-1.5 pt-1 flex items-center justify-between gap-2">
              <span class="text-[11px] font-semibold uppercase tracking-wider text-fg-3">Connected Mailboxes ({store.accounts.length})</span>
              <button
                type="button"
                onclick={() => {
                  showAccountMenu = false;
                  void api.syncAll();
                  store.showToast('Syncing all mailboxes');
                }}
                class="text-[11px] font-medium text-fg-2 hover:text-fg inline-flex items-center gap-1 cursor-pointer"
              >
                <RefreshCw class="size-3" />
                <span>Sync all</span>
              </button>
            </div>

            {#if store.accounts.length > 5}
              <input
                type="text"
                bind:value={accountSearch}
                placeholder="Filter accounts..."
                class="w-full h-8 rounded-xl border border-line-2 bg-bg/70 px-3 text-xs text-fg placeholder:text-fg-3 focus:outline-none focus:border-[var(--g-ghost-border)]"
              />
            {/if}

            <div class="max-h-72 overflow-y-auto space-y-0.5 pr-0.5">
              <button
                type="button"
                onclick={pickAllInboxes}
                class="w-full flex items-center gap-2.5 rounded-xl px-2.5 py-2 text-left text-xs hover:bg-[var(--g-ghost-hover)] cursor-pointer {store.viewMode === 'unified'
                  ? 'bg-[var(--g-chip-on)] font-semibold text-fg'
                  : 'text-fg-2'}"
              >
                <Layers class="size-3.5 shrink-0" />
                <span class="flex-1 truncate">All Inboxes (Unified)</span>
                {#if store.viewMode === 'unified'}
                  <Check class="size-3.5 text-[#CFA867]" />
                {/if}
              </button>

              {#each filteredAccounts as acc (acc.id)}
                {@const isActive = store.viewMode === 'account' && store.activeAccountId === acc.id}
                <button
                  type="button"
                  onclick={() => pickAccount(acc.id)}
                  class="w-full flex items-center gap-2.5 rounded-xl px-2.5 py-2 text-left hover:bg-[var(--g-ghost-hover)] cursor-pointer {isActive
                    ? 'bg-[var(--g-chip-on)] text-fg'
                    : 'text-fg-2'}"
                >
                  <ProviderIcon provider={acc.provider} size={14} />
                  <div class="min-w-0 flex-1">
                    <p class="text-[12.5px] font-medium text-fg truncate leading-tight">{acc.customLabel || acc.email}</p>
                    <p class="text-[10.5px] text-fg-3 truncate">{acc.email}</p>
                  </div>
                  {#if acc.status === 'syncing'}
                    <RefreshCw class="size-3 animate-spin text-fg-3 shrink-0" />
                  {:else if acc.unreadCount > 0}
                    <span class="rounded-full bg-[var(--g-chip-on)] px-1.5 py-0.5 font-mono text-[10px] text-fg tabular-nums shrink-0">
                      {acc.unreadCount}
                    </span>
                  {/if}
                </button>
              {/each}
            </div>

            <div class="pt-1.5 border-t border-line">
              <button
                type="button"
                onclick={() => {
                  showAccountMenu = false;
                  store.showConnectModal = true;
                }}
                class="w-full h-8 rounded-xl border border-dashed border-line-2 bg-bg/60 hover:border-[var(--g-ghost-border)] text-xs font-semibold text-fg flex items-center justify-center gap-1.5 cursor-pointer"
              >
                <UserPlus class="size-3.5" />
                <span>Add another mailbox</span>
              </button>
            </div>
          </div>
        {/if}
      </div>

      <!-- Always-Visible Add Account Button -->
      <button
        type="button"
        onclick={() => (store.showConnectModal = true)}
        title="Add email account"
        class="inline-flex h-8 items-center gap-1.5 rounded-full border border-line-2 bg-bg/50 px-2.5 text-[12px] font-medium text-fg-2 hover:text-fg hover:border-[var(--g-ghost-border)] shrink-0 cursor-pointer transition-colors"
      >
        <UserPlus class="size-3.5" />
        <span class="hidden xl:inline">Add Account</span>
      </button>
    </div>

    <!-- Right Utilities -->
    <div class="flex items-center gap-1.5 shrink-0">
      {#if store.stats.hasDemo}
        <button
          type="button"
          onclick={() => store.clearDemo()}
          class="h-8 px-3 rounded-full border border-[var(--pr-medium)]/30 bg-[var(--pr-medium)]/10 text-[11.5px] font-semibold text-[var(--pr-medium)] hover:bg-[var(--pr-medium)]/15 cursor-pointer transition-colors"
        >
          Exit demo
        </button>
      {/if}

      <button
        type="button"
        onclick={() => (store.showCommandPalette = true)}
        class="group hidden lg:flex h-9 w-44 xl:w-56 items-center gap-2 rounded-full border border-line-2 bg-bg/50 px-3 text-left text-[12.5px] text-fg-3 transition-[border-color,color] duration-300 hover:border-[var(--g-ghost-border)] hover:text-fg-2 cursor-pointer"
        title="Open Command Palette (Ctrl+K)"
      >
        <Search class="size-3.5 shrink-0 transition-colors group-hover:text-fg" />
        <span class="truncate">Search or jump...</span>
        <kbd class="ml-auto rounded-md border border-line-2 px-1.5 font-mono text-[10px] leading-4 text-fg-3 shrink-0">Ctrl K</kbd>
      </button>

      <!-- Native WebView2 Zoom Control -->
      <div class="hidden sm:flex items-center rounded-full border border-line-2 bg-bg/50 h-8 px-1" title="Native UI Zoom (Ctrl+ / Ctrl- / Ctrl+0)">
        <button
          type="button"
          onclick={() => store.zoomOut()}
          aria-label="Zoom out"
          class="flex size-6 items-center justify-center rounded-full text-fg-2 hover:bg-[var(--g-ghost-hover)] hover:text-fg cursor-pointer"
        >
          <Minus class="size-3" />
        </button>
        <button
          type="button"
          onclick={() => store.resetZoom()}
          class="px-1.5 font-mono text-[10.5px] font-medium text-fg-2 hover:text-fg tabular-nums cursor-pointer"
          title="Reset to 100%"
        >
          {store.uiZoom}%
        </button>
        <button
          type="button"
          onclick={() => store.zoomIn()}
          aria-label="Zoom in"
          class="flex size-6 items-center justify-center rounded-full text-fg-2 hover:bg-[var(--g-ghost-hover)] hover:text-fg cursor-pointer"
        >
          <Plus class="size-3" />
        </button>
      </div>

      <div class="hidden sm:block">
        <ModeSwitch compact />
      </div>

      {#if store.hasPin}
        <button
          type="button"
          onclick={() => store.lockNow()}
          aria-label="Lock Vault"
          title="Lock UniversalMail Vault"
          class="flex size-8 items-center justify-center rounded-full text-fg-2 transition-colors hover:bg-[var(--g-ghost-hover)] hover:text-fg cursor-pointer"
        >
          <Lock class="size-4" />
        </button>
      {/if}

      <button
        type="button"
        onclick={() => (store.showSettingsModal = true)}
        aria-label="Settings"
        title="Settings, Labels, Filter Rules & Backup"
        class="flex size-8 items-center justify-center rounded-full text-fg-2 transition-colors hover:bg-[var(--g-ghost-hover)] hover:text-fg cursor-pointer"
      >
        <Settings class="size-4" />
      </button>

      <button
        type="button"
        data-magnetic
        onclick={() => store.openCompose('new')}
        class="btn-ink inline-flex h-9 items-center gap-1.5 rounded-full px-3.5 text-[12.5px] font-semibold transition-[transform,translate,box-shadow] duration-300 ease-brand active:scale-[0.97] cursor-pointer"
      >
        <Plus class="size-3.5" strokeWidth={2.5} />
        <span>New</span>
      </button>
    </div>
  </div>
</header>
