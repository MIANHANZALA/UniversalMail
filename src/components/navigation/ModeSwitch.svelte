<script lang="ts">
  import { mailStore } from '$lib/stores/mailStore.svelte';
  import type { ThemePreference } from '$lib/types/mail';

  interface Props {
    compact?: boolean;
    class?: string;
  }

  let { compact = true, class: className = '' }: Props = $props();

  const MODES: ThemePreference[] = ['system', 'light', 'dark'];
  const LABELS: Record<ThemePreference, string> = {
    system: 'System',
    light: 'Light',
    dark: 'Dark'
  };

  let index = $derived(Math.max(0, MODES.indexOf(mailStore.settings.theme)));
</script>

<div
  role="group"
  aria-label="Colour mode"
  class="relative inline-grid grid-cols-3 rounded-full border border-line-2 bg-[var(--g-ghost-hover)] p-[3px] {compact ? 'h-8' : 'h-10'} {className}"
>
  <span
    aria-hidden="true"
    class="absolute top-[3px] bottom-[3px] left-[3px] rounded-full border border-line-2 bg-bg shadow-card transition-transform duration-500 ease-brand"
    style="width: calc((100% - 6px) / 3); transform: translateX({index * 100}%);"
  ></span>

  {#each MODES as m (m)}
    {@const active = mailStore.settings.theme === m}
    <button
      type="button"
      aria-pressed={active}
      aria-label={LABELS[m]}
      title="{LABELS[m]} mode"
      onclick={() => mailStore.setTheme(m)}
      class="relative z-10 flex items-center justify-center rounded-full font-semibold transition-colors cursor-pointer {compact ? 'w-8' : 'min-w-20 px-3 text-[13px]'} {active ? 'text-fg' : 'text-fg-3 hover:text-fg'}"
    >
      {#if compact}
        <svg
          viewBox="0 0 20 20"
          class="size-[15px]"
          fill="none"
          stroke="currentColor"
          stroke-width="1.6"
          stroke-linecap="round"
          stroke-linejoin="round"
          aria-hidden="true"
        >
          {#if m === 'system'}
            <path d="M3.5 4.5h13v8.5h-13zM7.5 16.5h5M10 13v3.5" />
          {:else if m === 'light'}
            <circle cx="10" cy="10" r="3.2" />
            <path d="M10 2.5v2M10 15.5v2M2.5 10h2M15.5 10h2M4.7 4.7l1.4 1.4M13.9 13.9l1.4 1.4M4.7 15.3l1.4-1.4M13.9 6.1l1.4-1.4" />
          {:else}
            <path d="M15.8 12.4A6.5 6.5 0 0 1 7.6 4.2a6.5 6.5 0 1 0 8.2 8.2Z" />
          {/if}
        </svg>
      {:else}
        {LABELS[m]}
      {/if}
    </button>
  {/each}
</div>
