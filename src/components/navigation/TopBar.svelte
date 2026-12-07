<script lang="ts">
  import AccountTabs from '$components/tabs/AccountTabs.svelte';
  import SearchBar from '$components/search/SearchBar.svelte';
  import ModeSwitch from '$components/navigation/ModeSwitch.svelte';
  import { mailStore } from '$lib/stores/mailStore.svelte';
  import { Bell, Mail, Plus, Settings } from 'lucide-svelte';
</script>

<header class="shrink-0 z-30 px-3 pt-3 pb-2.5">
  <div class="glass flex h-14 items-center gap-2.5 rounded-full pr-2 pl-3 sm:pl-4">
    <!-- Brand -->
    <button
      type="button"
      onclick={() => mailStore.selectUnifiedInbox()}
      class="flex items-center gap-2.5 shrink-0 pr-2.5 border-r border-line-2 cursor-pointer group"
      title="UniversalMail — Unified Inbox"
    >
      <div class="relative flex size-8 items-center justify-center rounded-full bg-fg text-bg shadow-card transition-transform duration-300 ease-brand group-hover:scale-105">
        <Mail class="size-4" strokeWidth={2.2} />
        <span class="live-dot absolute -top-0.5 -right-0.5 ring-2 ring-bg" aria-hidden="true"></span>
      </div>
      <div class="hidden md:flex flex-col items-start leading-none">
        <span class="font-display text-[14.5px] font-bold tracking-tight text-fg">UniversalMail</span>
        <span class="font-mono text-[10px] text-fg-3">Workspace</span>
      </div>
    </button>

    <!-- Account Tabs -->
    <AccountTabs />

    <!-- Right Controls -->
    <div class="flex items-center gap-1.5 shrink-0">
      <SearchBar />

      <div
        class="hidden 2xl:flex items-center gap-1.5 rounded-full border border-line-2 bg-bg/50 px-2.5 h-8 text-[11px] font-medium text-fg-2"
        title="Local SQLCipher AES-256 + Windows Credential Manager Architecture"
      >
        <span class="relative flex size-2">
          <span class="absolute inset-0 rounded-full bg-[var(--st-done)] motion-safe:animate-[ping_2.4s_var(--ease-brand)_infinite]"></span>
          <span class="relative size-2 rounded-full bg-[var(--st-done)]"></span>
        </span>
        <span>Encrypted</span>
      </div>

      <div class="hidden sm:block">
        <ModeSwitch compact />
      </div>

      <!-- Notifications Popover -->
      <div class="relative">
        <button
          type="button"
          onclick={() => (mailStore.showNotifications = !mailStore.showNotifications)}
          aria-label="Notifications"
          title="Notifications"
          class="relative flex size-8 items-center justify-center rounded-full text-fg-2 hover:bg-[var(--g-ghost-hover)] hover:text-fg transition-colors cursor-pointer"
        >
          <Bell class="size-4" />
          {#if mailStore.unreadNotificationCount > 0}
            <span class="live-dot absolute top-1.5 right-1.5"></span>
          {/if}
        </button>

        {#if mailStore.showNotifications}
          <div class="glass absolute right-0 mt-2.5 w-80 rounded-2xl z-50 overflow-hidden animate-pop-in [--g-glass:var(--g-glass-strong)]">
            <div class="flex items-center justify-between px-4 py-3 border-b border-line">
              <span class="font-display text-[13px] font-semibold text-fg">Notifications</span>
              <button
                type="button"
                onclick={() => mailStore.markAllNotificationsRead()}
                class="text-[11px] font-medium text-fg-2 hover:text-fg hover:underline cursor-pointer"
              >
                Mark all read
              </button>
            </div>
            <div class="max-h-72 overflow-y-auto divide-y divide-line">
              {#if mailStore.notifications.length === 0}
                <div class="px-4 py-8 text-center text-xs text-fg-3">
                  No notifications
                </div>
              {:else}
                {#each mailStore.notifications as item (item.id)}
                  <button
                    type="button"
                    onclick={() => mailStore.openNotification(item)}
                    class="w-full text-left px-4 py-3 text-xs hover:bg-[var(--g-ghost-hover)] transition-colors cursor-pointer {item.read ? 'opacity-60' : 'bg-[var(--g-chip-on)]'}"
                  >
                    <div class="flex items-center justify-between text-[11px] text-fg-3 mb-0.5">
                      <span class="font-semibold text-fg">{item.accountLabel}</span>
                      <span class="font-mono text-[10px]">{item.timestamp}</span>
                    </div>
                    <div class="font-medium text-fg-2">{item.title}</div>
                    <div class="text-fg-3 line-clamp-2 mt-0.5">{item.body}</div>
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
        class="flex size-8 items-center justify-center rounded-full transition-colors cursor-pointer {mailStore.showSettings
          ? 'bg-bg border border-[var(--g-chip-border)] text-fg shadow-card'
          : 'text-fg-2 hover:bg-[var(--g-ghost-hover)] hover:text-fg'}"
      >
        <Settings class="size-4" />
      </button>

      <!-- Quick Compose Pill -->
      <button
        type="button"
        data-magnetic
        onclick={() => mailStore.openComposeNew()}
        aria-keyshortcuts="c"
        title="Compose new message (C)"
        class="btn-ink relative inline-flex h-9 items-center gap-1.5 rounded-full px-3.5 text-xs font-semibold transition-[transform,translate,box-shadow,background] duration-300 ease-brand hover:-translate-y-px active:scale-[0.97] cursor-pointer"
      >
        <Plus class="size-3.5" strokeWidth={2.5} />
        <span class="hidden lg:inline">Compose</span>
      </button>
    </div>
  </div>
</header>
