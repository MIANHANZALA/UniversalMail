<script>
  import { store } from '$lib/store.svelte.js';
  import BrandLogo from './ui/BrandLogo.svelte';
  import { Lock } from 'lucide-svelte';

  let pin = $state('');
  let error = $state('');
  let busy = $state(false);

  async function handleUnlock(e) {
    e.preventDefault();
    busy = true;
    error = '';
    try {
      await store.unlock(pin);
      pin = '';
    } catch (err) {
      error = err.message || 'Incorrect PIN';
    } finally {
      busy = false;
    }
  }
</script>

<div class="relative z-10 h-screen w-screen flex items-center justify-center p-4">
  <form
    onsubmit={handleUnlock}
    class="glass animate-dialog-in w-full max-w-sm rounded-[24px] p-7 text-center space-y-5 [--g-glass:var(--g-glass-strong)]"
  >
    <div class="flex justify-center">
      <BrandLogo size={44} showWordmark={false} />
    </div>
    <div>
      <div class="inline-flex items-center gap-1.5 text-xs font-medium text-fg-3 mb-1">
        <Lock class="size-3.5" />
        <span>Local vault sealed</span>
      </div>
      <h1 class="font-display text-xl font-bold tracking-[-0.02em] text-fg">UniversalMail locked</h1>
      <p class="text-xs text-fg-3 mt-1">Enter your local PIN to unlock your mailboxes.</p>
    </div>
    <input
      type="password"
      bind:value={pin}
      placeholder="Enter PIN"
      class="w-full h-11 px-4 rounded-xl bg-bg/70 border border-line-2 focus:border-[var(--g-ghost-border)] text-center text-sm text-fg focus:outline-none"
    />
    {#if error}
      <div class="text-xs text-hot">{error}</div>
    {/if}
    <button
      type="submit"
      disabled={busy || !pin}
      class="btn-ink w-full h-11 rounded-full text-[13.5px] font-semibold cursor-pointer disabled:opacity-45"
    >
      {busy ? 'Unlocking...' : 'Unlock'}
    </button>
  </form>
</div>
