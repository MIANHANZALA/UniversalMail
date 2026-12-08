<script>
  let {
    options = [],
    value = $bindable(),
    onchange = null,
    label = 'Options',
    size = 'md',
    role = 'radiogroup',
    className = ''
  } = $props();

  let rootEl = $state(null);
  let thumb = $state(null);

  $effect(() => {
    const root = rootEl;
    const _v = value;
    const _len = options.length;
    if (!root || _len === 0) return;

    const place = () => {
      const el = root.querySelector('[data-on="true"]');
      if (el) {
        thumb = { x: el.offsetLeft, w: el.offsetWidth };
      }
    };
    place();
    if (typeof ResizeObserver === 'undefined') return;
    const ro = new ResizeObserver(place);
    ro.observe(root);
    return () => ro.disconnect();
  });

  function pick(v) {
    value = v;
    if (onchange) onchange(v);
  }
</script>

<div
  bind:this={rootEl}
  {role}
  aria-label={label}
  class="relative inline-flex items-center rounded-full border border-line-2 bg-[var(--g-ghost-hover)]/60 p-[3px] shadow-[inset_0_1px_0_var(--g-rim-low)] backdrop-blur-sm {size ===
  'sm'
    ? 'h-8'
    : 'h-9'} {className}"
>
  {#if thumb}
    <span
      aria-hidden="true"
      class="absolute top-[3px] bottom-[3px] left-0 rounded-full border border-[var(--g-chip-border)] bg-bg shadow-[inset_0_1px_0_var(--g-rim),0_4px_14px_rgb(0_0_0/0.12)] transition-[transform,width] duration-500 ease-brand"
      style={`width: ${thumb.w}px; transform: translateX(${thumb.x}px);`}
    ></span>
  {/if}

  {#each options as o (o.value)}
    {@const on = o.value === value}
    <button
      type="button"
      role={role === 'tablist' ? 'tab' : 'radio'}
      aria-checked={role === 'tablist' ? undefined : on}
      aria-selected={role === 'tablist' ? on : undefined}
      data-on={on}
      onclick={() => pick(o.value)}
      class="relative z-10 inline-flex h-full items-center gap-1.5 rounded-full font-semibold whitespace-nowrap transition-colors duration-300 cursor-pointer {size ===
      'sm'
        ? 'px-2.5 text-[11.5px]'
        : 'px-3.5 text-[12.5px]'} {on ? 'text-fg' : 'text-fg-3 hover:text-fg'}"
    >
      {o.label}
      {#if o.count !== undefined}
        <span class="font-mono text-[10.5px] text-fg-3">{o.count}</span>
      {/if}
    </button>
  {/each}
</div>
