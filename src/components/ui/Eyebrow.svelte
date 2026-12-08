<script>
  let { children, className = '' } = $props();
</script>

<span class="glass inline-flex items-center gap-2.5 rounded-full py-1 pr-4 pl-1 text-[13px] font-medium text-fg {className}">
  <span class="flex size-6 items-center justify-center rounded-full bg-[var(--g-chip-on)]">
    <span class="live-dot" aria-hidden="true"></span>
  </span>
  {@render children?.()}
</span>
