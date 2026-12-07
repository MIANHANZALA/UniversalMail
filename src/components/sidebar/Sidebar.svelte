<script lang="ts">
  import { mailStore } from '$lib/stores/mailStore.svelte';
  import type { MailboxFolder } from '$lib/types/mail';
  import {
    AlertTriangle,
    Archive,
    BookmarkCheck,
    Clock,
    FileEdit,
    Inbox,
    Layers,
    Mail,
    MessageSquare,
    Pause,
    PenSquare,
    Play,
    RefreshCw,
    Send,
    Sparkles,
    Star,
    Tag,
    Trash2,
    Users
  } from 'lucide-svelte';

  const navItems: { id: MailboxFolder; label: string; icon: typeof Inbox }[] = [
    { id: 'unified', label: 'Unified Inbox', icon: Layers },
    { id: 'all', label: 'All Mail', icon: Mail },
    { id: 'inbox', label: 'Inbox', icon: Inbox },
    { id: 'starred', label: 'Starred', icon: Star },
    { id: 'important', label: 'Important', icon: BookmarkCheck },
    { id: 'snoozed', label: 'Snoozed', icon: Clock },
    { id: 'sent', label: 'Sent', icon: Send },
    { id: 'drafts', label: 'Drafts', icon: FileEdit },
    { id: 'archive', label: 'Archive', icon: Archive },
    { id: 'spam', label: 'Spam', icon: AlertTriangle },
    { id: 'trash', label: 'Trash', icon: Trash2 }
  ];

  const categoryItems: { id: MailboxFolder; label: string; icon: typeof Inbox }[] = [
    { id: 'cat_primary', label: 'Primary', icon: Inbox },
    { id: 'cat_social', label: 'Social', icon: Users },
    { id: 'cat_promotions', label: 'Promotions', icon: Sparkles },
    { id: 'cat_updates', label: 'Updates', icon: RefreshCw },
    { id: 'cat_forums', label: 'Forums', icon: MessageSquare }
  ];

  function getBadgeCount(folder: MailboxFolder): number {
    if (folder === 'unified') return mailStore.totalUnreadCount;
    if (folder === 'inbox' && mailStore.activeAccount) {
      return mailStore.getUnreadCountForAccount(mailStore.activeAccount.id);
    }
    return 0;
  }

  function statusTextColor(status: string): string {
    if (status === 'needs_reconnect' || status === 'error') return 'text-[#f59e0b]';
    if (status === 'offline') return 'text-[var(--um-text-muted)]';
    return 'text-[#10b981]';
  }
</script>

