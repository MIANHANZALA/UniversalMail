<script>
  let { size = 28, subtitle = 'Open Source Desktop Mail' } = $props();
</script>

<div class="inline-flex items-center gap-2.5 select-none">
  <span
    style={`width: ${size}px; height: ${size}px;`}
    class="inline-flex items-center justify-center rounded-xl bg-fg text-bg shadow-sm shrink-0"
  >
    <svg viewBox="0 0 24 24" class="size-4" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
      <rect x="3" y="5" width="18" height="14" rx="3" />
      <path d="m4 7 8 6 8-6" />
    </svg>
  </span>
  <div class="leading-tight">
    <span class="font-display text-[15px] font-bold tracking-[-0.02em] text-fg block">UniversalMail</span>
    {#if subtitle}
      <span class="text-[11px] text-fg-3 block">{subtitle}</span>
    {/if}
  </div>
</div>
