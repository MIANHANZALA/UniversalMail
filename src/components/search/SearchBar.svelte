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
      class="relative w-8 h-8 rounded-md flex items-center justify-center text-[var(--um-text-secondary)] hover:text-[var(--um-text-primary)] hover:bg-[var(--um-bg-hover)] transition-colors cursor-pointer"
    >
      <Search class="w-4 h-4" />
      {#if mailStore.searchQuery.trim()}
        <span
          class="absolute top-1.5 right-1.5 w-1.5 h-1.5 rounded-full bg-[var(--um-accent)]"
          title={`Active filter: ${mailStore.searchQuery}`}
        ></span>
      {/if}
    </button>
  {:else}
    <div
      class="flex items-center gap-2 px-2.5 h-8 w-52 sm:w-64 lg:w-76 rounded-md bg-[var(--um-bg-sidebar)] border border-[var(--um-accent)] transition-all duration-150"
    >
      <Search class="w-3.5 h-3.5 text-[var(--um-text-muted)] shrink-0" />
      <input
        bind:this={inputEl}
        type="text"
        value={mailStore.searchQuery}
        oninput={(e) => mailStore.scheduleBackendSearch((e.currentTarget as HTMLInputElement).value)}
        onfocus={() => (showOperators = true)}
        onkeydown={handleInputKeydown}
        placeholder="Search mail (from:, is:unread)..."
        aria-label="Global email search"
        class="w-full min-w-0 bg-transparent text-xs text-[var(--um-text-primary)] placeholder-[var(--um-text-muted)] focus:outline-none"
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
          class="text-[var(--um-text-muted)] hover:text-[var(--um-text-primary)] cursor-pointer shrink-0"
        >
          <X class="w-3.5 h-3.5" />
        </button>
      {:else}
        <button
          type="button"
          onclick={closeSearch}
          aria-label="Close search"
          title="Close search (Esc)"
          class="text-[var(--um-text-muted)] hover:text-[var(--um-text-primary)] cursor-pointer shrink-0"
        >
          <X class="w-3.5 h-3.5" />
        </button>
      {/if}
    </div>

    {#if showOperators}
      <div
        class="absolute right-0 top-10 w-64 sm:w-72 rounded-lg bg-[var(--um-bg-elevated)] border border-[var(--um-border-strong)] p-2.5 z-50"
        style="box-shadow: var(--um-shadow-popover);"
      >
        <div class="text-[10px] uppercase tracking-wider text-[var(--um-text-muted)] font-semibold mb-1.5">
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
              class="px-2 py-0.5 rounded bg-[var(--um-bg-active)] hover:bg-[var(--um-bg-hover)] text-[11px] font-mono text-[var(--um-text-secondary)] hover:text-[var(--um-text-primary)] border border-[var(--um-border-subtle)] cursor-pointer"
            >
              {op}
            </button>
          {/each}
        </div>
      </div>
    {/if}
  {/if}
</div>
