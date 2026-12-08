<script>
  import { store } from '$lib/store.svelte.js';
  import { api } from '$lib/api.js';
  import Eyebrow from './ui/Eyebrow.svelte';
  import BrandLogo from './ui/BrandLogo.svelte';
  import ModeSwitch from './ui/ModeSwitch.svelte';
  import ProviderIcon from './ui/ProviderIcon.svelte';
  import Segmented from './ui/Segmented.svelte';
  import { AlertCircle, CheckCircle2, ChevronDown, Eye, EyeOff, FileJson, Loader2, Sparkles } from 'lucide-svelte';

  let selectedProvider = $state('google');
  let email = $state('');
  let customLabel = $state('');
  let authMode = $state('oauth2');
  let password = $state('');
  let showPass = $state(false);
  let showServerDetails = $state(false);
  let editOAuthClient = $state(false);
  let zohoRegion = $state('com');

  let imapHost = $state('imap.gmail.com');
  let imapPort = $state(993);
  let imapSecure = $state(true);
  let smtpHost = $state('smtp.gmail.com');
  let smtpPort = $state(465);
  let smtpSecure = $state(true);

  let oauthClientId = $state('');
  let oauthClientSecret = $state('');
  let jsonFileInput = $state(null);

  let testing = $state(false);
  let saving = $state(false);
  let testResult = $state(null);
  let errorMsg = $state('');

  const ZOHO_REGIONS = [
    { value: 'com', label: 'Global (.com)' },
    { value: 'eu', label: 'Europe (.eu)' },
    { value: 'in', label: 'India (.in)' },
    { value: 'com.au', label: 'Australia (.com.au)' }
  ];

  const quickProviders = $derived(
    store.providers.filter((p) => ['google', 'apple', 'outlook', 'hostinger', 'zoho', 'custom'].includes(p.id))
  );

  const activePreset = $derived(
    store.providers.find((p) => p.id === selectedProvider) || {
      id: 'custom',
      name: 'Custom IMAP',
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
      store.showToast('Saved OAuth JSON encrypted to your local vault');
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
      errorMsg = e.message || 'Could not verify server connection';
    } finally {
      testing = false;
    }
  }

  async function handleConnect(e) {
    e.preventDefault();
    saving = true;
    errorMsg = '';
    try {
      if (authMode === 'oauth2') {
        const res = await api.connectOAuth({
          provider: selectedProvider,
          email: email.trim(),
          customLabel: customLabel.trim() || undefined,
          clientId: oauthClientId.trim() || undefined,
          clientSecret: oauthClientSecret.trim() || undefined
        });
        if (res.savedOAuth) store.savedOAuth = res.savedOAuth;
        await store.refreshWorkspace(true);
        store.showToast(`Connected ${res.account?.email || email}`);
      } else {
        await api.connectAccount({
          provider: selectedProvider,
          email,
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
        await store.refreshWorkspace(true);
        store.showToast(`Connected ${email}`);
      }
    } catch (e) {
      errorMsg = e.message || 'Could not connect mailbox';
    } finally {
      saving = false;
    }
  }
</script>

<div class="relative z-10 min-h-screen w-screen flex flex-col overflow-x-hidden">
  <!-- Floating Glass Header (matching Header.jsx) -->
  <header class="sticky top-0 z-30 px-4 pt-3">
    <div class="glass mx-auto flex h-14 max-w-[1360px] items-center justify-between gap-3 rounded-full pr-2.5 pl-4 sm:pl-5">
      <div class="flex items-center gap-3">
        <BrandLogo size={28} subtitle="" />
        <span class="hidden h-4 w-px bg-line-2 sm:block"></span>
        <span class="hidden text-[13px] font-medium text-fg-3 sm:inline">By UniversalMail Open Source</span>
      </div>

      <div class="flex items-center gap-2">
        <ModeSwitch compact />
        <button
          type="button"
          onclick={() => store.loadDemo()}
          class="inline-flex h-9 items-center gap-1.5 rounded-full border border-line-2 bg-bg/60 px-4 text-[12.5px] font-semibold text-fg hover:border-[var(--g-ghost-border)] cursor-pointer transition-colors"
        >
          <Sparkles class="size-3.5" />
          <span>Explore demo inbox</span>
        </button>
      </div>
    </div>
  </header>

  <!-- Main Two-Column Stage -->
  <div class="mx-auto flex-1 w-full max-w-[1360px] grid grid-cols-1 lg:grid-cols-[1.08fr_0.92fr] items-center gap-8 px-6 py-6">
    <!-- Left: Graphite Hero + StatCards + Unified Preview -->
    <section class="space-y-6 min-w-0">
      <div class="space-y-4">
        <Eyebrow>Local encrypted mail workspace</Eyebrow>
        <h1 class="font-display text-[clamp(2.2rem,1.4rem+2.5vw,3.6rem)] font-bold leading-[1.02] tracking-[-0.035em] text-fg">
          Every mailbox you own.<br />
          <span class="grad-text">One private console.</span>
        </h1>
        <p class="max-w-[50ch] text-[15.5px] leading-relaxed text-fg-2">
          Connect Google, Apple iCloud, Outlook, Zoho, Hostinger, and custom IMAP accounts on your PC. Sealed to your Windows login with zero cloud relay.
        </p>
      </div>

      <!-- 3 Graphite StatCards -->
      <div class="grid grid-cols-3 gap-3">
        <div data-tilt class="card rounded-card p-4">
          <p class="text-[12px] font-medium text-fg-2">Cloud relays</p>
          <p class="mt-2 font-display text-[30px] leading-none font-bold tracking-[-0.04em] text-fg tabular-nums">00</p>
          <p class="mt-2 text-[11.5px] text-fg-3">Direct IMAP & SMTP</p>
        </div>
        <div data-tilt class="card rounded-card p-4">
          <p class="text-[12px] font-medium text-fg-2">Local cipher</p>
          <p class="mt-2 font-display text-[30px] leading-none font-bold tracking-[-0.04em] text-fg tabular-nums">256</p>
          <p class="mt-2 text-[11.5px] text-fg-3">DPAPI AES-GCM vault</p>
        </div>
        <div data-tilt class="card rounded-card p-4">
          <p class="text-[12px] font-medium text-fg-2">Search speed</p>
          <p class="mt-2 font-display text-[30px] leading-none font-bold tracking-[-0.04em] text-fg tabular-nums">&lt;1ms</p>
          <p class="mt-2 text-[11.5px] text-fg-3">SQLite FTS5 index</p>
        </div>
      </div>

      <!-- Live Unified Stream Preview Card -->
      <div class="card rounded-card p-4 space-y-2.5">
        <div class="flex items-center justify-between pb-2 border-b border-line">
          <span class="text-[12.5px] font-semibold text-fg">Unified Inbox Preview</span>
          <span class="font-mono text-[11px] text-fg-3">4 providers in one stream</span>
        </div>

        <div class="space-y-1.5">
          <div class="flex items-center justify-between gap-3 rounded-xl border border-line bg-bg/60 px-3 py-2">
            <div class="flex items-center gap-2.5 min-w-0">
              <ProviderIcon provider="hostinger" size={15} />
              <div class="min-w-0">
                <div class="text-[13px] font-semibold text-fg truncate">Stripe Settlements</div>
                <div class="text-xs text-fg-2 truncate">Payout of $14,820.00 USD is on the way</div>
              </div>
            </div>
            <span class="font-mono text-[11px] font-medium text-[var(--st-done)] shrink-0">Now</span>
          </div>

          <div class="flex items-center justify-between gap-3 rounded-xl border border-line bg-bg/60 px-3 py-2">
            <div class="flex items-center gap-2.5 min-w-0">
              <ProviderIcon provider="google" size={15} />
              <div class="min-w-0">
                <div class="text-[13px] font-semibold text-fg truncate">Sam Rivera</div>
                <div class="text-xs text-fg-2 truncate">Release Onboarding: 3 Firms Ready</div>
              </div>
            </div>
            <span class="font-mono text-[11px] text-fg-3 shrink-0">14m</span>
          </div>

          <div class="flex items-center justify-between gap-3 rounded-xl border border-line bg-bg/60 px-3 py-2">
            <div class="flex items-center gap-2.5 min-w-0">
              <ProviderIcon provider="apple" size={15} />
              <div class="min-w-0">
                <div class="text-[13px] font-semibold text-fg truncate">Apple Cloud Security</div>
                <div class="text-xs text-fg-2 truncate">App-Specific Password active for UniversalMail</div>
              </div>
            </div>
            <span class="font-mono text-[11px] text-fg-3 shrink-0">1h</span>
          </div>
        </div>
      </div>
    </section>

    <!-- Right: Glass Mailbox Connection Card -->
    <section class="glass rounded-[26px] p-6 sm:p-7 [--g-glass:var(--g-glass-strong)]">
      <div class="space-y-1 mb-5">
        <p class="kicker">Step 1 of 1</p>
        <h2 class="font-display text-[22px] font-bold tracking-[-0.025em] text-fg">Connect your first mailbox</h2>
        <p class="text-[13px] text-fg-2">Pick your email provider or enter your address to auto-detect servers.</p>
      </div>

      <!-- 6 Provider Tiles -->
      <div class="grid grid-cols-3 sm:grid-cols-6 gap-2 mb-4">
        {#each quickProviders as p (p.id)}
          <button
            type="button"
            onclick={() => selectProvider(p.id)}
            class="rounded-xl border px-2 py-2.5 flex flex-col items-center gap-1.5 cursor-pointer transition-all duration-200 {selectedProvider ===
            p.id
              ? 'border-[var(--g-chip-border)] bg-bg text-fg shadow-card'
              : 'border-line bg-bg/40 text-fg-2 hover:border-line-2 hover:text-fg'}"
          >
            <ProviderIcon provider={p.id} size={18} />
            <span class="text-[11px] font-medium truncate w-full text-center">{p.shortName}</span>
          </button>
        {/each}
      </div>

      <div class="rounded-xl border border-line bg-bg/50 px-3.5 py-2.5 text-xs text-fg-2 leading-relaxed mb-4">
        <strong class="text-fg">{activePreset.name}:</strong> {activePreset.setupHint}
      </div>

      <form onsubmit={handleConnect} class="space-y-3.5">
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
            <label for="ob-email" class="block text-xs font-medium text-fg-2 mb-1">
              {authMode === 'oauth2' ? 'Email address (optional)' : 'Email address'}
            </label>
            <input
              id="ob-email"
              type="email"
              required={authMode !== 'oauth2'}
              bind:value={email}
              onblur={handleEmailBlur}
              placeholder={authMode === 'oauth2' ? 'Auto-detected from sign-in' : 'you@domain.com'}
              class="w-full h-10 px-3.5 rounded-xl bg-bg/70 border border-line-2 focus:border-[var(--g-ghost-border)] text-[13.5px] text-fg placeholder:text-fg-3 focus:outline-none"
            />
          </div>
          <div>
            <label for="ob-label" class="block text-xs font-medium text-fg-2 mb-1">Tab label (optional)</label>
            <input
              id="ob-label"
              type="text"
              bind:value={customLabel}
              placeholder="Work, Personal, Billing"
              class="w-full h-10 px-3.5 rounded-xl bg-bg/70 border border-line-2 focus:border-[var(--g-ghost-border)] text-[13.5px] text-fg placeholder:text-fg-3 focus:outline-none"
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

              <div class="grid grid-cols-1 sm:grid-cols-2 gap-2.5">
                <div>
                  <label for="ob-cid" class="block text-[11px] font-medium text-fg-2 mb-1">OAuth Client ID</label>
                  <input
                    id="ob-cid"
                    type="text"
                    required={!hasSavedOAuth}
                    bind:value={oauthClientId}
                    placeholder={selectedProvider === 'google' ? '12345.apps.googleusercontent.com' : 'Azure Application (client) ID'}
                    class="w-full h-9 px-3 rounded-xl bg-bg/70 border border-line-2 font-mono text-xs text-fg focus:outline-none"
                  />
                </div>
                <div>
                  <label for="ob-csec" class="block text-[11px] font-medium text-fg-2 mb-1">Client Secret (optional)</label>
                  <input
                    id="ob-csec"
                    type="password"
                    bind:value={oauthClientSecret}
                    placeholder={selectedProvider === 'outlook' ? 'Leave empty for Public Client' : 'Desktop JSON secret'}
                    class="w-full h-9 px-3 rounded-xl bg-bg/70 border border-line-2 font-mono text-xs text-fg focus:outline-none"
                  />
                </div>
              </div>
            </div>
          {/if}
        {:else}
          <div>
            <label for="ob-pass" class="block text-xs font-medium text-fg-2 mb-1">
              {authMode === 'app_password' ? 'App Password' : 'Mailbox Password'}
            </label>
            <div class="relative">
              <input
                id="ob-pass"
                type={showPass ? 'text' : 'password'}
                required
                bind:value={password}
                placeholder="Encrypted locally with Windows DPAPI"
                class="w-full h-10 pl-3.5 pr-10 rounded-xl bg-bg/70 border border-line-2 focus:border-[var(--g-ghost-border)] text-[13.5px] text-fg placeholder:text-fg-3 focus:outline-none"
              />
              <button
                type="button"
                onclick={() => (showPass = !showPass)}
                aria-label="Toggle password visibility"
                class="absolute right-3 top-1/2 -translate-y-1/2 text-fg-3 hover:text-fg cursor-pointer"
              >
                {#if showPass}
                  <EyeOff class="size-4" />
                {:else}
                  <Eye class="size-4" />
                {/if}
              </button>
            </div>
          </div>

          <button
            type="button"
            onclick={() => (showServerDetails = !showServerDetails)}
            class="inline-flex items-center gap-1.5 text-xs font-medium text-fg-3 hover:text-fg cursor-pointer"
          >
            <ChevronDown class="size-3.5 transition-transform {showServerDetails ? 'rotate-180' : ''}" />
            <span>IMAP / SMTP server settings ({imapHost}:{imapPort})</span>
          </button>

          {#if showServerDetails}
            <div class="grid grid-cols-2 sm:grid-cols-4 gap-2 pt-1">
              <div class="col-span-2 sm:col-span-1">
                <label for="ob-ih" class="block text-[11px] text-fg-3 mb-1">IMAP Host</label>
                <input id="ob-ih" type="text" bind:value={imapHost} class="w-full h-8 px-2.5 rounded-lg bg-bg/70 border border-line text-xs font-mono text-fg" />
              </div>
              <div>
                <label for="ob-ip" class="block text-[11px] text-fg-3 mb-1">Port</label>
                <input id="ob-ip" type="number" bind:value={imapPort} class="w-full h-8 px-2.5 rounded-lg bg-bg/70 border border-line text-xs font-mono text-fg" />
              </div>
              <div class="col-span-2 sm:col-span-1">
                <label for="ob-sh" class="block text-[11px] text-fg-3 mb-1">SMTP Host</label>
                <input id="ob-sh" type="text" bind:value={smtpHost} class="w-full h-8 px-2.5 rounded-lg bg-bg/70 border border-line text-xs font-mono text-fg" />
              </div>
              <div>
                <label for="ob-sp" class="block text-[11px] text-fg-3 mb-1">Port</label>
                <input id="ob-sp" type="number" bind:value={smtpPort} class="w-full h-8 px-2.5 rounded-lg bg-bg/70 border border-line text-xs font-mono text-fg" />
              </div>
            </div>
          {/if}
        {/if}

        {#if testResult}
          <div class="p-3 rounded-xl border border-[var(--st-done)]/30 bg-[var(--st-done)]/10 text-xs text-[var(--st-done)] flex items-center gap-2">
            <CheckCircle2 class="size-4 shrink-0" />
            <span>Verified IMAP ({testResult.imapMs}ms) & SMTP ({testResult.smtpMs}ms).</span>
          </div>
        {/if}

        {#if errorMsg}
          <div class="p-3 rounded-xl border border-hot/30 bg-hot/10 text-xs text-hot flex items-center gap-2">
            <AlertCircle class="size-4 shrink-0" />
            <span>{errorMsg}</span>
          </div>
        {/if}

        <div class="flex items-center gap-2.5 pt-2">
          {#if authMode !== 'oauth2'}
            <button
              type="button"
              disabled={testing || !email || !password}
              onclick={handleTest}
              class="h-10 px-4 rounded-full border border-line-2 bg-bg/60 text-[13px] font-semibold text-fg hover:border-[var(--g-ghost-border)] disabled:opacity-45 cursor-pointer inline-flex items-center gap-1.5 transition-colors"
            >
              {#if testing}<Loader2 class="size-3.5 animate-spin" />{/if}
              <span>Test</span>
            </button>
          {/if}

          <button
            type="submit"
            data-magnetic
            disabled={saving || (authMode === 'oauth2' ? !hasSavedOAuth && !oauthClientId.trim() : !email || !password)}
            class="btn-ink flex-1 h-10 rounded-full text-[13.5px] font-semibold cursor-pointer inline-flex items-center justify-center gap-2 disabled:opacity-45"
          >
            {#if saving}<Loader2 class="size-4 animate-spin" />{/if}
            <span>
              {authMode === 'oauth2'
                ? selectedProvider === 'google'
                  ? 'Sign in with Google (pick account)'
                  : 'Sign in with Microsoft'
                : 'Connect mailbox'}
            </span>
          </button>
        </div>
      </form>
    </section>
  </div>
</div>
