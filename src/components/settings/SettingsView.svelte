<script lang="ts">
  import { onMount } from 'svelte';
  import { mailStore } from '$lib/stores/mailStore.svelte';
  import {
    fetchSyncDiagnostics,
    isTauriRuntime,
    saveSettingsToBackend
  } from '$lib/services/tauriBridge';
  import type { AccountSyncDiagnostics, SyncProfile, ThemePreference } from '$lib/types/mail';
  import { Database, KeyRound, Monitor, Moon, RefreshCw, ShieldCheck, Sliders, Sun } from 'lucide-svelte';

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

  function chooseTheme(theme: ThemePreference) {
    mailStore.setTheme(theme);
  }

  function chooseSyncProfile(profile: SyncProfile) {
    mailStore.settings.sync_profile = profile;
    if (profile === 'fast') mailStore.settings.default_sync_interval_secs = 5;
    if (profile === 'balanced') mailStore.settings.default_sync_interval_secs = 10;
    if (profile === 'battery') mailStore.settings.default_sync_interval_secs = 30;
  }
</script>

<main class="flex-1 bg-[var(--um-bg-reading)] overflow-y-auto p-8 transition-colors">
  <div class="max-w-3xl space-y-6">
    <div class="flex items-center justify-between border-b border-[var(--um-border-subtle)] pb-4">
      <div>
        <h1 class="text-lg font-semibold text-[var(--um-text-primary)]">Settings</h1>
        <p class="text-xs text-[var(--um-text-muted)] mt-0.5">
          Local-first Gmail synchronization, security boundaries, and desktop preferences.
        </p>
      </div>
      <button
        type="button"
        onclick={persistSettings}
        class="px-4 h-8 rounded-md bg-[var(--um-accent)] hover:bg-[var(--um-accent-hover)] text-xs font-semibold text-white cursor-pointer"
      >
        Save Preferences
      </button>
    </div>

    <!-- Appearance -->
    <section class="p-5 rounded-xl bg-[var(--um-bg-sidebar)] border border-[var(--um-border-subtle)] space-y-3">
      <div class="flex items-center gap-2 text-sm font-semibold text-[var(--um-text-primary)]">
        <Sun class="w-4 h-4 text-[var(--um-accent)]" />
        <span>Appearance</span>
      </div>
      <p class="text-[11px] text-[var(--um-text-muted)]">
        Choose Dark Mode, Light Mode, or follow your Windows system theme automatically.
      </p>
      <div class="flex flex-wrap gap-2 pt-1">
        {#each [
          { id: 'dark', label: 'Dark', icon: Moon },
          { id: 'light', label: 'Light', icon: Sun },
          { id: 'system', label: 'System (Windows)', icon: Monitor }
        ] as opt (opt.id)}
          {@const Icon = opt.icon}
          {@const selected = mailStore.settings.theme === opt.id}
          <button
            type="button"
            onclick={() => chooseTheme(opt.id as ThemePreference)}
            class="flex items-center gap-2 px-3.5 h-8 rounded-lg border text-xs font-medium transition-colors cursor-pointer {selected
              ? 'bg-[var(--um-bg-active)] border-[var(--um-accent)] text-[var(--um-text-primary)]'
              : 'bg-[var(--um-bg-elevated)] border-[var(--um-border-subtle)] text-[var(--um-text-secondary)] hover:text-[var(--um-text-primary)]'}"
          >
            <Icon class="w-3.5 h-3.5 {selected ? 'text-[var(--um-accent)]' : ''}" />
            <span>{opt.label}</span>
          </button>
        {/each}
      </div>
    </section>

    <!-- Sync & Scale -->
    <section class="p-5 rounded-xl bg-[var(--um-bg-sidebar)] border border-[var(--um-border-subtle)] space-y-4">
      <div class="flex items-center justify-between">
        <div class="flex items-center gap-2 text-sm font-semibold text-[var(--um-text-primary)]">
          <RefreshCw class="w-4 h-4 text-[var(--um-accent)]" />
          <span>Adaptive Gmail Synchronization</span>
        </div>
        <button
          type="button"
          onclick={loadDiagnostics}
          class="text-[11px] text-[var(--um-accent)] hover:underline cursor-pointer"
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
            class="px-3 h-7 rounded-md border text-xs font-medium cursor-pointer {selected
              ? 'bg-[var(--um-bg-active)] border-[var(--um-accent)] text-[var(--um-text-primary)]'
              : 'bg-[var(--um-bg-elevated)] border-[var(--um-border-subtle)] text-[var(--um-text-secondary)]'}"
          >
            {p.label}
          </button>
        {/each}
      </div>

      <div class="grid grid-cols-1 sm:grid-cols-2 gap-4 text-xs">
        <div>
          <label for="sync-int" class="block text-[var(--um-text-secondary)] mb-1">Custom Poll Interval (seconds, min 5s)</label>
          <input
            id="sync-int"
            type="number"
            min="5"
            max="3600"
            bind:value={mailStore.settings.default_sync_interval_secs}
            oninput={() => (mailStore.settings.sync_profile = 'custom')}
            class="w-full bg-[var(--um-bg-elevated)] border border-[var(--um-border-strong)] rounded-md px-3 py-2 text-[var(--um-text-primary)]"
          />
          <p class="text-[11px] text-[var(--um-text-muted)] mt-1">Uses Gmail History API incremental sync (2 quota units).</p>
        </div>

        <div>
          <label for="sync-conc" class="block text-[var(--um-text-secondary)] mb-1">Max Concurrent Sync Workers</label>
          <input
            id="sync-conc"
            type="number"
            min="1"
            max="12"
            bind:value={mailStore.settings.max_sync_concurrency}
            class="w-full bg-[var(--um-bg-elevated)] border border-[var(--um-border-strong)] rounded-md px-3 py-2 text-[var(--um-text-primary)]"
          />
          <p class="text-[11px] text-[var(--um-text-muted)] mt-1">Bounded semaphore protects CPU &amp; Google API quotas for 1–50+ accounts.</p>
        </div>
      </div>

      <div class="space-y-2.5 pt-1">
        <label class="flex items-center justify-between gap-4 text-xs cursor-pointer">
          <div>
            <div class="font-medium text-[var(--um-text-primary)]">Background synchronization</div>
            <div class="text-[11px] text-[var(--um-text-muted)]">Continue incremental History API polling when minimized/unfocused.</div>
          </div>
          <input type="checkbox" bind:checked={mailStore.settings.background_sync_enabled} class="w-4 h-4 accent-[#4c8bf5]" />
        </label>
        <label class="flex items-center justify-between gap-4 text-xs cursor-pointer">
          <div>
            <div class="font-medium text-[var(--um-text-primary)]">Automatic retry &amp; network recovery</div>
            <div class="text-[11px] text-[var(--um-text-muted)]">Automatically recover after temporary offline or 429/5xx errors.</div>
          </div>
          <input type="checkbox" bind:checked={mailStore.settings.auto_retry_enabled} class="w-4 h-4 accent-[#4c8bf5]" />
        </label>
      </div>

      <!-- Per-Account Sync Diagnostics -->
      {#if diagnostics.length > 0}
        <div class="pt-2 border-t border-[var(--um-border-subtle)] space-y-2">
          <div class="text-[11px] font-semibold text-[var(--um-text-secondary)]">Per-Account Sync Diagnostics</div>
          <div class="divide-y divide-[var(--um-border-subtle)] rounded-lg border border-[var(--um-border-subtle)] bg-[var(--um-bg-elevated)]">
            {#each diagnostics as d (d.account_id)}
              <div class="px-3 py-2 text-[11px] flex items-center justify-between gap-3">
                <div class="min-w-0">
                  <div class="font-medium text-[var(--um-text-primary)] truncate">
                    {d.custom_label} <span class="text-[var(--um-text-muted)] font-mono">({d.email})</span>
                  </div>
                  <div class="text-[10px] text-[var(--um-text-muted)] mt-0.5">
                    Status: <span class="text-[var(--um-text-body)]">{d.status}</span> ·
                    Unread: {d.unread_count} ·
                    HistoryId: <span class="font-mono">{d.last_history_id ?? 'pending'}</span> ·
                    Last Sync: {d.last_sync_completed_at ? new Date(d.last_sync_completed_at).toLocaleTimeString() : 'never'}
                  </div>
                  {#if d.last_error}
                    <div class="text-[10px] text-[#f59e0b] truncate mt-0.5">{d.last_error}</div>
                  {/if}
                </div>
                <button
                  type="button"
                  onclick={() => mailStore.triggerSyncNow(d.account_id)}
                  class="px-2.5 py-1 rounded bg-[var(--um-bg-sidebar)] border border-[var(--um-border-strong)] text-[10px] font-medium text-[var(--um-text-primary)] shrink-0 cursor-pointer"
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
    <section class="p-5 rounded-xl bg-[var(--um-bg-sidebar)] border border-[var(--um-border-subtle)] space-y-4">
      <div class="flex items-center gap-2 text-sm font-semibold text-[var(--um-text-primary)]">
        <ShieldCheck class="w-4 h-4 text-[#10b981]" />
        <span>Security &amp; Privacy</span>
      </div>

      <label class="flex items-center justify-between gap-4 text-xs cursor-pointer">
        <div>
          <div class="font-medium text-[var(--um-text-primary)]">Block remote images by default</div>
          <div class="text-[11px] text-[var(--um-text-muted)]">Prevents tracking pixels and IP disclosure in untrusted emails.</div>
        </div>
        <input
          type="checkbox"
          bind:checked={mailStore.settings.block_remote_images}
          class="w-4 h-4 accent-[#4c8bf5]"
        />
      </label>

      <div class="grid grid-cols-1 sm:grid-cols-2 gap-3 pt-2 text-[11px]">
        <div class="p-3 rounded-lg bg-[var(--um-bg-elevated)] border border-[var(--um-border-subtle)] flex items-start gap-2.5">
          <Database class="w-4 h-4 text-[#10b981] shrink-0 mt-0.5" />
          <div>
            <div class="font-semibold text-[var(--um-text-primary)]">SQLCipher AES-256 + FTS5</div>
            <div class="text-[var(--um-text-secondary)] mt-0.5">Fail-closed local encrypted database architecture.</div>
          </div>
        </div>
        <div class="p-3 rounded-lg bg-[var(--um-bg-elevated)] border border-[var(--um-border-subtle)] flex items-start gap-2.5">
          <KeyRound class="w-4 h-4 text-[var(--um-accent)] shrink-0 mt-0.5" />
          <div>
            <div class="font-semibold text-[var(--um-text-primary)]">Windows Credential Manager</div>
            <div class="text-[var(--um-text-secondary)] mt-0.5">OAuth tokens &amp; DB master key isolated from frontend WebView.</div>
          </div>
        </div>
      </div>
    </section>

    <!-- Compose & Signatures -->
    <section class="p-5 rounded-xl bg-[var(--um-bg-sidebar)] border border-[var(--um-border-subtle)] space-y-3">
      <div class="flex items-center gap-2 text-sm font-semibold text-[var(--um-text-primary)]">
        <Sliders class="w-4 h-4 text-[#4c8bf5]" />
        <span>Compose &amp; Signatures</span>
      </div>

      <div class="text-xs">
        <label for="sig-editor" class="block text-[var(--um-text-secondary)] mb-1">Default Email Signature</label>
        <textarea
          id="sig-editor"
          rows="3"
          bind:value={mailStore.settings.signature}
          placeholder="Best regards,&#10;Your Name"
          class="w-full bg-[var(--um-bg-elevated)] border border-[var(--um-border-strong)] rounded-md px-3 py-2 text-[var(--um-text-primary)]"
        ></textarea>
      </div>
    </section>

    <!-- Interface -->
    <section class="p-5 rounded-xl bg-[var(--um-bg-sidebar)] border border-[var(--um-border-subtle)] space-y-3">
      <div class="flex items-center gap-2 text-sm font-semibold text-[var(--um-text-primary)]">
        <Sliders class="w-4 h-4 text-[#a855f7]" />
        <span>Interface &amp; Notifications</span>
      </div>

      <label class="flex items-center justify-between gap-4 text-xs cursor-pointer">
        <div>
          <div class="font-medium text-[var(--um-text-primary)]">Compact list density</div>
          <div class="text-[11px] text-[var(--um-text-muted)]">Fit more conversations on screen at once.</div>
        </div>
        <input
          type="checkbox"
          bind:checked={mailStore.settings.compact_density}
          class="w-4 h-4 accent-[#4c8bf5]"
        />
      </label>

      <label class="flex items-center justify-between gap-4 text-xs cursor-pointer">
        <div>
          <div class="font-medium text-[var(--um-text-primary)]">Native Windows notifications</div>
          <div class="text-[11px] text-[var(--um-text-muted)]">Show desktop alerts for incoming messages.</div>
        </div>
        <input
          type="checkbox"
          bind:checked={mailStore.settings.desktop_notifications}
          class="w-4 h-4 accent-[#4c8bf5]"
        />
      </label>
    </section>
  </div>
</main>
