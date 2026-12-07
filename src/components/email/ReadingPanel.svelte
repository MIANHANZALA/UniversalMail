<script lang="ts">
  import { mailStore } from '$lib/stores/mailStore.svelte';
  import {
    formatFileSize,
    formatFullDate,
    getInitials,
    restoreRemoteImagesInHtml
  } from '$lib/utils/format';
  import { isTauriRuntime } from '$lib/services/tauriBridge';
  import {
    AlertTriangle,
    Archive,
    BookmarkCheck,
    ChevronDown,
    ChevronRight,
    Clock,
    Download,
    EyeOff,
    Forward,
    Mail,
    MailOpen,
    Paperclip,
    Reply,
    ReplyAll,
    RotateCcw,
    ShieldAlert,
    ShieldCheck,
    Star,
    Trash2
  } from 'lucide-svelte';

  let confirmPermDelete = $state(false);
  let expandedMessageIds = $state<Record<string, boolean>>({});
  let lastThreadKey = $state<string | null>(null);

  let threadMessages = $derived.by(() => {
    const sel = mailStore.selectedEmail;
    if (!sel) return [];
    if (isTauriRuntime() && mailStore.activeThreadMessages.length > 0) {
      return mailStore.activeThreadMessages;
    }
    return mailStore.selectedThreadMessages.length > 0 ? mailStore.selectedThreadMessages : [sel];
  });

  $effect(() => {
    const sel = mailStore.selectedEmail;
    if (!sel) {
      lastThreadKey = null;
      return;
    }
    if (sel.bodyLoaded === false) {
      void mailStore.ensureEmailBodyLoaded(sel.id);
    }
    const threadKey = `${sel.accountId}:${sel.threadId}`;
    if (threadKey !== lastThreadKey) {
      lastThreadKey = threadKey;
      void mailStore.loadActiveThread(sel);
    }
  });

  $effect(() => {
    const msgs = threadMessages;
    if (msgs.length === 0) return;
    const latestId = msgs[msgs.length - 1].id;
    const next: Record<string, boolean> = { ...expandedMessageIds };
    let changed = false;
    for (const m of msgs) {
      if (next[m.id] === undefined) {
        next[m.id] = m.id === latestId || m.isUnread || msgs.length === 1;
        changed = true;
      }
    }
    if (changed) {
      expandedMessageIds = next;
    }
  });

  function toggleMessageExpanded(msgId: string) {
    const next = !expandedMessageIds[msgId];
    expandedMessageIds = { ...expandedMessageIds, [msgId]: next };
    if (next) {
      void mailStore.ensureEmailBodyLoaded(msgId);
    }
  }
</script>

