<script>
  import { store } from '$lib/store.svelte.js';
  import { api } from '$lib/api.js';
  import ProviderIcon from './ui/ProviderIcon.svelte';
  import Segmented from './ui/Segmented.svelte';
  import { AlertCircle, CheckCircle2, ExternalLink, FileJson, Loader2, Shield, X } from 'lucide-svelte';

  let selectedProvider = $state('google');
  let email = $state('');
  let displayName = $state('');
  let customLabel = $state('');
  let authMode = $state('oauth2');
  let password = $state('');
  let imapHost = $state('imap.gmail.com');
  let imapPort = $state(993);
  let imapSecure = $state(true);
  let smtpHost = $state('smtp.gmail.com');
  let smtpPort = $state(465);
  let smtpSecure = $state(true);
  let zohoRegion = $state('com');

  let oauthClientId = $state('');
  let oauthClientSecret = $state('');
  let editOAuthClient = $state(false);
  let jsonFileInput = $state(null);

  let batchMode = $state(false);
  let batchText = $state('');
  let keepOpen = $state(true);

  let testing = $state(false);
  let saving = $state(false);
  let testResult = $state(null);
  let lastSuccessMsg = $state('');
  let errorMsg = $state('');

  const ZOHO_REGIONS = [
    { value: 'com', label: 'Global (.com)' },
    { value: 'eu', label: 'Europe (.eu)' },
    { value: 'in', label: 'India (.in)' },
    { value: 'com.au', label: 'Australia (.com.au)' }
  ];

  const activePreset = $derived(
    store.providers.find((p) => p.id === selectedProvider) || {
      id: 'custom',
      name: 'Custom IMAP / SMTP',
      shortName: 'IMAP',
      authModes: ['password'],
      defaultAuthMode: 'password',
      setupHint: ''
    }
  );

  const authModeOptions = $derived(
    activePreset.authModes.map((m) => ({
      value: m,
      label: m === 'oauth2' ? 'OAuth 2.0 (1-Click)' : m === 'app_password' ? 'App Password' : 'Password'
    }))
  );

  const hasSavedOAuth = $derived(
    authMode === 'oauth2' && Boolean(store.savedOAuth?.[selectedProvider]?.configured)
  );

  function selectProvider(id) {
    selectedProvider = id;
    batchMode = false;
    const p = store.providers.find((x) => x.id === id);
    if (p) {
      imapHost = p.imapHost;
      imapPort = p.imapPort;
      imapSecure = p.imapSecure;
      smtpHost = p.smtpHost;
      smtpPort = p.smtpPort;
      smtpSecure = p.smtpSecure;
      authMode = p.defaultAuthMode;
    }
    editOAuthClient = false;
    testResult = null;
    errorMsg = '';
  }

  function pickZohoRegion(tld) {
    zohoRegion = tld;
    imapHost = `imappro.zoho.${tld}`;
    smtpHost = `smtppro.zoho.${tld}`;
  }

  async function handleEmailBlur() {
    if (!email.includes('@')) return;
    try {
      const res = await api.detectProvider(email);
      if (res.provider && res.provider !== 'custom') {
        selectProvider(res.provider);
      }
    } catch {}
  }

  async function handleJsonUpload(e) {
    const file = e.currentTarget.files?.[0];
    if (!file) return;
    errorMsg = '';
    try {
      const jsonText = await file.text();
      const res = await api.saveOAuthClient({ provider: selectedProvider, jsonText });
      if (res.savedOAuth) store.savedOAuth = res.savedOAuth;
      editOAuthClient = false;
      lastSuccessMsg = 'Saved OAuth JSON to local vault. Click Sign in below for each Gmail account.';
    } catch (err) {
      errorMsg = err.message || 'Invalid OAuth JSON file';
    } finally {
      e.currentTarget.value = '';
    }
  }

  async function handleTest() {
    testing = true;
    testResult = null;
    errorMsg = '';
    try {
      testResult = await api.testConnection({
        email,
        authMode,
        imapHost,
        imapPort,
        imapSecure,
        smtpHost,
        smtpPort,
        smtpSecure,
        credentials: { username: email, password }
      });
    } catch (e) {
      errorMsg = e.message || 'Connection test failed';
    } finally {
      testing = false;
    }
  }

  async function handleBatchConnect() {
    const lines = batchText
      .split(/\r?\n/)
      .map((l) => l.trim())
      .filter((l) => l && !l.startsWith('#'));

    const items = lines
      .map((line) => {
        const parts = line.split(/[,\t|]/).map((s) => s.trim());
        return {
          email: parts[0] || '',
          password: parts[1] || '',
          customLabel: parts[2] || '',
          zohoRegion
        };
      })
      .filter((x) => x.email && x.password);

    if (items.length === 0) {
      errorMsg = 'Enter at least one line as: email@domain.com, app_password';
      return;
    }

    saving = true;
    errorMsg = '';
    lastSuccessMsg = '';
    try {
      const res = await api.connectBatch(items);
      await store.refreshWorkspace(true);
      if (res.connectedCount > 0) {
        lastSuccessMsg = `Connected ${res.connectedCount} mailbox${res.connectedCount === 1 ? '' : 'es'}.`;
      }
      if (res.failed && res.failed.length > 0) {
        errorMsg = res.failed.map((f) => `${f.email}: ${f.error}`).join(' | ');
      } else if (!keepOpen) {
        store.showConnectModal = false;
      } else {
        batchText = '';
      }
    } catch (e) {
      errorMsg = e.message || 'Batch connect failed';
    } finally {
      saving = false;
    }
  }

  async function handleConnect() {
    if (batchMode) {
      await handleBatchConnect();
      return;
    }

    saving = true;
    errorMsg = '';
    lastSuccessMsg = '';
    try {
      let connectedEmail = email;
      if (authMode === 'oauth2') {
        const res = await api.connectOAuth({
          provider: selectedProvider,
          email: email.trim(),
          displayName: displayName.trim() || undefined,
          customLabel: customLabel.trim() || undefined,
          clientId: oauthClientId.trim() || undefined,
          clientSecret: oauthClientSecret.trim() || undefined
        });
        if (res.savedOAuth) store.savedOAuth = res.savedOAuth;
        connectedEmail = res.account?.email || email;
      } else {
        await api.connectAccount({
          provider: selectedProvider,
          email,
          displayName: displayName || email.split('@')[0],
          customLabel: customLabel || email,
          authMode,
          imapHost,
          imapPort,
          imapSecure,
          smtpHost,
          smtpPort,
          smtpSecure,
          password
        });
      }

      await store.refreshWorkspace(true);
      email = '';
      password = '';
      customLabel = '';
      displayName = '';
      testResult = null;

      if (keepOpen) {
        lastSuccessMsg = `Connected ${connectedEmail}. Ready for your next account.`;
      } else {
        store.showConnectModal = false;
      }
      store.showToast(`Connected ${connectedEmail}`);
    } catch (e) {
      errorMsg = e.message || 'Failed to connect mailbox';
    } finally {
      saving = false;
    }
  }
