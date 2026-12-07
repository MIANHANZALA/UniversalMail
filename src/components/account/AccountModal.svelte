<script lang="ts">
  import { ACCOUNT_COLORS, mailStore } from '$lib/stores/mailStore.svelte';
  import { fetchEmails, triggerGoogleOAuth } from '$lib/services/tauriBridge';
  import { AlertCircle, CheckCircle2, ExternalLink, Shield, X } from 'lucide-svelte';

  let oauthError = $state<{ code: string; message: string } | null>(null);
  let oauthBusy = $state(false);

  const editingAccount = $derived(
    mailStore.editingAccountId ? mailStore.getAccountById(mailStore.editingAccountId) ?? null : null
  );

  let editLabel = $state('');
  let editColor = $state(ACCOUNT_COLORS[0]);
  let editInterval = $state(120);
  let confirmRemove = $state(false);
  let removingBusy = $state(false);

  $effect(() => {
    if (editingAccount) {
      editLabel = editingAccount.customLabel;
      editColor = editingAccount.color;
      editInterval = editingAccount.syncIntervalSecs;
      confirmRemove = false;
    }
    oauthError = null;
  });

  async function handleConfirmRemove() {
    if (!editingAccount || removingBusy) return;
    removingBusy = true;
    try {
      await mailStore.removeAccount(editingAccount.id);
      mailStore.showAccountModal = false;
    } catch (err) {
      mailStore.showToast(`Failed to remove account: ${String(err)}`);
    } finally {
      removingBusy = false;
    }
  }

  function errorTitleFor(code: string): string {
    switch (code) {
      case 'OAUTH_CANCELLED':
        return 'Sign-In Cancelled';
      case 'INVALID_CREDENTIALS':
        return 'Invalid OAuth Configuration';
      case 'INVALID_OAUTH_STATE':
        return 'Security Check Failed (Invalid State)';
      case 'TOKEN_EXCHANGE_FAILED':
        return 'Token Exchange Failed';
      case 'AUTH_EXPIRED':
        return 'Authentication Expired';
      case 'API_PERMISSION_DENIED':
        return 'Gmail API Permission Denied';
      case 'NETWORK_ERROR':
        return 'Network Connection Error';
      default:
        return 'Authentication Notice';
    }
  }

  async function handleStartGoogleOAuth() {
    oauthBusy = true;
    oauthError = null;
    const result = await triggerGoogleOAuth();
    oauthBusy = false;

    if (result.ok) {
      mailStore.upsertConnectedAccount(result.account);
      const syncedEmails = await fetchEmails();
      mailStore.setEmails(syncedEmails);
      mailStore.showAccountModal = false;
    } else {
      oauthError = { code: result.code, message: result.message };
    }
  }

  function handleSaveEdit() {
    if (!editingAccount) return;
    mailStore.updateAccountMeta(editingAccount.id, editLabel, editColor, editInterval);
    mailStore.showAccountModal = false;
  }
</script>