<main class="flex-1 bg-[var(--um-bg-reading)] flex flex-col min-w-0 min-h-0 transition-colors">
  {#if !mailStore.selectedEmail}
    <div class="flex-1 flex flex-col items-center justify-center text-center p-8 text-[var(--um-text-muted)]">
      <div class="w-12 h-12 rounded-xl bg-[var(--um-bg-elevated)] border border-[var(--um-border-subtle)] flex items-center justify-center mb-3">
        <Mail class="w-5 h-5 text-[var(--um-accent)]" />
      </div>
      <h2 class="text-sm font-semibold text-[var(--um-text-primary)]">Select a conversation</h2>
      <p class="text-xs mt-1 max-w-xs">
        Choose any message from your Unified Inbox or an individual Gmail account tab to read securely.
      </p>
    </div>
  {:else}
    {@const email = mailStore.selectedEmail}
    {@const originAcc = mailStore.getAccountById(email.accountId)}
    {@const latestMsg = threadMessages[threadMessages.length - 1] ?? email}

    <!-- Reading Toolbar -->
    <div class="h-12 px-5 border-b border-[var(--um-border-subtle)] flex items-center justify-between gap-3 shrink-0 bg-[var(--um-bg-list)]">
      <div class="flex items-center gap-1.5">
        <button
          type="button"
          onclick={() => mailStore.openReply(latestMsg, 'reply')}
          class="flex items-center gap-1.5 px-2.5 h-7 rounded-md bg-[var(--um-bg-elevated)] hover:bg-[var(--um-bg-hover)] border border-[var(--um-border-strong)] text-xs font-medium text-[var(--um-text-primary)] cursor-pointer"
        >
          <Reply class="w-3.5 h-3.5" />
          <span>Reply</span>
        </button>

        <button
          type="button"
          onclick={() => mailStore.openReply(latestMsg, 'reply_all')}
          class="flex items-center gap-1.5 px-2.5 h-7 rounded-md bg-[var(--um-bg-elevated)] hover:bg-[var(--um-bg-hover)] border border-[var(--um-border-strong)] text-xs font-medium text-[var(--um-text-body)] cursor-pointer"
        >
          <ReplyAll class="w-3.5 h-3.5" />
          <span>Reply All</span>
        </button>

        <button
          type="button"
          onclick={() => mailStore.openReply(latestMsg, 'forward')}
          class="flex items-center gap-1.5 px-2.5 h-7 rounded-md bg-[var(--um-bg-elevated)] hover:bg-[var(--um-bg-hover)] border border-[var(--um-border-strong)] text-xs font-medium text-[var(--um-text-body)] cursor-pointer"
        >
          <Forward class="w-3.5 h-3.5" />
          <span>Forward</span>
        </button>
      </div>

      <div class="flex items-center gap-1">
        <button
          type="button"
          onclick={() => mailStore.toggleRead(email.id)}
          title={email.isUnread ? 'Mark as read' : 'Mark as unread'}
          aria-label={email.isUnread ? 'Mark as read' : 'Mark as unread'}
          class="w-7 h-7 rounded-md flex items-center justify-center text-[var(--um-text-secondary)] hover:text-[var(--um-text-primary)] hover:bg-[var(--um-bg-hover)] cursor-pointer"
        >
          {#if email.isUnread}
            <MailOpen class="w-4 h-4" />
          {:else}
            <Mail class="w-4 h-4" />
          {/if}
        </button>

        <button
          type="button"
          onclick={() => mailStore.toggleStar(email.id)}
          title={email.isStarred ? 'Unstar' : 'Star'}
          aria-label={email.isStarred ? 'Unstar' : 'Star'}
          class="w-7 h-7 rounded-md flex items-center justify-center text-[var(--um-text-secondary)] hover:text-[#f59e0b] hover:bg-[var(--um-bg-hover)] cursor-pointer"
        >
          <Star class="w-4 h-4 {email.isStarred ? 'fill-[#f59e0b] text-[#f59e0b]' : ''}" />
        </button>

        <button
          type="button"
          onclick={() => mailStore.toggleImportant(email.id)}
          title="Toggle Important"
          aria-label="Toggle Important"
          class="w-7 h-7 rounded-md flex items-center justify-center text-[var(--um-text-secondary)] hover:text-[var(--um-accent)] hover:bg-[var(--um-bg-hover)] cursor-pointer"
        >
          <BookmarkCheck class="w-4 h-4 {email.labelIds.includes('IMPORTANT') ? 'text-[var(--um-accent)]' : ''}" />
        </button>

        <button
          type="button"
          onclick={() => mailStore.snoozeEmail(email.id, 4)}
          title="Snooze 4 hours"
          aria-label="Snooze 4 hours"
          class="w-7 h-7 rounded-md flex items-center justify-center text-[var(--um-text-secondary)] hover:text-[var(--um-text-primary)] hover:bg-[var(--um-bg-hover)] cursor-pointer"
        >
          <Clock class="w-4 h-4" />
        </button>

        {#if email.folder !== 'archive' && email.folder !== 'trash'}
          <button
            type="button"
            onclick={() => mailStore.archiveEmail(email.id)}
            title="Archive"
            aria-label="Archive"
            class="w-7 h-7 rounded-md flex items-center justify-center text-[var(--um-text-secondary)] hover:text-[var(--um-text-primary)] hover:bg-[var(--um-bg-hover)] cursor-pointer"
          >
            <Archive class="w-4 h-4" />
          </button>
        {/if}

        {#if email.folder === 'spam'}
          <button
            type="button"
            onclick={() => mailStore.reportNotSpam(email.id)}
            title="Not Spam"
            aria-label="Not Spam"
            class="w-7 h-7 rounded-md flex items-center justify-center text-[#10b981] hover:bg-[var(--um-bg-hover)] cursor-pointer"
          >
            <ShieldCheck class="w-4 h-4" />
          </button>
        {:else if email.folder !== 'trash'}
          <button
            type="button"
            onclick={() => mailStore.markAsSpam(email.id)}
            title="Report Spam"
            aria-label="Report Spam"
            class="w-7 h-7 rounded-md flex items-center justify-center text-[var(--um-text-secondary)] hover:text-[#f59e0b] hover:bg-[var(--um-bg-hover)] cursor-pointer"
          >
            <AlertTriangle class="w-4 h-4" />
          </button>
        {/if}

        {#if email.folder === 'trash'}
          <button
            type="button"
            onclick={() => mailStore.restoreFromTrash(email.id)}
            title="Restore to Inbox"
            aria-label="Restore to Inbox"
            class="w-7 h-7 rounded-md flex items-center justify-center text-[#10b981] hover:bg-[var(--um-bg-hover)] cursor-pointer"
          >
            <RotateCcw class="w-4 h-4" />
          </button>
          <button
            type="button"
            onclick={() => (confirmPermDelete = true)}
            title="Delete Forever"
            aria-label="Delete Forever"
            class="w-7 h-7 rounded-md flex items-center justify-center text-[#ef4444] hover:bg-[var(--um-bg-hover)] cursor-pointer"
          >
            <Trash2 class="w-4 h-4" />
          </button>
        {:else}
          <button
            type="button"
            onclick={() => mailStore.moveToTrash(email.id)}
            title="Move to Trash"
            aria-label="Move to Trash"
            class="w-7 h-7 rounded-md flex items-center justify-center text-[var(--um-text-secondary)] hover:text-[#ef4444] hover:bg-[var(--um-bg-hover)] cursor-pointer"
          >
            <Trash2 class="w-4 h-4" />
          </button>
        {/if}
      </div>
    </div>

    {#if confirmPermDelete}
      <div class="px-5 py-2 bg-[var(--um-bg-banner-error)] border-b border-[var(--um-border-error)] flex items-center justify-between text-xs text-[var(--um-text-error)]">
        <span>Permanently delete this message? This cannot be undone.</span>
        <div class="flex items-center gap-2">
          <button
            type="button"
            onclick={() => (confirmPermDelete = false)}
            class="px-2.5 py-1 rounded bg-[var(--um-bg-elevated)] text-[var(--um-text-primary)] cursor-pointer"
          >
            Cancel
          </button>
          <button
            type="button"
            onclick={async () => {
              confirmPermDelete = false;
              await mailStore.deletePermanently(email.id);
            }}
            class="px-2.5 py-1 rounded bg-[#ef4444] text-white font-semibold cursor-pointer"
          >
            Delete Forever
          </button>
        </div>
      </div>
    {/if}

    <!-- Scrollable Thread Canvas -->
    <div class="flex-1 overflow-y-auto px-7 py-6">
      <div class="max-w-3xl">
        <!-- Subject + Account Origin Pill -->
        <div class="flex flex-wrap items-start justify-between gap-3 mb-5">
          <div class="flex items-center gap-2.5">
            <h2 class="text-lg font-semibold text-[var(--um-text-primary)] leading-snug">{email.subject}</h2>
            {#if threadMessages.length > 1}
              <span class="px-2 py-0.5 rounded-full bg-[var(--um-bg-elevated)] border border-[var(--um-border-subtle)] text-[10px] font-semibold text-[var(--um-text-secondary)]">
                {threadMessages.length} messages
              </span>
            {/if}
          </div>
          {#if originAcc}
            <span
              class="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-full bg-[var(--um-bg-elevated)] border border-[var(--um-border-subtle)] text-[11px] font-medium text-[var(--um-text-body)] shrink-0"
              title={`Received in ${originAcc.email}`}
            >
              <span class="w-2 h-2 rounded-full" style={`background-color: ${originAcc.color}`}></span>
              <span>{originAcc.customLabel}</span>
            </span>
          {/if}
        </div>

        <div class="space-y-4">
          {#each threadMessages as msg (msg.id)}
            {@const isExpanded = expandedMessageIds[msg.id] ?? true}
            {@const remoteImagesAllowed =
              !mailStore.settings.block_remote_images ||
              !!mailStore.allowedRemoteImageEmailIds[msg.id]}
            {@const remoteImagesBlocked = msg.hasRemoteImages && !remoteImagesAllowed}
            {@const renderedHtml = remoteImagesAllowed
              ? restoreRemoteImagesInHtml(msg.bodyHtmlSanitized)
              : msg.bodyHtmlSanitized}

            <section
              class="rounded-xl border transition-colors {msg.isUnread
                ? 'border-[var(--um-accent)]/50 bg-[var(--um-bg-elevated)]/40'
                : 'border-[var(--um-border-subtle)] bg-[var(--um-bg-list)]/40'}"
            >
              <!-- Collapsible Message Header -->
              <button
                type="button"
                onclick={() => toggleMessageExpanded(msg.id)}
                class="w-full px-4 py-3 flex items-start justify-between gap-4 text-left cursor-pointer"
              >
                <div class="flex items-start gap-3 min-w-0">
                  <div
                    class="w-8 h-8 rounded-full flex items-center justify-center text-xs font-semibold text-[var(--um-text-primary)] shrink-0"
                    style={`background-color: ${originAcc?.color ?? '#4c8bf5'}28; border: 1px solid ${originAcc?.color ?? '#4c8bf5'}66;`}
                  >
                    {getInitials(msg.fromName)}
                  </div>
                  <div class="min-w-0">
                    <div class="flex items-center gap-2 flex-wrap">
                      {#if msg.isUnread}
                        <span class="w-2 h-2 rounded-full bg-[var(--um-accent)] shrink-0" title="Unread"></span>
                      {/if}
                      <span class="text-sm font-semibold text-[var(--um-text-primary)]">{msg.fromName}</span>
                      <span class="text-xs text-[var(--um-text-muted)] font-mono">&lt;{msg.fromEmail}&gt;</span>
                    </div>
                    {#if isExpanded}
                      <div class="text-xs text-[var(--um-text-secondary)] mt-0.5 truncate">
                        To: {msg.to.join(', ')}
                        {#if msg.cc.length > 0}
                          <span class="text-[var(--um-text-muted)] ml-2">CC: {msg.cc.join(', ')}</span>
                        {/if}
                      </div>
                    {:else}
                      <div class="text-xs text-[var(--um-text-muted)] mt-0.5 truncate">{msg.snippet}</div>
                    {/if}
                  </div>
                </div>
                <div class="flex items-center gap-2 shrink-0 text-xs text-[var(--um-text-muted)]">
                  {#if msg.attachments.length > 0}
                    <Paperclip class="w-3.5 h-3.5" />
                  {/if}
                  <span>{formatFullDate(msg.internalDate)}</span>
                  {#if isExpanded}
                    <ChevronDown class="w-4 h-4" />
                  {:else}
                    <ChevronRight class="w-4 h-4" />
                  {/if}
                </div>
              </button>

              {#if isExpanded}
                <div class="px-4 pb-5 pt-2 border-t border-[var(--um-border-subtle)]">
                  <!-- Privacy Banner: Blocked Remote Images -->
                  {#if remoteImagesBlocked}
                    <div class="mb-4 px-3.5 py-2.5 rounded-lg bg-[var(--um-bg-elevated)] border border-[var(--um-border-strong)] flex items-center justify-between gap-3 text-xs">
                      <div class="flex items-center gap-2 text-[var(--um-text-secondary)]">
                        <EyeOff class="w-4 h-4 text-[#f59e0b] shrink-0" />
                        <span>
                          Remote images are blocked to protect your privacy. Loading them may reveal your IP address and read time to the sender.
                        </span>
                      </div>
                      <button
                        type="button"
                        onclick={() => mailStore.allowRemoteImages(msg.id)}
                        class="px-2.5 py-1 rounded bg-[var(--um-bg-active)] hover:bg-[var(--um-bg-hover)] border border-[var(--um-border-strong)] text-[var(--um-text-primary)] font-medium shrink-0 cursor-pointer"
                      >
                        Load images
                      </button>
                    </div>
                  {/if}

                  <!-- Sanitized Message Body -->
                  <article class="email-body-content">
                    {#if msg.bodyLoaded === false}
                      <div class="text-xs text-[var(--um-text-muted)] py-4">Loading message...</div>
                    {:else}
                      {@html renderedHtml}
                    {/if}
                  </article>

                  <!-- Attachments -->
                  {#if msg.attachments.length > 0}
                    <div class="mt-6 pt-4 border-t border-[var(--um-border-subtle)]">
                      <div class="flex items-center gap-2 text-xs font-semibold text-[var(--um-text-secondary)] mb-3">
                        <Paperclip class="w-3.5 h-3.5" />
                        <span>{msg.attachments.length} Attachment{msg.attachments.length > 1 ? 's' : ''}</span>
                        <span class="text-[10px] font-normal text-[var(--um-text-muted)] flex items-center gap-1 ml-2">
                          <ShieldAlert class="w-3 h-3" /> Filename &amp; MIME validated; Save As destination chosen by you
                        </span>
                      </div>
                      <div class="grid grid-cols-1 sm:grid-cols-2 gap-2.5">
                        {#each msg.attachments as att (att.id)}
                          <div class="flex items-center justify-between gap-3 px-3 py-2.5 rounded-lg bg-[var(--um-bg-elevated)] border border-[var(--um-border-subtle)] hover:border-[var(--um-border-strong)] transition-colors">
                            <div class="min-w-0">
                              <div class="text-xs font-medium text-[var(--um-text-primary)] truncate">{att.filename}</div>
                              <div class="text-[10px] text-[var(--um-text-muted)] mt-0.5">
                                {formatFileSize(att.sizeBytes)} · {att.mimeType}
                              </div>
                            </div>
                            <button
                              type="button"
                              disabled={mailStore.downloadingAttachmentId === att.id}
                              onclick={() => mailStore.downloadAttachment(msg, att)}
                              title="Save As..."
                              class="p-1.5 rounded-md bg-[var(--um-bg-sidebar)] hover:bg-[var(--um-bg-active)] text-[var(--um-text-secondary)] hover:text-[var(--um-text-primary)] disabled:opacity-50 shrink-0 cursor-pointer"
                            >
                              <Download class="w-3.5 h-3.5" />
                            </button>
                          </div>
                        {/each}
                      </div>
                    </div>
                  {/if}

                  <!-- Per-Message Quick Reply Actions -->
                  <div class="mt-4 pt-3 border-t border-[var(--um-border-subtle)]/60 flex items-center gap-2">
                    <button
                      type="button"
                      onclick={() => mailStore.openReply(msg, 'reply')}
                      class="flex items-center gap-1 px-2.5 h-6 rounded bg-[var(--um-bg-elevated)] hover:bg-[var(--um-bg-hover)] border border-[var(--um-border-subtle)] text-[11px] text-[var(--um-text-secondary)] hover:text-[var(--um-text-primary)] cursor-pointer"
                    >
                      <Reply class="w-3 h-3" />
                      <span>Reply</span>
                    </button>
                    <button
                      type="button"
                      onclick={() => mailStore.openReply(msg, 'reply_all')}
                      class="flex items-center gap-1 px-2.5 h-6 rounded bg-[var(--um-bg-elevated)] hover:bg-[var(--um-bg-hover)] border border-[var(--um-border-subtle)] text-[11px] text-[var(--um-text-secondary)] hover:text-[var(--um-text-primary)] cursor-pointer"
                    >
                      <ReplyAll class="w-3 h-3" />
                      <span>Reply All</span>
                    </button>
                    <button
                      type="button"
                      onclick={() => mailStore.openReply(msg, 'forward')}
                      class="flex items-center gap-1 px-2.5 h-6 rounded bg-[var(--um-bg-elevated)] hover:bg-[var(--um-bg-hover)] border border-[var(--um-border-subtle)] text-[11px] text-[var(--um-text-secondary)] hover:text-[var(--um-text-primary)] cursor-pointer"
                    >
                      <Forward class="w-3 h-3" />
                      <span>Forward</span>
                    </button>
                  </div>
                </div>
              {/if}
            </section>
          {/each}
        </div>
      </div>
    </div>
  {/if}
</main>