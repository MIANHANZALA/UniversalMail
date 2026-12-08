<script>
  import { onMount } from 'svelte';
  import { store } from '$lib/store.svelte.js';
  import { api } from '$lib/api.js';
  import { installFx } from '$lib/fx.js';
  import Backdrop from './components/ui/Backdrop.svelte';
  import TopBar from './components/TopBar.svelte';
  import Sidebar from './components/Sidebar.svelte';
  import MessageList from './components/MessageList.svelte';
  import ThreadReader from './components/ThreadReader.svelte';
  import CalendarView from './components/CalendarView.svelte';
  import OnboardingStage from './components/OnboardingStage.svelte';
  import ConnectAccountModal from './components/ConnectAccountModal.svelte';
  import ComposeModal from './components/ComposeModal.svelte';
  import CommandPalette from './components/CommandPalette.svelte';
  import SettingsModal from './components/SettingsModal.svelte';
  import LockScreen from './components/LockScreen.svelte';
  import { Calendar, CircleCheck, Send, Video, X } from 'lucide-svelte';

  let draggingPane = $state(null);
  let dragStartX = 0;
  let dragStartW = 0;

  function startPaneResize(pane, e) {
    e.preventDefault();
    draggingPane = pane;
    dragStartX = e.clientX;
    dragStartW = pane === 'sidebar' ? store.sidebarWidth : store.listWidth;
    window.addEventListener('pointermove', onPaneMove);
    window.addEventListener('pointerup', stopPaneResize);
  }

  function onPaneMove(e) {
    if (!draggingPane) return;
    const dx = e.clientX - dragStartX;
    if (draggingPane === 'sidebar') store.setSidebarWidth(dragStartW + dx);
    else if (draggingPane === 'list') store.setListWidth(dragStartW + dx);
  }

  function stopPaneResize() {
    draggingPane = null;
    window.removeEventListener('pointermove', onPaneMove);
    window.removeEventListener('pointerup', stopPaneResize);
  }

  onMount(() => {
    const cleanupFx = installFx();
    store.initZoom();
    void store.init();
    return cleanupFx;
  });

  function handleKeydown(e) {
    if (store.locked) return;
    if (e.ctrlKey || e.metaKey) {
      if (e.key === '=' || e.key === '+') {
        e.preventDefault();
        store.zoomIn();
        return;
      }
      if (e.key === '-' || e.key === '_') {
        e.preventDefault();
        store.zoomOut();
        return;
      }
      if (e.key === '0') {
        e.preventDefault();
        store.resetZoom();
        return;
      }
    }
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
      e.preventDefault();
      store.showCommandPalette = !store.showCommandPalette;
      return;
    }

    const active = document.activeElement;
    const isTyping =
      active &&
      (active.tagName === 'INPUT' ||
        active.tagName === 'TEXTAREA' ||
        active.getAttribute('contenteditable') === 'true');
    if (isTyping) {
      if (e.key === 'Escape') {
        store.showCommandPalette = false;
        store.showConnectModal = false;
        store.showSettingsModal = false;
      }
      return;
    }

    if (e.key === 'Escape') {
      store.showCommandPalette = false;
      store.showConnectModal = false;
      store.showSettingsModal = false;
      store.compose.isOpen = false;
    } else if (e.key === '/') {
      e.preventDefault();
      document.getElementById('lm-search-input')?.focus();
    } else if (e.key === 'c' && !e.ctrlKey && !e.metaKey) {
      e.preventDefault();
      store.openCompose('new');
    } else if (e.key === 'u' && !e.ctrlKey && !e.metaKey) {
      e.preventDefault();
      void store.selectUnified();
    } else if (e.key === 'g' && !e.ctrlKey && !e.metaKey) {
      e.preventDefault();
      void store.openCalendar();
    } else if (e.key === 'j' && store.messages.length > 0) {
      const idx = store.messages.findIndex((m) => m.id === store.selectedMessageId);
      const next = store.messages[Math.min(store.messages.length - 1, idx + 1)];
      if (next) void store.selectMessage(next);
    } else if (e.key === 'k' && store.messages.length > 0) {
      const idx = store.messages.findIndex((m) => m.id === store.selectedMessageId);
      const prev = store.messages[Math.max(0, idx - 1)];
      if (prev) void store.selectMessage(prev);
    } else if (e.key === 'e' && store.selectedMessageId) {
      void store.performAction([store.selectedMessageId], 'archive');
    } else if (e.key === 's' && store.selectedMessageId) {
      const cur = store.messages.find((m) => m.id === store.selectedMessageId);
      if (cur) void store.performAction([cur.id], cur.isStarred ? 'unstar' : 'star');
    } else if (e.key === '#' && store.selectedMessageId) {
      void store.performAction([store.selectedMessageId], 'trash');
    }
  }
  function handleGlobalLinkClick(e) {
    const a = e.target?.closest?.('a[href]');
    if (!a) return;
    const href = a.getAttribute('href') || '';
    if (href.startsWith('https://') || href.startsWith('http://') || href.startsWith('mailto:')) {
      e.preventDefault();
      void api.openExternal(href).catch(() => {});
    }
  }
</script>

<svelte:window onkeydown={handleKeydown} onclick={handleGlobalLinkClick} />