<aside class="w-56 bg-[var(--um-bg-sidebar)] border-r border-[var(--um-border-subtle)] flex flex-col justify-between shrink-0 select-none transition-colors">
  <div class="p-3 overflow-y-auto flex-1">
    <!-- Compose Button -->
    <button
      type="button"
      onclick={() => mailStore.openComposeNew()}
      class="w-full flex items-center justify-center gap-2 h-9 rounded-lg bg-[var(--um-accent)] hover:bg-[var(--um-accent-hover)] text-white text-xs font-semibold transition-colors cursor-pointer mb-4"
    >
      <PenSquare class="w-3.5 h-3.5" />
      <span>Compose</span>
    </button>

    <!-- Primary Folders -->
    <nav class="space-y-0.5" aria-label="Mailbox folders">
      {#each navItems as item (item.id)}
        {@const Icon = item.icon}
        {@const isActive =
          !mailStore.showSettings &&
          ((item.id === 'unified' && mailStore.viewMode === 'unified') ||
            (item.id !== 'unified' &&
              mailStore.viewMode === 'account' &&
              mailStore.activeNavState.selectedLabelId === null &&
              mailStore.activeNavState.folder === item.id))}
        {@const count = getBadgeCount(item.id)}
        <button
          type="button"
          onclick={() => mailStore.selectFolder(item.id)}
          class="w-full flex items-center justify-between px-2.5 py-1.5 rounded-md text-xs font-medium transition-colors cursor-pointer {isActive
            ? 'bg-[var(--um-bg-active)] text-[var(--um-text-primary)]'
            : 'text-[var(--um-text-secondary)] hover:bg-[var(--um-bg-hover)] hover:text-[var(--um-text-primary)]'}"
        >
          <span class="flex items-center gap-2.5">
            <Icon class="w-4 h-4 {isActive ? 'text-[var(--um-accent)]' : 'opacity-75'}" />
            <span>{item.label}</span>
          </span>
          {#if count > 0}
            <span class="text-[11px] font-semibold text-[var(--um-text-secondary)]">{count}</span>
          {/if}
        </button>
      {/each}
    </nav>

    <!-- Gmail Categories -->
    <div class="mt-5">
      <div class="px-2.5 mb-1.5 text-[10px] font-semibold uppercase tracking-wider text-[var(--um-text-muted)]">
        Categories
      </div>
      <div class="space-y-0.5">
        {#each categoryItems as cat (cat.id)}
          {@const Icon = cat.icon}
          {@const isSelected =
            mailStore.viewMode === 'account' &&
            mailStore.activeNavState.selectedLabelId === null &&
            mailStore.activeNavState.folder === cat.id &&
            !mailStore.showSettings}
          <button
            type="button"
            onclick={() => mailStore.selectFolder(cat.id)}
            class="w-full flex items-center gap-2.5 px-2.5 py-1.5 rounded-md text-xs transition-colors cursor-pointer {isSelected
              ? 'bg-[var(--um-bg-active)] text-[var(--um-text-primary)] font-medium'
              : 'text-[var(--um-text-secondary)] hover:bg-[var(--um-bg-hover)] hover:text-[var(--um-text-primary)]'}"
          >
            <Icon class="w-3.5 h-3.5 {isSelected ? 'text-[var(--um-accent)]' : 'opacity-70'}" />
            <span>{cat.label}</span>
          </button>
        {/each}
      </div>
    </div>

    <!-- Labels Section -->
    <div class="mt-5">
      <div class="px-2.5 mb-2 flex items-center justify-between">
        <span class="text-[10px] font-semibold uppercase tracking-wider text-[var(--um-text-muted)]">Labels</span>
        <span class="text-[10px] text-[var(--um-text-muted)]">{mailStore.activeAccountLabels.length}</span>
      </div>
      <div class="space-y-0.5">
        {#each mailStore.activeAccountLabels as lbl (lbl.id)}
          {@const isSelected =
            mailStore.viewMode === 'account' &&
            mailStore.activeNavState.selectedLabelId === lbl.id &&
            !mailStore.showSettings}
          <button
            type="button"
            onclick={() => mailStore.selectLabel(lbl.id)}
            class="w-full flex items-center justify-between px-2.5 py-1.5 rounded-md text-xs transition-colors cursor-pointer {isSelected
              ? 'bg-[var(--um-bg-active)] text-[var(--um-text-primary)]'
              : 'text-[var(--um-text-secondary)] hover:bg-[var(--um-bg-hover)] hover:text-[var(--um-text-primary)]'}"
          >
            <span class="flex items-center gap-2 truncate">
              <Tag class="w-3.5 h-3.5 shrink-0" style={`color: ${lbl.color}`} />
              <span class="truncate">{lbl.name}</span>
            </span>
            {#if lbl.unreadCount > 0}
              <span class="text-[10px] text-[var(--um-text-muted)]">{lbl.unreadCount}</span>
            {/if}
          </button>
        {/each}
      </div>
    </div>
  </div>

  <!-- Bottom Account Sync Control Panel -->
  {#if mailStore.activeAccount}
    {@const acc = mailStore.activeAccount}
    <div class="p-3 border-t border-[var(--um-border-subtle)] bg-[var(--um-bg-list)]">
      <div class="flex items-center justify-between mb-1.5">
        <div class="flex items-center gap-1.5 min-w-0">
          <span class="w-2 h-2 rounded-full shrink-0" style={`background-color: ${acc.color}`}></span>
          <span class="text-[11px] font-medium text-[var(--um-text-body)] truncate">{acc.customLabel}</span>
        </div>
        <div class="flex items-center gap-1">
          <button
            type="button"
            onclick={() => mailStore.triggerSyncNow(acc.id)}
            title="Sync now"
            class="p-1 rounded hover:bg-[var(--um-bg-active)] text-[var(--um-text-secondary)] hover:text-[var(--um-text-primary)] cursor-pointer"
          >
            <RefreshCw class="w-3 h-3 {acc.status === 'syncing' ? 'animate-spin text-[var(--um-accent)]' : ''}" />
          </button>
          <button
            type="button"
            onclick={() => mailStore.togglePauseSync(acc.id)}
            title={acc.status === 'paused' ? 'Resume sync' : 'Pause sync'}
            class="p-1 rounded hover:bg-[var(--um-bg-active)] text-[var(--um-text-secondary)] hover:text-[var(--um-text-primary)] cursor-pointer"
          >
            {#if acc.status === 'paused'}
              <Play class="w-3 h-3 text-[#10b981]" />
            {:else}
              <Pause class="w-3 h-3" />
            {/if}
          </button>
        </div>
      </div>
      <div class="text-[10px] text-[var(--um-text-muted)] truncate">{acc.email}</div>
      <div class="text-[10px] mt-1 flex items-center justify-between text-[var(--um-text-muted)]">
        <span>Poll: {mailStore.settings.default_sync_interval_secs}s</span>
        <span class="capitalize {statusTextColor(acc.status)}">
          {acc.status === 'connected' ? 'Up to date' : acc.status.replace('_', ' ')}
        </span>
      </div>
    </div>
  {/if}
</aside>
