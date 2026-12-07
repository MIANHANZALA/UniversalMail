<script lang="ts">
  import { onMount } from 'svelte';
  import { mailStore } from '$lib/stores/mailStore.svelte';
  import { getTabSizing } from '$lib/utils/tabs';
  import { AlertCircle, ChevronLeft, ChevronRight, Mail, Pause, Plus, RefreshCw, WifiOff } from 'lucide-svelte';

  let scrollContainer: HTMLDivElement | undefined = $state();
  let canScrollLeft = $state(false);
  let canScrollRight = $state(false);

  // Pointer-based drag-and-drop state (works reliably in Tauri 2 / WebView2 on Windows)
  let pointerPendingId = $state<string | null>(null);
  let pointerIdActive: number | null = null;
  let pointerStartX = 0;
  let draggedAccountId = $state<string | null>(null);
  let dropTargetIndex = $state<number | null>(null);
  let dropSide = $state<'left' | 'right'>('left');
  let justDragged = false;
  let autoScrollRaf: number | null = null;
  let autoScrollSpeed = 0;

  const DRAG_THRESHOLD_PX = 6;
  const sizing = $derived(getTabSizing(mailStore.accounts.length));

  function updateOverflowIndicators() {
    if (!scrollContainer) {
      canScrollLeft = false;
      canScrollRight = false;
      return;
    }
    const { scrollLeft, scrollWidth, clientWidth } = scrollContainer;
    canScrollLeft = scrollLeft > 2;
    canScrollRight = scrollLeft + clientWidth < scrollWidth - 2;
  }

  function handleWheel(e: WheelEvent) {
    if (!scrollContainer) return;
    const delta = Math.abs(e.deltaX) > Math.abs(e.deltaY) ? e.deltaX : e.deltaY;
    if (delta !== 0) {
      e.preventDefault();
      scrollContainer.scrollLeft += delta;
      updateOverflowIndicators();
    }
  }

  function nudgeScroll(direction: -1 | 1) {
    if (!scrollContainer) return;
    scrollContainer.scrollBy({ left: direction * 180, behavior: 'smooth' });
  }

  function stopAutoScroll() {
    autoScrollSpeed = 0;
    if (autoScrollRaf !== null && typeof cancelAnimationFrame === 'function') {
      cancelAnimationFrame(autoScrollRaf);
      autoScrollRaf = null;
    }
  }

  function stepAutoScroll() {
    if (!scrollContainer || autoScrollSpeed === 0) {
      autoScrollRaf = null;
      return;
    }
    scrollContainer.scrollLeft += autoScrollSpeed;
    updateOverflowIndicators();
    if (typeof requestAnimationFrame === 'function') {
      autoScrollRaf = requestAnimationFrame(stepAutoScroll);
    }
  }

  function updateAutoScrollForPointer(clientX: number) {
    if (!scrollContainer) return;
    const rect = scrollContainer.getBoundingClientRect();
    const edgeThreshold = 48;
    if (clientX - rect.left < edgeThreshold && scrollContainer.scrollLeft > 0) {
      autoScrollSpeed = -8;
    } else if (
      rect.right - clientX < edgeThreshold &&
      scrollContainer.scrollLeft + scrollContainer.clientWidth < scrollContainer.scrollWidth
    ) {
      autoScrollSpeed = 8;
    } else {
      stopAutoScroll();
      return;
    }

    if (autoScrollRaf === null && typeof requestAnimationFrame === 'function') {
      autoScrollRaf = requestAnimationFrame(stepAutoScroll);
    }
  }

  function computeDropTargetFromPointer(clientX: number) {
    if (!scrollContainer || !draggedAccountId) return;
    const tabEls = Array.from(
      scrollContainer.querySelectorAll<HTMLElement>('[data-account-tab]')
    );
    if (tabEls.length === 0) return;

    for (let i = 0; i < tabEls.length; i++) {
      const rect = tabEls[i].getBoundingClientRect();
      const midpoint = rect.left + rect.width / 2;
      if (clientX <= rect.right || i === tabEls.length - 1) {
        dropTargetIndex = i;
        dropSide = clientX >= midpoint ? 'right' : 'left';
        return;
      }
    }
  }

  function handlePointerDown(e: PointerEvent, accountId: string) {
    // Only primary mouse button / touch / pen
    if (e.button !== undefined && e.button !== 0) return;
    pointerPendingId = accountId;
    pointerIdActive = e.pointerId ?? 0;
    pointerStartX = e.clientX;
    draggedAccountId = null;
    dropTargetIndex = null;
  }

  function handlePointerMove(e: PointerEvent) {
    if (!pointerPendingId || (e.pointerId ?? 0) !== pointerIdActive) return;

    const dx = Math.abs(e.clientX - pointerStartX);
    if (!draggedAccountId) {
      if (dx < DRAG_THRESHOLD_PX) return;
      draggedAccountId = pointerPendingId;
      const target = e.currentTarget as HTMLElement | null;
      if (target && typeof target.setPointerCapture === 'function') {
        try {
          target.setPointerCapture(e.pointerId);
        } catch {
          // Ignore if synthetic test event lacks active pointer
        }
      }
    }

    updateAutoScrollForPointer(e.clientX);
    computeDropTargetFromPointer(e.clientX);
  }

  function finishPointerDrag(e: PointerEvent, commit: boolean) {
    if (!pointerPendingId || (e.pointerId ?? 0) !== pointerIdActive) return;

    const target = e.currentTarget as HTMLElement | null;
    if (target && typeof target.releasePointerCapture === 'function') {
      try {
        if (target.hasPointerCapture?.(e.pointerId)) {
          target.releasePointerCapture(e.pointerId);
        }
      } catch {
        // Ignore
      }
    }

    if (commit && draggedAccountId && dropTargetIndex !== null) {
      const fromIdx = mailStore.accounts.findIndex((a) => a.id === draggedAccountId);
      if (fromIdx !== -1) {
        let insertIdx = dropSide === 'right' ? dropTargetIndex + 1 : dropTargetIndex;
        if (fromIdx < insertIdx) {
          insertIdx -= 1;
        }
        if (insertIdx !== fromIdx) {
          mailStore.reorderAccount(draggedAccountId, insertIdx);
        }
      }
      justDragged = true;
      setTimeout(() => {
        justDragged = false;
      }, 80);
    }

    pointerPendingId = null;
    pointerIdActive = null;
    draggedAccountId = null;
    dropTargetIndex = null;
    stopAutoScroll();
  }

  function handleTabClick(accountId: string) {
    if (justDragged) return;
    mailStore.selectAccountTab(accountId);
  }

  function handleTabKeydown(e: KeyboardEvent, idx: number, accountId: string) {
    if (e.key === 'Enter') {
      mailStore.selectAccountTab(accountId);
    } else if (e.altKey && e.key === 'ArrowLeft' && idx > 0) {
      e.preventDefault();
      mailStore.reorderAccount(accountId, idx - 1);
    } else if (e.altKey && e.key === 'ArrowRight' && idx < mailStore.accounts.length - 1) {
      e.preventDefault();
      mailStore.reorderAccount(accountId, idx + 1);
    }
  }

  function openAddAccount() {
    mailStore.editingAccountId = null;
    mailStore.showAccountModal = true;
  }

  function openEditAccount(e: MouseEvent, accountId: string) {
    e.stopPropagation();
    mailStore.editingAccountId = accountId;
    mailStore.showAccountModal = true;
  }

  onMount(() => {
    updateOverflowIndicators();
    if (!scrollContainer || typeof ResizeObserver === 'undefined') return;
    const ro = new ResizeObserver(() => updateOverflowIndicators());
    ro.observe(scrollContainer);
    return () => {
      ro.disconnect();
      stopAutoScroll();
    };
  });

  $effect(() => {
    const activeId = mailStore.activeAccountId;
    const _count = mailStore.accounts.length;
    void _count;
    queueMicrotask(() => {
      updateOverflowIndicators();
      if (!scrollContainer || mailStore.viewMode !== 'account' || draggedAccountId) return;
      const activeEl = scrollContainer.querySelector<HTMLElement>(`[data-account-tab="${activeId}"]`);
      activeEl?.scrollIntoView?.({ behavior: 'smooth', inline: 'nearest', block: 'nearest' });
    });
  });
