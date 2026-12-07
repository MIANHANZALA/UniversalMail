<script lang="ts">
  import AccountTabs from '$components/tabs/AccountTabs.svelte';
  import SearchBar from '$components/search/SearchBar.svelte';
  import { mailStore } from '$lib/stores/mailStore.svelte';
  import { Bell, Moon, Settings, ShieldCheck, Sun } from 'lucide-svelte';
</script>

<header class="h-12 bg-[var(--um-bg-app)] border-b border-[var(--um-border-subtle)] px-3 flex items-center justify-between gap-2 shrink-0">
  <!-- Brand + Chrome-Style Account Tabs -->
  <div class="flex items-center gap-2.5 min-w-0 flex-1">
    <button
      type="button"
      onclick={() => mailStore.selectUnifiedInbox()}
      class="flex items-center gap-2 shrink-0 pr-2.5 border-r border-[var(--um-border-subtle)] cursor-pointer group"
      title="UniversalMail — Unified Inbox"
    >
      <div class="w-7 h-7 rounded-lg bg-[var(--um-bg-elevated)] border border-[var(--um-border-strong)] flex items-center justify-center group-hover:border-[var(--um-accent)] transition-colors">
        <span class="text-xs font-bold tracking-tight text-[var(--um-accent)]">UM</span>
      </div>
      <div class="hidden md:flex flex-col items-start leading-none">
        <span class="text-xs font-semibold tracking-tight text-[var(--um-text-primary)]">UniversalMail</span>
        <span class="text-[10px] text-[var(--um-text-muted)]">Gmail Platform</span>
      </div>
    </button>

    <AccountTabs />
  </div>

  <!-- Right Controls: Compact Search, Security Badge, Theme Toggle, Notifications, Settings -->
  <div class="flex items-center gap-1.5 shrink-0">
    <SearchBar />

    <div
      class="hidden xl:flex items-center gap-1 px-2 py-1 rounded-md bg-[var(--um-bg-sidebar)] border border-[var(--um-border-subtle)] text-[11px] text-[#10b981]"
      title="Local SQLCipher AES-256 + Windows Credential Manager Architecture"
    >
      <ShieldCheck class="w-3.5 h-3.5" />
      <span>Local Encrypted</span>
    </div>

    <!-- Light / Dark Theme Toggle -->
    <button
      type="button"
      onclick={() => mailStore.toggleTheme()}
      aria-label={mailStore.effectiveTheme === 'dark' ? 'Switch to light theme' : 'Switch to dark theme'}
      title={mailStore.effectiveTheme === 'dark' ? 'Switch to Light Mode' : 'Switch to Dark Mode'}
      class="w-8 h-8 rounded-md flex items-center justify-center text-[var(--um-text-secondary)] hover:text-[var(--um-text-primary)] hover:bg-[var(--um-bg-hover)] transition-colors cursor-pointer"
    >
      {#if mailStore.effectiveTheme === 'dark'}
        <Sun class="w-4 h-4" />
      {:else}
        <Moon class="w-4 h-4" />
      {/if}
    </button>

    <!-- Notifications Popover -->
    <div class="relative">
      <button
        type="button"
        onclick={() => (mailStore.showNotifications = !mailStore.showNotifications)}
        aria-label="Notifications"
        title="Notifications"
        class="relative w-8 h-8 rounded-md flex items-center justify-center text-[var(--um-text-secondary)] hover:text-[var(--um-text-primary)] hover:bg-[var(--um-bg-hover)] transition-colors cursor-pointer"
      >
        <Bell class="w-4 h-4" />
        {#if mailStore.unreadNotificationCount > 0}
          <span class="absolute top-1.5 right-1.5 w-2 h-2 rounded-full bg-[var(--um-accent)]"></span>
        {/if}
      </button>

      {#if mailStore.showNotifications}
        <div
          class="absolute right-0 mt-2 w-80 rounded-lg bg-[var(--um-bg-elevated)] border border-[var(--um-border-strong)] z-50 overflow-hidden"
          style="box-shadow: var(--um-shadow-popover);"
        >
          <div class="flex items-center justify-between px-3 py-2 border-b border-[var(--um-border-subtle)]">
            <span class="text-xs font-semibold text-[var(--um-text-primary)]">Notifications</span>
            <button
              type="button"
              onclick={() => mailStore.markAllNotificationsRead()}
              class="text-[11px] text-[var(--um-accent)] hover:underline cursor-pointer"
            >
              Mark all read
            </button>
          </div>
          <div class="max-h-72 overflow-y-auto divide-y divide-[var(--um-border-subtle)]">
            {#if mailStore.notifications.length === 0}
              <div class="px-3 py-6 text-center text-xs text-[var(--um-text-muted)]">
                No notifications
              </div>
            {:else}
              {#each mailStore.notifications as item (item.id)}
                <button
                  type="button"
                  onclick={() => mailStore.openNotification(item)}
                  class="w-full text-left px-3 py-2.5 text-xs hover:bg-[var(--um-bg-hover)] transition-colors cursor-pointer {item.read ? 'opacity-60' : 'bg-[var(--um-bg-selected)]'}"
                >
                  <div class="flex items-center justify-between text-[11px] text-[var(--um-text-secondary)] mb-0.5">
                    <span class="font-medium text-[var(--um-text-primary)]">{item.accountLabel}</span>
                    <span>{item.timestamp}</span>
                  </div>
                  <div class="font-medium text-[var(--um-text-body)]">{item.title}</div>
                  <div class="text-[var(--um-text-secondary)] line-clamp-2 mt-0.5">{item.body}</div>
                </button>
              {/each}
            {/if}
          </div>
        </div>
      {/if}
    </div>

    <!-- Settings -->
    <button
      type="button"
      onclick={() => (mailStore.showSettings = !mailStore.showSettings)}
      aria-label="Settings"
      title="Settings"
      class="w-8 h-8 rounded-md flex items-center justify-center transition-colors cursor-pointer {mailStore.showSettings
        ? 'bg-[var(--um-bg-active)] text-[var(--um-accent)]'
        : 'text-[var(--um-text-secondary)] hover:text-[var(--um-text-primary)] hover:bg-[var(--um-bg-hover)]'}"
    >
      <Settings class="w-4 h-4" />
    </button>
  </div>
</header>