{#if mailStore.showAccountModal}
  <div class="fixed inset-0 z-50 flex items-center justify-center p-4">
    <div
      class="absolute inset-0 animate-fade-in bg-[rgb(10_10_12/0.28)] dark:bg-black/60 backdrop-blur-sm"
      onclick={() => (mailStore.showAccountModal = false)}
      aria-hidden="true"
    ></div>

    <div
      role="dialog"
      aria-modal="true"
      class="glass relative w-full max-w-lg rounded-[24px] overflow-hidden animate-dialog-in [--g-glass:var(--g-glass-strong)]"
    >
      <div class="px-5 py-4 border-b border-line flex items-center justify-between">
        <h3 class="font-display text-base font-bold tracking-tight text-fg">
          {editingAccount ? `Configure ${editingAccount.customLabel}` : 'Connect Gmail Account'}
        </h3>
        <button
          type="button"
          onclick={() => (mailStore.showAccountModal = false)}
          aria-label="Close modal"
          class="size-8 rounded-full flex items-center justify-center text-fg-2 hover:text-fg hover:bg-[var(--g-ghost-hover)] transition-colors cursor-pointer"
        >
          <X class="size-4" />
        </button>
      </div>

      {#if editingAccount}
        <div class="p-5 space-y-4 text-xs">
          <div>
            <div class="text-fg-3 mb-1.5 font-medium">Gmail Address</div>
            <div class="font-mono text-fg-2 bg-bg/60 border border-line-2 rounded-xl px-3.5 py-2">
              {editingAccount.email}
            </div>
          </div>

          <div>
            <label for="acc-label" class="block text-fg-2 mb-1.5 font-medium">Tab Label</label>
            <input
              id="acc-label"
              type="text"
              bind:value={editLabel}
              class="w-full bg-bg/70 border border-line-2 rounded-xl px-3.5 py-2 text-fg focus:outline-none focus:border-[var(--g-chip-border)]"
            />
          </div>

          <div>
            <div class="text-fg-2 mb-2 font-medium">Tab &amp; Unified Inbox Accent Color</div>
            <div class="flex items-center gap-2">
              {#each ACCOUNT_COLORS as swatch}
                <button
                  type="button"
                  onclick={() => (editColor = swatch)}
                  aria-label={`Select color ${swatch}`}
                  class="size-6 rounded-full cursor-pointer transition-transform {editColor === swatch
                    ? 'ring-2 ring-fg scale-110'
                    : 'opacity-80 hover:opacity-100'}"
                  style={`background-color: ${swatch}`}
                ></button>
              {/each}
            </div>
          </div>

          <div>
            <label for="acc-interval" class="block text-fg-2 mb-1.5 font-medium">Sync Interval (seconds, min 30s)</label>
            <input
              id="acc-interval"
              type="number"
              min="30"
              max="3600"
              bind:value={editInterval}
              class="w-32 bg-bg/70 border border-line-2 rounded-xl px-3.5 py-2 text-fg focus:outline-none focus:border-[var(--g-chip-border)]"
            />
          </div>

          {#if confirmRemove}
            <div class="p-3.5 rounded-2xl bg-[var(--um-bg-banner-error)] border border-[var(--um-border-error)] text-[11px] text-[var(--um-text-error)] space-y-2.5">
              <p class="font-medium">
                Remove this Gmail account? Its locally stored emails and associated data will also be deleted.
              </p>
              <div class="flex justify-end gap-2">
                <button
                  type="button"
                  onclick={() => (confirmRemove = false)}
                  class="px-3 py-1 rounded-full bg-bg border border-line-2 text-fg cursor-pointer"
                >
                  Keep Account
                </button>
                <button
                  type="button"
                  disabled={removingBusy}
                  onclick={handleConfirmRemove}
                  class="px-3 py-1 rounded-full bg-hot text-white font-semibold disabled:opacity-50 cursor-pointer"
                >
                  {removingBusy ? 'Removing...' : 'Yes, Remove Account'}
                </button>
              </div>
            </div>
          {/if}

          <div class="pt-2 flex items-center justify-between gap-2">
            <button
              type="button"
              onclick={() => (confirmRemove = true)}
              class="px-3.5 h-8.5 rounded-full bg-transparent border border-hot/40 text-hot hover:bg-hot/10 font-medium transition-colors cursor-pointer"
            >
              Remove Account
            </button>
            <div class="flex gap-2">
              <button
                type="button"
                onclick={() => (mailStore.showAccountModal = false)}
                class="px-4 h-8.5 rounded-full bg-bg/60 border border-line-2 text-fg-2 hover:text-fg transition-colors cursor-pointer"
              >
                Cancel
              </button>
              <button
                type="button"
                onclick={handleSaveEdit}
                class="btn-ink px-5 h-8.5 rounded-full font-semibold cursor-pointer"
              >
                Save Changes
              </button>
            </div>
          </div>
        </div>
      {:else}
        <div class="p-5 space-y-4 text-xs">
          <div class="p-4 rounded-2xl bg-bg/60 border border-line-2 space-y-2">
            <div class="flex items-center justify-between">
              <span class="font-semibold text-fg flex items-center gap-1.5">
                <Shield class="size-4 text-fg-2" />
                Google Desktop OAuth 2.0 (PKCE)
              </span>
              {#if mailStore.oauthStatus.configured}
                <span class="inline-flex items-center gap-1 text-[11px] text-[var(--st-done)] font-medium">
                  <CheckCircle2 class="size-3.5" /> Configured
                </span>
              {:else}
                <span class="inline-flex items-center gap-1 text-[11px] text-[var(--st-warn)] font-medium">
                  <AlertCircle class="size-3.5" /> Config Missing
                </span>
              {/if}
            </div>

            <div class="text-[11px] text-fg-2 space-y-1">
              <div>
                Project ID:
                <span class="font-mono text-fg">{mailStore.oauthStatus.project_id ?? 'Not set'}</span>
              </div>
              <div>
                Config Path:
                <span class="font-mono text-fg-2">{mailStore.oauthStatus.config_path_hint}</span>
              </div>
              <div>
                Scope:
                <span class="font-mono text-[var(--um-link)]">{mailStore.oauthStatus.scopes.join(', ')}</span>
              </div>
            </div>
          </div>

          <div class="p-3.5 rounded-2xl bg-[var(--um-bg-banner-warn)] border border-[var(--um-border-warn)] text-[11px] text-[var(--um-text-warn-sub)]">
            <strong>Google External Testing Notice:</strong>
            {mailStore.oauthStatus.external_testing_notice}
          </div>

          <p class="text-[11px] text-fg-2 leading-relaxed">
            UniversalMail opens your system default browser (never an embedded WebView), binds an ephemeral local
            loopback callback (<code class="font-mono text-fg">127.0.0.1</code>), verifies PKCE + CSPRNG state, and stores
            refresh tokens exclusively in Windows Credential Manager.
          </p>

          {#if oauthError}
            <div class="p-3.5 rounded-2xl bg-[var(--um-bg-banner-error)] border border-[var(--um-border-error)] text-[11px] text-[var(--um-text-error-sub)] space-y-1">
              <div class="font-semibold text-[var(--um-text-error)]">{errorTitleFor(oauthError.code)}</div>
              <div>{oauthError.message}</div>
            </div>
          {/if}

          <div class="pt-1 flex justify-end gap-2">
            <button
              type="button"
              onclick={() => (mailStore.showAccountModal = false)}
              class="px-4 h-8.5 rounded-full bg-bg/60 border border-line-2 text-fg-2 hover:text-fg transition-colors cursor-pointer"
            >
              Close
            </button>
            <button
              type="button"
              data-magnetic
              disabled={oauthBusy || !mailStore.oauthStatus.configured}
              onclick={handleStartGoogleOAuth}
              class="btn-ink flex items-center gap-1.5 px-5 h-9 rounded-full disabled:opacity-50 font-semibold transition-[transform,translate,box-shadow,background] duration-300 ease-brand hover:-translate-y-px active:scale-[0.97] cursor-pointer"
            >
              <ExternalLink class="size-3.5" />
              <span>{oauthBusy ? 'Waiting for Google Sign-In...' : 'Continue with Google'}</span>
            </button>
          </div>
        </div>
      {/if}
    </div>
  </div>
{/if}