</script>

<svelte:window
  onpointermove={handlePointerMove}
  onpointerup={(e) => finishPointerDrag(e, true)}
  onpointercancel={(e) => finishPointerDrag(e, false)}
/>

<div class="flex items-center flex-1 min-w-0 gap-1">
  {#if canScrollLeft}
    <button
      type="button"
      onclick={() => nudgeScroll(-1)}
      aria-label="Scroll accounts left"
      title="Scroll accounts left"
      class="w-6 h-7 rounded flex items-center justify-center shrink-0 text-[var(--um-text-secondary)] hover:text-[var(--um-text-primary)] hover:bg-[var(--um-bg-hover)] transition-colors cursor-pointer"
    >
      <ChevronLeft class="w-3.5 h-3.5" />
    </button>
  {/if}

  <div class="relative flex-1 min-w-0">
    <div
      bind:this={scrollContainer}
      onscroll={updateOverflowIndicators}
      onwheel={handleWheel}
      role="tablist"
      tabindex="-1"
      aria-label="Gmail Accounts"
      class="flex items-end gap-0.5 overflow-x-auto no-scrollbar pt-1.5 min-w-0 touch-pan-x"
    >
      {#each mailStore.accounts as account, idx (account.id)}
        {@const isActive =
          mailStore.viewMode === 'account' &&
          mailStore.activeAccountId === account.id &&
          !mailStore.showSettings}
        {@const isDragging = draggedAccountId === account.id}
        {@const isDropTarget = dropTargetIndex === idx && draggedAccountId !== account.id}
        <div
          role="tab"
          tabindex="0"
          data-account-tab={account.id}
          aria-selected={isActive}
          onpointerdown={(e) => handlePointerDown(e, account.id)}
          onclick={() => handleTabClick(account.id)}
          onkeydown={(e) => handleTabKeydown(e, idx, account.id)}
          ondblclick={(e) => openEditAccount(e, account.id)}
          title={`${account.customLabel} (${account.email}) — Drag to reorder, double-click to configure`}
          style={`flex: 1 1 ${sizing.basis}px; min-width: ${sizing.minWidth}px; max-width: ${sizing.maxWidth}px;`}
          class="group relative flex items-center gap-1.5 px-2.5 h-9 rounded-t-lg text-xs font-medium cursor-grab active:cursor-grabbing select-none transition-all duration-150 border-t border-x {isDragging
            ? 'opacity-50 scale-[0.98] ring-1 ring-[var(--um-accent)] z-20'
            : 'opacity-100'} {isActive
            ? 'bg-[var(--um-bg-active)] text-[var(--um-text-primary)] border-[var(--um-border-strong)] z-10'
            : 'bg-transparent text-[var(--um-text-secondary)] border-transparent hover:bg-[var(--um-bg-hover)] hover:text-[var(--um-text-primary)]'}"
        >
          {#if isDropTarget}
            <span
              data-drop-indicator={dropSide}
              class="pointer-events-none absolute top-1 bottom-1 w-[2px] rounded-full bg-[var(--um-accent)] z-30 {dropSide ===
              'left'
                ? '-left-[2px]'
                : '-right-[2px]'}"
            ></span>
          {/if}

          {#if isActive}
            <span
              class="absolute top-0 left-2 right-2 h-[2px] rounded-full"
              style={`background-color: ${account.color}`}
            ></span>
          {/if}

          {#if !isActive && idx > 0}
            <span class="absolute left-0 top-2 bottom-2 w-px bg-[var(--um-border-subtle)] opacity-70 group-hover:opacity-0"></span>
          {/if}

          <span
            class="w-2 h-2 rounded-full shrink-0"
            style={`background-color: ${account.color}`}
          ></span>
          <Mail class="w-3.5 h-3.5 shrink-0 opacity-75 hidden sm:block" />

          <span class="flex-1 min-w-0 truncate">{account.customLabel}</span>

          {#if account.status === 'syncing'}
            <RefreshCw class="w-3 h-3 text-[var(--um-accent)] animate-spin shrink-0" />
          {:else if account.status === 'needs_reconnect' || account.status === 'error'}
            <AlertCircle class="w-3.5 h-3.5 text-[#f59e0b] shrink-0" />
          {:else if account.status === 'offline'}
            <WifiOff class="w-3 h-3 text-[var(--um-text-muted)] shrink-0" />
          {:else if account.status === 'paused'}
            <Pause class="w-3 h-3 text-[var(--um-text-muted)] shrink-0" />
          {/if}

          {#if account.unreadCount > 0}
            <span
              class="px-1.5 rounded-full text-[10px] font-semibold leading-4 shrink-0 {isActive
                ? 'bg-[var(--um-accent)] text-white'
                : 'bg-[var(--um-bg-badge)] text-[var(--um-text-body)]'}"
            >
              {account.unreadCount}
            </span>
          {/if}
        </div>
      {/each}
    </div>

    {#if canScrollLeft}
      <div
        class="pointer-events-none absolute inset-y-0 left-0 w-5"
        style="background: linear-gradient(to right, var(--um-bg-app), transparent);"
      ></div>
    {/if}
    {#if canScrollRight}
      <div
        class="pointer-events-none absolute inset-y-0 right-0 w-6"
        style="background: linear-gradient(to left, var(--um-bg-app), transparent);"
      ></div>
    {/if}
  </div>

  {#if canScrollRight}
    <button
      type="button"
      onclick={() => nudgeScroll(1)}
      aria-label="Scroll accounts right"
      title="Scroll accounts right"
      class="w-6 h-7 rounded flex items-center justify-center shrink-0 text-[var(--um-text-secondary)] hover:text-[var(--um-text-primary)] hover:bg-[var(--um-bg-hover)] transition-colors cursor-pointer"
    >
      <ChevronRight class="w-3.5 h-3.5" />
    </button>
  {/if}

  <button
    type="button"
    onclick={openAddAccount}
    title="Add Gmail Account"
    aria-label="Add Gmail Account"
    class="flex items-center justify-center w-7 h-7 rounded-md text-[var(--um-text-secondary)] hover:text-[var(--um-text-primary)] hover:bg-[var(--um-bg-hover)] border border-transparent hover:border-[var(--um-border-strong)] transition-colors shrink-0 cursor-pointer"
  >
    <Plus class="w-4 h-4" />
  </button>
</div>
