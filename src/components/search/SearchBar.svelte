<script lang="ts">
  import { mailStore } from '$lib/stores/mailStore.svelte';
  import { Search, X } from 'lucide-svelte';

  let containerEl: HTMLDivElement | undefined = $state();
  let inputEl: HTMLInputElement | undefined = $state();
  let showOperators = $state(false);

  const quickOperators = ['is:unread', 'is:starred', 'has:attachment', 'from:'];

  function openSearch() {
    mailStore.searchOpen = true;
    showOperators = true;
    queueMicrotask(() => {
      inputEl?.focus();
    });
  }

  function closeSearch() {
    mailStore.searchOpen = false;
    showOperators = false;
  }

  function appendOperator(op: string) {
    const trimmed = mailStore.searchQuery.trim();
    if (!trimmed.includes(op)) {
      const next = trimmed ? `${trimmed} ${op}` : op;
      mailStore.scheduleBackendSearch(next);
    }
    inputEl?.focus();
  }

  function handleInputKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.preventDefault();
      closeSearch();
    } else if (e.key === 'Enter') {
      e.preventDefault();
      showOperators = false;
    }
  }

  function handleWindowPointerDown(e: MouseEvent) {
    if (!mailStore.searchOpen || !containerEl) return;
    if (!containerEl.contains(e.target as Node)) {
      closeSearch();
    }
  }

  $effect(() => {
    if (mailStore.searchOpen) {
      queueMicrotask(() => inputEl?.focus());
    }
  });
</script>

<svelte:window onmousedown={handleWindowPointerDown} />

<div bind:this={containerEl} class="relative flex items-center shrink-0">
  {#if !mailStore.searchOpen}
    <button
      type="button"
      onclick={openSearch}
      aria-label="Open search"
      title="Search mail (Ctrl+K or /)"
      class="relative flex h-8 items-center gap-2 rounded-full border border-line-2 bg-bg/50 px-3 text-xs text-fg-3 hover:border-[var(--g-ghost-border)] hover:text-fg transition-colors cursor-pointer"
    >
      <Search class="size-3.5" />
      <span class="hidden xl:inline">Search…</span>
      <kbd class="hidden xl:inline rounded-md border border-line-2 px-1.5 font-mono text-[10px] leading-4 text-fg-3">Ctrl K</kbd>
      {#if mailStore.searchQuery.trim()}
        <span
          class="live-dot"
          title={`Active filter: ${mailStore.searchQuery}`}
        ></span>
      {/if}
    </button>
  {:else}
    <div
      class="flex items-center gap-2 px-3 h-8 w-52 sm:w-64 lg:w-80 rounded-full bg-bg/80 border border-[var(--g-chip-border)] shadow-card transition-all duration-200"
    >
      <Search class="size-3.5 text-fg-3 shrink-0" />
      <input
        bind:this={inputEl}
        type="text"
        value={mailStore.searchQuery}
        oninput={(e) => mailStore.scheduleBackendSearch((e.currentTarget as HTMLInputElement).value)}
        onfocus={() => (showOperators = true)}
        onkeydown={handleInputKeydown}
        placeholder="Search mail (from:, is:unread)..."
        aria-label="Global email search"
        class="w-full min-w-0 bg-transparent text-xs text-fg placeholder:text-fg-3 focus:outline-none"
      />
      {#if mailStore.searchQuery}
        <button
          type="button"
          onclick={() => {
            mailStore.scheduleBackendSearch('');
            inputEl?.focus();
          }}
          aria-label="Clear search"
          title="Clear search"
          class="text-fg-3 hover:text-fg cursor-pointer shrink-0"
        >
          <X class="size-3.5" />
        </button>
      {:else}
        <button
          type="button"
          onclick={closeSearch}
          aria-label="Close search"
          title="Close search (Esc)"
          class="text-fg-3 hover:text-fg cursor-pointer shrink-0"
        >
          <X class="size-3.5" />
        </button>
      {/if}
    </div>

    {#if showOperators}
      <div
        class="glass absolute right-0 top-10 w-64 sm:w-72 rounded-2xl p-3 z-50 animate-pop-in [--g-glass:var(--g-glass-strong)]"
      >
        <div class="text-[11px] font-medium text-fg-3 mb-2">
          Gmail Search Operators
        </div>
        <div class="flex flex-wrap gap-1.5">
          {#each quickOperators as op}
            <button
              type="button"
              onmousedown={(e) => {
                e.preventDefault();
                appendOperator(op);
              }}
              class="px-2.5 py-1 rounded-full bg-[var(--g-chip-on)] hover:bg-[var(--g-ghost-hover)] text-[11px] font-mono text-fg-2 hover:text-fg border border-line-2 transition-colors cursor-pointer"
            >
              {op}
            </button>
          {/each}
        </div>
      </div>
    {/if}
  {/if}
</div>