</script>

{#if store.showConnectModal}
  <div class="fixed inset-0 z-50 flex items-center justify-center p-3 sm:p-4">
    <div
      class="animate-fade-in absolute inset-0 bg-[rgb(10_10_12/0.28)] dark:bg-black/60 backdrop-blur-sm"
      onclick={() => (store.showConnectModal = false)}
      role="presentation"
    ></div>

    <div
      role="dialog"
      aria-modal="true"
      aria-label="Add mailbox"
      class="glass animate-dialog-in relative w-full max-w-2xl rounded-[24px] overflow-hidden [--g-glass:var(--g-glass-strong)]"
    >
      <div class="px-5 py-3.5 border-b border-line flex items-center justify-between gap-3">
        <div class="flex items-center gap-2">
          <Shield class="size-4 text-fg" />
          <span class="font-display text-sm font-bold text-fg">Add mailbox</span>
        </div>
        <div class="flex items-center gap-2">
          <button
            type="button"
            onclick={() => {
              batchMode = !batchMode;
              errorMsg = '';
            }}
            class="h-7 px-3 rounded-full border text-[11.5px] font-semibold cursor-pointer transition-colors {batchMode
              ? 'border-[var(--g-chip-border)] bg-bg text-fg shadow-card'
              : 'border-line-2 bg-bg/50 text-fg-2 hover:text-fg'}"
          >
            {batchMode ? 'Single account' : 'Batch paste'}
          </button>
          <button
            type="button"
            onclick={() => (store.showConnectModal = false)}
            aria-label="Close"
            class="size-7 rounded-full flex items-center justify-center text-fg-3 hover:text-fg hover:bg-[var(--g-ghost-hover)] cursor-pointer transition-colors"
          >
            <X class="size-4" />
          </button>
        </div>
      </div>

      <div class="p-5 space-y-4 text-[13px] max-h-[80vh] overflow-y-auto">
        {#if batchMode}
          <div class="space-y-3">
            <div class="p-3.5 rounded-xl bg-bg/50 border border-line text-xs text-fg-2 leading-relaxed">
              <strong class="text-fg">Batch paste (App Passwords / Zoho / Hostinger):</strong> Paste one account per line as <code class="font-mono">email@domain.com, password, optional_label</code>. Providers are detected automatically.
            </div>
            <div>
              <span class="block text-xs font-medium text-fg-2 mb-1.5">Zoho region (if pasting Zoho accounts)</span>
              <div class="flex flex-wrap gap-1.5">
                {#each ZOHO_REGIONS as r (r.value)}
                  <button
                    type="button"
                    onclick={() => pickZohoRegion(r.value)}
                    class="h-7 px-2.5 rounded-full border text-[11.5px] font-medium cursor-pointer transition-colors {zohoRegion ===
                    r.value
                      ? 'border-[var(--g-chip-border)] bg-bg text-fg shadow-card'
                      : 'border-line bg-bg/40 text-fg-2 hover:text-fg'}"
                  >
                    {r.label}
                  </button>
                {/each}
              </div>
            </div>
            <textarea
              rows="7"
              bind:value={batchText}
              placeholder={"founder@gmail.com, abcd efgh ijkl mnop, Main Gmail\nops@zoho.com, zoho-app-pass, Zoho Ops"}
              class="w-full rounded-xl bg-bg/70 border border-line-2 p-3 font-mono text-xs text-fg placeholder:text-fg-3 focus:outline-none focus:border-[var(--g-ghost-border)]"
            ></textarea>
          </div>
        {:else}
          <div class="grid grid-cols-3 sm:grid-cols-7 gap-2">
            {#each store.providers as p (p.id)}
              <button
                type="button"
                onclick={() => selectProvider(p.id)}
                class="p-2.5 rounded-xl border flex flex-col items-center gap-1.5 cursor-pointer transition-all duration-200 {selectedProvider ===
                p.id
                  ? 'border-[var(--g-chip-border)] bg-bg text-fg shadow-card'
                  : 'border-line bg-bg/40 text-fg-2 hover:border-line-2 hover:text-fg'}"
              >
                <ProviderIcon provider={p.id} size={18} />
                <span class="text-[11px] font-medium truncate w-full text-center">{p.shortName}</span>
              </button>
            {/each}
          </div>

          <div class="p-3.5 rounded-xl bg-bg/50 border border-line text-xs text-fg-2 leading-relaxed">
            <strong class="text-fg">{activePreset.name}:</strong> {activePreset.setupHint}
          </div>

          {#if activePreset.authModes.length > 1}
            <Segmented label="Authentication method" size="sm" options={authModeOptions} bind:value={authMode} />
          {/if}

          {#if selectedProvider === 'zoho'}
            <div>
              <span class="block text-xs font-medium text-fg-2 mb-1.5">Zoho mail region</span>
              <div class="flex flex-wrap gap-1.5">
                {#each ZOHO_REGIONS as r (r.value)}
                  <button
                    type="button"
                    onclick={() => pickZohoRegion(r.value)}
                    class="h-7 px-2.5 rounded-full border text-[11.5px] font-medium cursor-pointer transition-colors {zohoRegion ===
                    r.value
                      ? 'border-[var(--g-chip-border)] bg-bg text-fg shadow-card'
                      : 'border-line bg-bg/40 text-fg-2 hover:text-fg'}"
                  >
                    {r.label}
                  </button>
                {/each}
              </div>
            </div>
          {/if}

          <div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
            <div>
              <label for="conn-email" class="block text-xs font-medium text-fg-2 mb-1">
                {authMode === 'oauth2' ? 'Email address (optional)' : 'Email address'}
              </label>
              <input
                id="conn-email"
                type="email"
                bind:value={email}
                onblur={handleEmailBlur}
                placeholder={authMode === 'oauth2' ? 'Auto-detected from sign-in' : 'you@domain.com'}
                class="w-full h-10 px-3.5 rounded-xl bg-bg/70 border border-line-2 focus:border-[var(--g-ghost-border)] text-fg focus:outline-none"
              />
            </div>
            <div>
              <label for="conn-label" class="block text-xs font-medium text-fg-2 mb-1">Tab label (optional)</label>
              <input
                id="conn-label"
                type="text"
                bind:value={customLabel}
                placeholder="Work, Personal, Billing"
                class="w-full h-10 px-3.5 rounded-xl bg-bg/70 border border-line-2 focus:border-[var(--g-ghost-border)] text-fg focus:outline-none"
              />
            </div>
          </div>

          {#if authMode === 'oauth2'}
            {#if hasSavedOAuth && !editOAuthClient}
              <div class="flex items-center justify-between gap-2 rounded-xl border border-[var(--st-done)]/30 bg-[var(--st-done)]/10 px-3.5 py-2.5 text-xs">
                <span class="flex items-center gap-2 text-[var(--st-done)] font-medium">
                  <CheckCircle2 class="size-4 shrink-0" />
                  <span>OAuth client saved ({store.savedOAuth[selectedProvider].clientIdPreview})</span>
                </span>
                <button
                  type="button"
                  onclick={() => (editOAuthClient = true)}
                  class="text-xs font-medium text-fg-2 hover:text-fg underline cursor-pointer"
                >
                  Change
                </button>
              </div>
            {:else}
              <div class="space-y-2.5 rounded-xl border border-line bg-bg/40 p-3">
                {#if selectedProvider === 'google'}
                  <div class="flex items-center justify-between gap-2">
                    <span class="text-xs font-medium text-fg-2">One-time Desktop OAuth setup</span>
                    <input bind:this={jsonFileInput} type="file" accept=".json,application/json" onchange={handleJsonUpload} class="hidden" />
                    <button
                      type="button"
                      onclick={() => jsonFileInput?.click()}
                      class="inline-flex h-7 items-center gap-1.5 rounded-full border border-line-2 bg-bg px-3 text-[11.5px] font-semibold text-fg hover:border-[var(--g-ghost-border)] cursor-pointer"
                    >
                      <FileJson class="size-3.5" />
                      <span>Upload client_secret.json</span>
                    </button>
                  </div>
                {/if}
                <div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
                  <div>
                    <label for="oauth-cid" class="block text-xs font-medium text-fg-2 mb-1">OAuth Client ID</label>
                    <input
                      id="oauth-cid"
                      type="text"
                      bind:value={oauthClientId}
                      placeholder={selectedProvider === 'google' ? '12345.apps.googleusercontent.com' : 'Azure Application (client) ID'}
                      class="w-full h-10 px-3 rounded-xl bg-bg/70 border border-line-2 font-mono text-xs text-fg focus:outline-none"
                    />
                  </div>
                  <div>
                    <label for="oauth-sec" class="block text-xs font-medium text-fg-2 mb-1">Client Secret (optional)</label>
                    <input
                      id="oauth-sec"
                      type="password"
                      bind:value={oauthClientSecret}
                      placeholder={selectedProvider === 'outlook' ? 'Leave empty for Public Client' : 'Desktop JSON secret'}
                      class="w-full h-10 px-3 rounded-xl bg-bg/70 border border-line-2 font-mono text-xs text-fg focus:outline-none"
                    />
                  </div>
                </div>
              </div>
            {/if}
          {:else}
            <div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
              <div>
                <label for="conn-pass" class="block text-xs font-medium text-fg-2 mb-1">Password or App Password</label>
                <div class="relative">
                  <input
                    id="conn-pass"
                    type="password"
                    bind:value={password}
                    placeholder="Encrypted locally"
                    class="w-full h-10 px-3.5 rounded-xl bg-bg/70 border border-line-2 focus:border-[var(--g-ghost-border)] text-fg focus:outline-none"
                  />
                </div>
              </div>
              <div>
                <label for="conn-name" class="block text-xs font-medium text-fg-2 mb-1">Display name</label>
                <input
                  id="conn-name"
                  type="text"
                  bind:value={displayName}
                  placeholder="UniversalMail Contributors"
                  class="w-full h-10 px-3.5 rounded-xl bg-bg/70 border border-line-2 focus:border-[var(--g-ghost-border)] text-fg focus:outline-none"
                />
              </div>
            </div>

            <div class="grid grid-cols-2 sm:grid-cols-4 gap-2.5 pt-1">
              <div class="col-span-2 sm:col-span-1">
                <label for="imap-h" class="block text-[11px] text-fg-3 mb-1">IMAP Host</label>
                <input id="imap-h" type="text" bind:value={imapHost} class="w-full h-8 px-2.5 rounded-lg bg-bg/70 border border-line text-xs font-mono text-fg" />
              </div>
              <div>
                <label for="imap-p" class="block text-[11px] text-fg-3 mb-1">IMAP Port</label>
                <input id="imap-p" type="number" bind:value={imapPort} class="w-full h-8 px-2.5 rounded-lg bg-bg/70 border border-line text-xs font-mono text-fg" />
              </div>
              <div class="col-span-2 sm:col-span-1">
                <label for="smtp-h" class="block text-[11px] text-fg-3 mb-1">SMTP Host</label>
                <input id="smtp-h" type="text" bind:value={smtpHost} class="w-full h-8 px-2.5 rounded-lg bg-bg/70 border border-line text-xs font-mono text-fg" />
              </div>
              <div>
                <label for="smtp-p" class="block text-[11px] text-fg-3 mb-1">SMTP Port</label>
                <input id="smtp-p" type="number" bind:value={smtpPort} class="w-full h-8 px-2.5 rounded-lg bg-bg/70 border border-line text-xs font-mono text-fg" />
              </div>
            </div>
          {/if}
        {/if}

        {#if lastSuccessMsg}
          <div class="p-3 rounded-xl bg-[var(--st-done)]/10 border border-[var(--st-done)]/30 text-xs text-[var(--st-done)] flex items-center gap-2">
            <CheckCircle2 class="size-4 shrink-0" />
            <span>{lastSuccessMsg}</span>
          </div>
        {/if}

        {#if testResult}
          <div class="p-3 rounded-xl bg-[var(--st-done)]/10 border border-[var(--st-done)]/30 text-xs text-[var(--st-done)] flex items-center gap-2">
            <CheckCircle2 class="size-4 shrink-0" />
            <span>IMAP verified in {testResult.imapMs}ms ({testResult.mailboxCount} folders), SMTP verified in {testResult.smtpMs}ms.</span>
          </div>
        {/if}

        {#if errorMsg}
          <div class="p-3 rounded-xl bg-hot/10 border border-hot/30 text-xs text-hot flex items-center gap-2">
            <AlertCircle class="size-4 shrink-0" />
            <span>{errorMsg}</span>
          </div>
        {/if}
      </div>

      <div class="px-5 py-3.5 border-t border-line flex flex-wrap items-center justify-between gap-2">
        <label class="inline-flex items-center gap-2 text-xs text-fg-2 cursor-pointer select-none">
          <input type="checkbox" bind:checked={keepOpen} class="rounded border-line-2 accent-fg" />
          <span>Keep open to add multiple accounts</span>
        </label>

        <div class="flex items-center gap-2">
          {#if !batchMode && authMode !== 'oauth2'}
            <button
              type="button"
              disabled={testing || !email || !password || !imapHost}
              onclick={handleTest}
              class="inline-flex h-9 items-center gap-1.5 rounded-full border border-line-2 bg-bg/60 px-4 text-xs font-semibold text-fg hover:border-[var(--g-ghost-border)] disabled:opacity-45 cursor-pointer"
            >
              {#if testing}<Loader2 class="size-3.5 animate-spin" />{/if}
              <span>Test</span>
            </button>
          {/if}
          <button
            type="button"
            onclick={() => (store.showConnectModal = false)}
            class="h-9 px-4 rounded-full border border-line-2 bg-bg/60 text-xs font-medium text-fg-2 hover:text-fg cursor-pointer"
          >
            Done
          </button>
          <button
            type="button"
            disabled={saving ||
              (!batchMode &&
                (authMode === 'oauth2' ? !hasSavedOAuth && !oauthClientId.trim() : !email || !password))}
            onclick={handleConnect}
            class="btn-ink inline-flex h-9 items-center gap-1.5 rounded-full px-5 text-xs font-semibold cursor-pointer disabled:opacity-45"
          >
            {#if saving}<Loader2 class="size-3.5 animate-spin" />{:else if !batchMode && authMode === 'oauth2'}<ExternalLink class="size-3.5" />{/if}
            <span>
              {batchMode
                ? 'Connect batch'
                : authMode === 'oauth2'
                  ? selectedProvider === 'google'
                    ? 'Sign in with Google'
                    : 'Sign in with Microsoft'
                  : 'Connect mailbox'}
            </span>
          </button>
        </div>
      </div>
    </div>
  </div>
{/if}
