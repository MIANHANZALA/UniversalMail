<script>
  import { store } from '$lib/store.svelte.js';
  import { api } from '$lib/api.js';
  import {
    CornerDownLeft,
    Layers,
    Lock,
    Moon,
    PenSquare,
    Plus,
    RefreshCw,
    Search,
    Settings,
    Sparkles
  } from 'lucide-svelte';

  let query = $state('');
  let active = $state(0);

  const actions = $derived([
    { id: 'compose', group: 'Actions', label: 'Compose new message', shortcut: 'C', icon: PenSquare, run: () => store.openCompose('new') },
    { id: 'unified', group: 'Navigate', label: 'Go to Unified Inbox', shortcut: 'U', icon: Layers, run: () => store.selectUnified() },
    { id: 'connect', group: 'Navigate', label: 'Add mailbox (Google, Apple, Outlook, Hostinger)', shortcut: '', icon: Plus, run: () => (store.showConnectModal = true) },
    { id: 'sync', group: 'Actions', label: 'Sync all mailboxes now', shortcut: '', icon: RefreshCw, run: () => api.syncAll() },
    { id: 'theme', group: 'Appearance', label: 'Switch Light / Dark mode', shortcut: '', icon: Moon, run: () => store.toggleTheme() },
    { id: 'settings', group: 'Navigate', label: 'Open settings and accounts', shortcut: '', icon: Settings, run: () => (store.showSettingsModal = true) },
    ...(store.hasPin ? [{ id: 'lock', group: 'Security', label: 'Lock UniversalMail vault', shortcut: '', icon: Lock, run: () => store.lockNow() }] : []),
    ...(!store.stats.hasDemo
      ? [{ id: 'demo', group: 'Workspace', label: 'Load multi-provider demo inbox', shortcut: '', icon: Sparkles, run: () => store.loadDemo() }]
      : [{ id: 'clear-demo', group: 'Workspace', label: 'Exit demo inbox', shortcut: '', icon: Sparkles, run: () => store.clearDemo() }])
  ]);

  const filtered = $derived(
    actions.filter((a) => a.label.toLowerCase().includes(query.trim().toLowerCase()))
  );

  const current = $derived(Math.min(active, Math.max(filtered.length - 1, 0)));

  function runItem(item) {
    store.showCommandPalette = false;
    query = '';
    active = 0;
    void item.run();
  }

  function handleKeydown(e) {
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      active = (current + 1) % Math.max(filtered.length, 1);
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      active = (current - 1 + filtered.length) % Math.max(filtered.length, 1);
    } else if (e.key === 'Enter' && filtered[current]) {
      e.preventDefault();
      runItem(filtered[current]);
    } else if (e.key === 'Escape') {
      store.showCommandPalette = false;
    }
  }
</script>

{#if store.showCommandPalette}
  <div class="fixed inset-0 z-50 flex items-start justify-center p-3 pt-[12vh] sm:p-4 sm:pt-[12vh]">
    <div
      class="animate-fade-in absolute inset-0 bg-[rgb(10_10_12/0.28)] dark:bg-black/60 backdrop-blur-sm"
      onclick={() => (store.showCommandPalette = false)}
      role="presentation"
    ></div>

    <div
      role="dialog"
      aria-modal="true"
      aria-label="Command menu"
      tabindex="-1"
      class="glass spin-border animate-dialog-in relative w-full max-w-2xl overflow-hidden rounded-[24px] [--g-glass:var(--g-glass-strong)]"
    >
      <div class="flex items-center gap-3 border-b border-line px-5">
        <Search class="size-5 shrink-0 text-fg-2" />
        <input
          type="text"
          bind:value={query}
          oninput={() => (active = 0)}
          onkeydown={handleKeydown}
          placeholder="Search commands or jump to a mailbox..."
          aria-label="Search commands"
          class="h-16 w-full bg-transparent font-display text-[19px] font-semibold tracking-[-0.01em] text-fg placeholder:font-sans placeholder:text-[16px] placeholder:font-normal placeholder:text-fg-3 focus:shadow-none focus:outline-none"
        />
        <kbd class="rounded-md border border-line-2 bg-bg/60 px-1.5 font-mono text-[10px] leading-5 text-fg-3 shadow-[0_1px_0_var(--g-line-strong)]">Esc</kbd>
      </div>

      <div role="listbox" class="max-h-[min(60vh,420px)] overflow-y-auto p-2">
        {#if filtered.length === 0}
          <p class="px-3 py-10 text-center text-sm text-fg-2">No results for "{query}".</p>
        {:else}
          {#each filtered as item, i (item.id)}
            {@const Icon = item.icon}
            {@const selected = i === current}
            <button
              type="button"
              role="option"
              aria-selected={selected}
              onmousemove={() => (active = i)}
              onclick={() => runItem(item)}
              class="relative flex w-full items-center gap-3 rounded-xl px-3 py-2.5 text-left text-[13.5px] transition-colors duration-150 cursor-pointer {selected
                ? 'bg-[var(--g-chip-on)] text-fg font-medium'
                : 'text-fg-2'}"
            >
              {#if selected}
                <span class="absolute top-2 bottom-2 left-0 w-[3px] rounded-r-full bg-fg"></span>
              {/if}
              <Icon class="size-4 transition-colors {selected ? 'text-fg' : 'text-fg-3'}" />
              <span class="flex-1">{item.label}</span>
              {#if item.shortcut}
                <kbd class="rounded-[4px] border border-line-2 px-1.5 font-mono text-[10px] leading-4 text-fg-3">
                  {item.shortcut}
                </kbd>
              {/if}
              {#if selected}
                <CornerDownLeft class="size-3.5 shrink-0 animate-fade-in text-fg-2" />
              {/if}
            </button>
          {/each}
        {/if}
      </div>

      <div class="flex items-center gap-4 border-t border-line bg-bg/30 px-4 py-2.5 font-mono text-[10px] text-fg-3">
        <span>↑↓ NAVIGATE</span>
        <span>↵ SELECT</span>
        <span>ESC CLOSE</span>
      </div>
    </div>
  </div>
{/if}
