<script>
  import { Check, ChevronDown } from 'lucide-svelte';

  let {
    value = $bindable(),
    options = [],
    placeholder = 'Select...',
    ariaLabel = 'Select option',
    onchange = null,
    compact = false
  } = $props();

  let open = $state(false);
  let rootEl = $state(null);

  const selectedLabel = $derived(
    options.find((o) => o.value === value)?.label || placeholder
  );

  function pick(nextVal) {
    value = nextVal;
    open = false;
    if (onchange) onchange(nextVal);
  }

  function handleWindowClick(e) {
    if (open && rootEl && !rootEl.contains(e.target)) {
      open = false;
    }
  }
</script>

<svelte:window onclick={handleWindowClick} />

<div bind:this={rootEl} class="relative inline-block {compact ? '' : 'w-full'}">
  <button
    type="button"
    aria-label={ariaLabel}
    aria-expanded={open}
    onclick={() => (open = !open)}
    class="inline-flex items-center justify-between gap-2 rounded-full border border-line-2 bg-[var(--g-card)] font-medium text-fg-2 backdrop-blur-md transition-[border-color,color] duration-300 hover:border-[var(--g-ghost-border)] hover:text-fg focus-visible:outline-2 focus-visible:outline-accent cursor-pointer {compact
      ? 'h-8 px-3 text-[12px]'
      : 'h-9 px-3.5 text-[13px] w-full text-fg'}"
  >
    <span class="truncate">{selectedLabel}</span>
    <ChevronDown class="size-3.5 text-fg-3 shrink-0 transition-transform duration-300 {open ? 'rotate-180' : ''}" />
  </button>

  {#if open}
    <div
      role="listbox"
      class="glass animate-pop-in absolute left-0 mt-1.5 min-w-[180px] w-full max-h-60 overflow-y-auto rounded-2xl p-1.5 z-50 [--g-glass:var(--g-glass-strong)]"
    >
      {#each options as opt (opt.value)}
        <button
          type="button"
          role="option"
          aria-selected={opt.value === value}
          onclick={() => pick(opt.value)}
          class="w-full flex items-center justify-between gap-2 rounded-xl px-3 py-2 text-left text-[13px] cursor-pointer transition-colors {opt.value === value
            ? 'bg-[var(--g-chip-on)] text-fg font-semibold'
            : 'text-fg-2 hover:bg-[var(--g-ghost-hover)] hover:text-fg'}"
        >
          <span class="truncate">{opt.label}</span>
          {#if opt.value === value}
            <Check class="size-3.5 text-fg shrink-0" />
          {/if}
        </button>
      {/each}
    </div>
  {/if}
</div>
