<script lang="ts">
  import { onMount } from 'svelte';
  import ModeSwitch from '$components/navigation/ModeSwitch.svelte';
  import { mailStore } from '$lib/stores/mailStore.svelte';
  import {
    fetchSyncDiagnostics,
    isTauriRuntime,
    saveSettingsToBackend
  } from '$lib/services/tauriBridge';
  import type { AccountSyncDiagnostics, SyncProfile } from '$lib/types/mail';
  import { Database, KeyRound, RefreshCw, ShieldCheck, Sliders, Sparkles } from 'lucide-svelte';

  let diagnostics = $state<AccountSyncDiagnostics[]>([]);

  async function loadDiagnostics() {
    if (isTauriRuntime()) {
      diagnostics = await fetchSyncDiagnostics().catch(() => []);
    } else {
      diagnostics = mailStore.accounts.map((a) => ({
        account_id: a.id,
        email: a.email,
        custom_label: a.customLabel,
        status: a.status,
        unread_count: a.unreadCount,
        last_history_id: null,
        last_sync_completed_at: a.lastSyncedAt,
        consecutive_failures: 0,
        next_retry_at: null,
        last_error: a.lastError
      }));
    }
  }

  onMount(() => {
    void loadDiagnostics();
  });

  async function persistSettings() {
    const saved = await saveSettingsToBackend(mailStore.settings);
    mailStore.settings = saved;
    mailStore.setTheme(saved.theme);
    mailStore.showToast('Settings saved');
  }

  function chooseSyncProfile(profile: SyncProfile) {
    mailStore.settings.sync_profile = profile;
    if (profile === 'fast') mailStore.settings.default_sync_interval_secs = 5;
    if (profile === 'balanced') mailStore.settings.default_sync_interval_secs = 10;
    if (profile === 'battery') mailStore.settings.default_sync_interval_secs = 30;
  }
</script>

