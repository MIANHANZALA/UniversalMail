<script>
  let { provider = 'custom', size = 14 } = $props();
</script>

{#if provider === 'google'}
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none" aria-hidden="true">
    <path d="M21.8 12.2c0-.7-.1-1.4-.2-2H12v3.8h5.5c-.2 1.2-1 2.3-2.1 3v2.5h3.4c2-1.8 3-4.5 3-7.3z" fill="#4285F4" />
    <path d="M12 22c2.7 0 5-.9 6.6-2.5l-3.4-2.5c-.9.6-2 1-3.2 1-2.5 0-4.6-1.7-5.3-4H3.2v2.6C4.9 19.9 8.2 22 12 22z" fill="#34A853" />
    <path d="M6.7 14c-.2-.6-.3-1.3-.3-2s.1-1.4.3-2V7.4H3.2C2.4 8.8 2 10.4 2 12s.4 3.2 1.2 4.6L6.7 14z" fill="#FBBC05" />
    <path d="M12 6c1.5 0 2.8.5 3.8 1.5l2.8-2.8C17 3.1 14.7 2 12 2 8.2 2 4.9 4.1 3.2 7.4L6.7 10c.7-2.3 2.8-4 5.3-4z" fill="#EA4335" />
  </svg>
{:else if provider === 'apple'}
  <svg width={size} height={size} viewBox="0 0 24 24" fill="currentColor" class="text-[#60a5fa]" aria-hidden="true">
    <path d="M16.37 12.64c-.02-2.2 1.8-3.26 1.88-3.31-1.03-1.5-2.62-1.7-3.18-1.73-1.34-.14-2.64.8-3.32.8-.69 0-1.74-.78-2.87-.76-1.46.02-2.82.86-3.57 2.17-1.54 2.67-.39 6.61 1.09 8.77.73 1.06 1.59 2.24 2.72 2.2 1.1-.04 1.52-.71 2.85-.71 1.32 0 1.71.71 2.86.68 1.18-.02 1.93-1.06 2.64-2.12.84-1.22 1.18-2.41 1.2-2.47-.03-.01-2.28-.87-2.3-3.52zm-2.19-6.48c.6-.73 1.01-1.74.9-2.76-.87.04-1.94.58-2.56 1.31-.55.64-1.04 1.67-.91 2.66.98.08 1.97-.49 2.57-1.21z" />
  </svg>
{:else if provider === 'outlook'}
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none" aria-hidden="true">
    <rect x="2" y="3" width="9" height="9" rx="1.5" fill="#0ea5e9" />
    <rect x="13" y="3" width="9" height="9" rx="1.5" fill="#38bdf8" />
    <rect x="2" y="14" width="9" height="7" rx="1.5" fill="#0284c7" />
    <rect x="13" y="14" width="9" height="7" rx="1.5" fill="#7dd3fc" />
  </svg>
{:else if provider === 'hostinger'}
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none" aria-hidden="true">
    <path d="M5 4h4.2v6.2h5.6V4H19v16h-4.2v-6.2H9.2V20H5V4z" fill="#a855f7" />
  </svg>
{:else if provider === 'zoho'}
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none" aria-hidden="true">
    <rect x="3" y="5" width="18" height="14" rx="3" stroke="#f59e0b" stroke-width="2" />
    <path d="M7 9h10l-10 6h10" stroke="#f59e0b" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" />
  </svg>
{:else}
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none" aria-hidden="true">
    <rect x="3" y="5" width="18" height="14" rx="2.5" stroke="#d4a853" stroke-width="1.8" />
    <path d="M4 7l8 6 8-6" stroke="#d4a853" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" />
  </svg>
{/if}