<div class="relative min-h-screen bg-bg text-fg">
  <Backdrop />

  {#if store.locked}
    <LockScreen />
  {:else if !store.loading && store.accounts.length === 0}
    <OnboardingStage />
  {:else}
    <div class="relative z-10 h-screen w-screen flex flex-col overflow-hidden">
      <TopBar />

      <div class="flex-1 flex min-h-0 p-3 overflow-hidden {draggingPane ? 'select-none cursor-col-resize' : ''}">
        <Sidebar />
        <div
          role="separator"
          aria-orientation="vertical"
          aria-label="Resize sidebar"
          onpointerdown={(e) => startPaneResize('sidebar', e)}
          class="group w-3 shrink-0 flex items-center justify-center cursor-col-resize"
        >
          <span class="h-12 w-1 rounded-full transition-colors {draggingPane === 'sidebar' ? 'bg-fg/50' : 'bg-transparent group-hover:bg-fg/25'}"></span>
        </div>
        {#if store.viewMode === 'calendar'}
          <CalendarView />
        {:else}
          <MessageList />
          <div
            role="separator"
            aria-orientation="vertical"
            aria-label="Resize message list"
            onpointerdown={(e) => startPaneResize('list', e)}
            class="group w-3 shrink-0 flex items-center justify-center cursor-col-resize"
          >
            <span class="h-12 w-1 rounded-full transition-colors {draggingPane === 'list' ? 'bg-fg/50' : 'bg-transparent group-hover:bg-fg/25'}"></span>
          </div>
          <ThreadReader />
        {/if}
      </div>

      <ConnectAccountModal />
      <ComposeModal />
      <CommandPalette />
      <SettingsModal />

      {#if store.meetingAlert || store.undoSendState || store.toast}
        <div
          aria-live="polite"
          class="pointer-events-none fixed right-5 bottom-5 z-[60] flex flex-col items-end gap-2"
        >
          {#if store.meetingAlert}
            <div
              role="status"
              class="glass animate-toast-in pointer-events-auto relative flex w-[380px] items-center gap-3 overflow-hidden rounded-2xl border border-[#CFA867]/40 px-4 py-3 [--g-glass:var(--g-glass-strong)]"
            >
              <div class="flex size-8 shrink-0 items-center justify-center rounded-full border border-[#CFA867]/40 bg-[#CFA867]/15">
                <Calendar class="size-3.5 text-[#CFA867]" />
              </div>
              <div class="min-w-0 flex-1">
                <p class="text-[11px] font-semibold text-[#CFA867]">Meeting in {store.meetingAlert.minutes} min</p>
                <p class="truncate text-[13px] font-semibold text-fg">{store.meetingAlert.title}</p>
                <p class="truncate text-[11px] text-fg-3">{store.meetingAlert.accountLabel}</p>
              </div>
              {#if store.meetingAlert.meetingUrl}
                <a
                  href={store.meetingAlert.meetingUrl}
                  target="_blank"
                  rel="noopener noreferrer"
                  class="inline-flex h-7 items-center gap-1 rounded-full bg-fg text-bg px-3 text-[11.5px] font-semibold hover:opacity-90"
                >
                  <Video class="size-3" />
                  <span>Join</span>
                </a>
              {/if}
              <button
                type="button"
                onclick={() => (store.meetingAlert = null)}
                aria-label="Dismiss meeting alert"
                class="p-1 text-fg-3 hover:text-fg cursor-pointer"
              >
                <X class="size-3.5" />
              </button>
            </div>
          {/if}
          {#if store.undoSendState}
            <div
              role="status"
              class="glass animate-toast-in pointer-events-auto relative flex w-[360px] items-center gap-3 overflow-hidden rounded-2xl px-4 py-3 [--g-glass:var(--g-glass-strong)]"
            >
              <div class="flex size-8 shrink-0 items-center justify-center rounded-full border border-line-2 bg-bg/70 shadow-[inset_0_1px_0_var(--g-rim)]">
                <Send class="size-3.5 text-fg" />
              </div>
              <div class="min-w-0 flex-1">
                <p class="text-[11px] font-medium text-fg-3">Sending in {store.undoSendState.remaining}s</p>
                <p class="truncate text-[13px] font-medium text-fg">{store.undoSendState.toLabel}</p>
              </div>
              <button
                type="button"
                onclick={() => store.cancelUndoSend()}
                class="btn-ink rounded-full px-3 py-1 text-[12px] font-semibold transition-transform hover:-translate-y-px cursor-pointer"
              >
                Undo
              </button>
            </div>
          {/if}

          {#if store.toast}
            <div
              role="status"
              class="glass animate-toast-in pointer-events-auto relative flex w-[340px] items-start gap-3 overflow-hidden rounded-2xl px-4 py-3 [--g-glass:var(--g-glass-strong)]"
            >
              <div class="flex size-8 shrink-0 items-center justify-center rounded-full border border-line-2 bg-bg/70 shadow-[inset_0_1px_0_var(--g-rim)]">
                <CircleCheck class="size-3.5 text-accent" />
              </div>
              <div class="min-w-0 flex-1">
                <p class="text-[11px] font-medium text-fg-3">Updated</p>
                <p class="text-[13px] font-medium text-fg">{store.toast}</p>
              </div>
              <span
                aria-hidden="true"
                class="animate-shrink absolute inset-x-0 bottom-0 h-px origin-left bg-fg/40"
                style="animation-duration: 3200ms"
              ></span>
            </div>
          {/if}
        </div>
      {/if}
    </div>
  {/if}
</div>