<main class="card flex-1 rounded-[20px] overflow-y-auto p-6 sm:p-8 view-enter">
  <div class="max-w-3xl space-y-6">
    <div class="flex items-center justify-between border-b border-line pb-4">
      <div>
        <h1 class="font-display text-2xl font-bold tracking-tight text-fg">Settings</h1>
        <p class="text-xs text-fg-3 mt-1">
          Local-first Gmail synchronization, security boundaries, and Graphite desktop preferences.
        </p>
      </div>
      <button
        type="button"
        data-magnetic
        onclick={persistSettings}
        class="btn-ink px-5 h-9 rounded-full text-xs font-semibold transition-[transform,translate,box-shadow,background] duration-300 ease-brand hover:-translate-y-px active:scale-[0.97] cursor-pointer"
      >
        Save Preferences
      </button>
    </div>

    <!-- Appearance & Motion -->
    <section class="card p-5 rounded-2xl space-y-4">
      <div class="flex items-center gap-2 text-sm font-semibold text-fg">
        <Sparkles class="size-4 text-fg-2" />
        <span class="font-display">Appearance &amp; Motion</span>
      </div>
      <p class="text-xs text-fg-3">
        Switch between System, Light, and Dark Graphite modes or control Liquid Glass animations.
      </p>
      <div class="flex flex-wrap items-center justify-between gap-4 pt-1">
        <ModeSwitch compact={false} />

        <label class="flex items-center gap-3 text-xs cursor-pointer">
          <div>
            <div class="font-medium text-fg">Animations &amp; Backdrop Network</div>
            <div class="text-[11px] text-fg-3">Smooth transitions, glass highlights, and particle drift</div>
          </div>
          <input
            type="checkbox"
            checked={mailStore.motionEnabled}
            onchange={(e) => mailStore.setMotionEnabled((e.currentTarget as HTMLInputElement).checked)}
            class="size-4 accent-fg cursor-pointer"
          />
        </label>
      </div>
    </section>

    <!-- Sync & Scale -->
    <section class="card p-5 rounded-2xl space-y-4">
      <div class="flex items-center justify-between">
        <div class="flex items-center gap-2 text-sm font-semibold text-fg">
          <RefreshCw class="size-4 text-fg-2" />
          <span class="font-display">Adaptive Gmail Synchronization</span>
        </div>
        <button
          type="button"
          onclick={loadDiagnostics}
          class="text-xs font-medium text-fg-2 hover:text-fg hover:underline cursor-pointer"
        >
          Refresh Diagnostics
        </button>
      </div>

      <div class="flex flex-wrap gap-2">
        {#each [
          { id: 'fast', label: 'Fast (5s / 15s)' },
          { id: 'balanced', label: 'Balanced (10s / 20s)' },
          { id: 'battery', label: 'Battery Saver (30s / 60s)' },
          { id: 'custom', label: 'Custom' }
        ] as p (p.id)}
          {@const selected = mailStore.settings.sync_profile === p.id}
          <button
            type="button"
            onclick={() => chooseSyncProfile(p.id as SyncProfile)}
            class="px-3.5 h-8 rounded-full border text-xs font-medium transition-colors cursor-pointer {selected
              ? 'bg-fg text-bg border-fg shadow-card'
              : 'bg-bg/60 border-line-2 text-fg-2 hover:text-fg hover:border-[var(--g-ghost-border)]'}"
          >
            {p.label}
          </button>
        {/each}
      </div>

      <div class="grid grid-cols-1 sm:grid-cols-2 gap-4 text-xs">
        <div>
          <label for="sync-int" class="block text-fg-2 mb-1.5 font-medium">Custom Poll Interval (seconds, min 5s)</label>
          <input
            id="sync-int"
            type="number"
            min="5"
            max="3600"
            bind:value={mailStore.settings.default_sync_interval_secs}
            oninput={() => (mailStore.settings.sync_profile = 'custom')}
            class="w-full bg-bg/70 border border-line-2 rounded-xl px-3 py-2 text-fg focus:outline-none focus:border-[var(--g-chip-border)]"
          />
          <p class="text-[11px] text-fg-3 mt-1">Uses Gmail History API incremental sync (2 quota units).</p>
        </div>

        <div>
          <label for="sync-conc" class="block text-fg-2 mb-1.5 font-medium">Max Concurrent Sync Workers</label>
          <input
            id="sync-conc"
            type="number"
            min="1"
            max="12"
            bind:value={mailStore.settings.max_sync_concurrency}
            class="w-full bg-bg/70 border border-line-2 rounded-xl px-3 py-2 text-fg focus:outline-none focus:border-[var(--g-chip-border)]"
          />
          <p class="text-[11px] text-fg-3 mt-1">Bounded semaphore protects CPU &amp; Google API quotas for 1–50+ accounts.</p>
        </div>
      </div>

      <div class="space-y-3 pt-1">
        <label class="flex items-center justify-between gap-4 text-xs cursor-pointer">
          <div>
            <div class="font-medium text-fg">Background synchronization</div>
            <div class="text-[11px] text-fg-3">Continue incremental History API polling when minimized/unfocused.</div>
          </div>
          <input type="checkbox" bind:checked={mailStore.settings.background_sync_enabled} class="size-4 accent-fg cursor-pointer" />
        </label>
        <label class="flex items-center justify-between gap-4 text-xs cursor-pointer">
          <div>
            <div class="font-medium text-fg">Automatic retry &amp; network recovery</div>
            <div class="text-[11px] text-fg-3">Automatically recover after temporary offline or 429/5xx errors.</div>
          </div>
          <input type="checkbox" bind:checked={mailStore.settings.auto_retry_enabled} class="size-4 accent-fg cursor-pointer" />
        </label>
      </div>

      <!-- Per-Account Sync Diagnostics -->
      {#if diagnostics.length > 0}
        <div class="pt-3 border-t border-line space-y-2">
          <div class="text-[11px] font-semibold text-fg-2">Per-Account Sync Diagnostics</div>
          <div class="divide-y divide-line rounded-xl border border-line-2 bg-bg/50 overflow-hidden">
            {#each diagnostics as d (d.account_id)}
              <div class="px-3.5 py-2.5 text-[11px] flex items-center justify-between gap-3">
                <div class="min-w-0">
                  <div class="font-medium text-fg truncate">
                    {d.custom_label} <span class="text-fg-3 font-mono">({d.email})</span>
                  </div>
                  <div class="font-mono text-[10px] text-fg-3 mt-0.5 tabular-nums">
                    Status: <span class="text-fg-2">{d.status}</span> ·
                    Unread: {d.unread_count} ·
                    HistoryId: {d.last_history_id ?? 'pending'} ·
                    Last Sync: {d.last_sync_completed_at ? new Date(d.last_sync_completed_at).toLocaleTimeString() : 'never'}
                  </div>
                  {#if d.last_error}
                    <div class="text-[10.5px] text-[var(--st-warn)] truncate mt-0.5">{d.last_error}</div>
                  {/if}
                </div>
                <button
                  type="button"
                  onclick={() => mailStore.triggerSyncNow(d.account_id)}
                  class="px-3 py-1 rounded-full bg-bg border border-line-2 hover:border-[var(--g-ghost-border)] text-[10.5px] font-medium text-fg shrink-0 cursor-pointer"
                >
                  Sync Now
                </button>
              </div>
            {/each}
          </div>
        </div>
      {/if}
    </section>

    <!-- Security & Privacy -->
    <section class="card p-5 rounded-2xl space-y-4">
      <div class="flex items-center gap-2 text-sm font-semibold text-fg">
        <ShieldCheck class="size-4 text-[var(--st-done)]" />
        <span class="font-display">Security &amp; Privacy</span>
      </div>

      <label class="flex items-center justify-between gap-4 text-xs cursor-pointer">
        <div>
          <div class="font-medium text-fg">Block remote images by default</div>
          <div class="text-[11px] text-fg-3">Prevents tracking pixels and IP disclosure in untrusted emails.</div>
        </div>
        <input
          type="checkbox"
          bind:checked={mailStore.settings.block_remote_images}
          class="size-4 accent-fg cursor-pointer"
        />
      </label>

      <div class="grid grid-cols-1 sm:grid-cols-2 gap-3 pt-1 text-[11px]">
        <div class="p-3.5 rounded-xl bg-bg/60 border border-line-2 flex items-start gap-2.5">
          <Database class="size-4 text-[var(--st-done)] shrink-0 mt-0.5" />
          <div>
            <div class="font-semibold text-fg">SQLCipher AES-256 + FTS5</div>
            <div class="text-fg-2 mt-0.5">Fail-closed local encrypted database architecture.</div>
          </div>
        </div>
        <div class="p-3.5 rounded-xl bg-bg/60 border border-line-2 flex items-start gap-2.5">
          <KeyRound class="size-4 text-fg shrink-0 mt-0.5" />
          <div>
            <div class="font-semibold text-fg">Windows Credential Manager</div>
            <div class="text-fg-2 mt-0.5">OAuth tokens &amp; DB master key isolated from frontend WebView.</div>
          </div>
        </div>
      </div>
    </section>

    <!-- Compose & Signatures -->
    <section class="card p-5 rounded-2xl space-y-3">
      <div class="flex items-center gap-2 text-sm font-semibold text-fg">
        <Sliders class="size-4 text-fg-2" />
        <span class="font-display">Compose &amp; Signatures</span>
      </div>

      <div class="text-xs">
        <label for="sig-editor" class="block text-fg-2 mb-1.5 font-medium">Default Email Signature</label>
        <textarea
          id="sig-editor"
          rows="3"
          bind:value={mailStore.settings.signature}
          placeholder="Best regards,&#10;Your Name"
          class="w-full bg-bg/70 border border-line-2 rounded-xl px-3.5 py-2.5 text-fg focus:outline-none focus:border-[var(--g-chip-border)]"
        ></textarea>
      </div>
    </section>

    <!-- Interface -->
    <section class="card p-5 rounded-2xl space-y-3">
      <div class="flex items-center gap-2 text-sm font-semibold text-fg">
        <Sliders class="size-4 text-fg-2" />
        <span class="font-display">Interface &amp; Notifications</span>
      </div>

      <label class="flex items-center justify-between gap-4 text-xs cursor-pointer">
        <div>
          <div class="font-medium text-fg">Compact list density</div>
          <div class="text-[11px] text-fg-3">Fit more conversations on screen at once.</div>
        </div>
        <input
          type="checkbox"
          bind:checked={mailStore.settings.compact_density}
          class="size-4 accent-fg cursor-pointer"
        />
      </label>

      <label class="flex items-center justify-between gap-4 text-xs cursor-pointer">
        <div>
          <div class="font-medium text-fg">Native Windows notifications</div>
          <div class="text-[11px] text-fg-3">Show desktop alerts for incoming messages.</div>
        </div>
        <input
          type="checkbox"
          bind:checked={mailStore.settings.desktop_notifications}
          class="size-4 accent-fg cursor-pointer"
        />
      </label>
    </section>
  </div>
</main>
