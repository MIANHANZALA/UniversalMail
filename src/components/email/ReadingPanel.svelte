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

<main class="card flex-1 rounded-[20px] flex flex-col min-w-0 min-h-0 overflow-hidden">
  {#if !mailStore.selectedEmail}
    <div class="flex-1 flex flex-col items-center justify-center text-center p-8 text-fg-3 view-enter">
      <div class="glass size-14 rounded-2xl flex items-center justify-center mb-4">
        <Mail class="size-6 text-fg" />
      </div>
      <h2 class="font-display text-base font-bold tracking-tight text-fg">Select a conversation</h2>
      <p class="text-xs text-fg-2 mt-1.5 max-w-xs leading-relaxed">
        Choose any message from your Unified Inbox or an individual Gmail account tab to read securely.
      </p>
    </div>
  {:else}
    {@const email = mailStore.selectedEmail}
    {@const originAcc = mailStore.getAccountById(email.accountId)}
    {@const latestMsg = threadMessages[threadMessages.length - 1] ?? email}

    <!-- Reading Toolbar -->
    <div class="h-13 px-5 border-b border-line flex items-center justify-between gap-3 shrink-0 bg-bg/35">
      <div class="flex items-center gap-1.5 shrink-0">
        <button
          type="button"
          onclick={() => mailStore.openReply(latestMsg, 'reply')}
          class="flex items-center gap-1.5 px-3 h-8 rounded-full bg-bg/70 hover:bg-bg border border-line-2 hover:border-[var(--g-ghost-border)] text-xs font-semibold text-fg whitespace-nowrap shrink-0 transition-colors cursor-pointer"
        >
          <Reply class="size-3.5" />
          <span>Reply</span>
        </button>

        <button
          type="button"
          onclick={() => mailStore.openReply(latestMsg, 'reply_all')}
          class="flex items-center gap-1.5 px-3 h-8 rounded-full bg-bg/50 hover:bg-bg border border-line-2 hover:border-[var(--g-ghost-border)] text-xs font-medium text-fg-2 hover:text-fg whitespace-nowrap shrink-0 transition-colors cursor-pointer"
        >
          <ReplyAll class="size-3.5" />
          <span>Reply All</span>
        </button>

        <button
          type="button"
          onclick={() => mailStore.openReply(latestMsg, 'forward')}
          class="flex items-center gap-1.5 px-3 h-8 rounded-full bg-bg/50 hover:bg-bg border border-line-2 hover:border-[var(--g-ghost-border)] text-xs font-medium text-fg-2 hover:text-fg whitespace-nowrap shrink-0 transition-colors cursor-pointer"
        >
          <Forward class="size-3.5" />
          <span>Forward</span>
        </button>
      </div>

      <div class="flex items-center gap-1">
        <button
          type="button"
          onclick={() => mailStore.toggleRead(email.id)}
          title={email.isUnread ? 'Mark as read' : 'Mark as unread'}
          aria-label={email.isUnread ? 'Mark as read' : 'Mark as unread'}
          class="size-8 rounded-full flex items-center justify-center text-fg-2 hover:text-fg hover:bg-[var(--g-ghost-hover)] transition-colors cursor-pointer"
        >
          {#if email.isUnread}
            <MailOpen class="size-4" />
          {:else}
            <Mail class="size-4" />
          {/if}
        </button>

        <button
          type="button"
          onclick={() => mailStore.toggleStar(email.id)}
          title={email.isStarred ? 'Unstar' : 'Star'}
          aria-label={email.isStarred ? 'Unstar' : 'Star'}
          class="size-8 rounded-full flex items-center justify-center text-fg-2 hover:text-[var(--st-warn)] hover:bg-[var(--g-ghost-hover)] transition-colors cursor-pointer"
        >
          <Star class="size-4 {email.isStarred ? 'fill-[var(--st-warn)] text-[var(--st-warn)]' : ''}" />
        </button>

        <button
          type="button"
          onclick={() => mailStore.toggleImportant(email.id)}
          title="Toggle Important"
          aria-label="Toggle Important"
          class="size-8 rounded-full flex items-center justify-center text-fg-2 hover:text-fg hover:bg-[var(--g-ghost-hover)] transition-colors cursor-pointer"
        >
          <BookmarkCheck class="size-4 {email.labelIds.includes('IMPORTANT') ? 'text-[var(--st-progress)]' : ''}" />
        </button>

        <button
          type="button"
          onclick={() => mailStore.snoozeEmail(email.id, 4)}
          title="Snooze 4 hours"
          aria-label="Snooze 4 hours"
          class="size-8 rounded-full flex items-center justify-center text-fg-2 hover:text-fg hover:bg-[var(--g-ghost-hover)] transition-colors cursor-pointer"
        >
          <Clock class="size-4" />
        </button>

        {#if email.folder !== 'archive' && email.folder !== 'trash'}
          <button
            type="button"
            onclick={() => mailStore.archiveEmail(email.id)}
            title="Archive"
            aria-label="Archive"
            class="size-8 rounded-full flex items-center justify-center text-fg-2 hover:text-fg hover:bg-[var(--g-ghost-hover)] transition-colors cursor-pointer"
          >
            <Archive class="size-4" />
          </button>
        {/if}

        {#if email.folder === 'spam'}
          <button
            type="button"
            onclick={() => mailStore.reportNotSpam(email.id)}
            title="Not Spam"
            aria-label="Not Spam"
            class="size-8 rounded-full flex items-center justify-center text-[var(--st-done)] hover:bg-[var(--g-ghost-hover)] transition-colors cursor-pointer"
          >
            <ShieldCheck class="size-4" />
          </button>
        {:else if email.folder !== 'trash'}
          <button
            type="button"
            onclick={() => mailStore.markAsSpam(email.id)}
            title="Report Spam"
            aria-label="Report Spam"
            class="size-8 rounded-full flex items-center justify-center text-fg-2 hover:text-[var(--st-warn)] hover:bg-[var(--g-ghost-hover)] transition-colors cursor-pointer"
          >
            <AlertTriangle class="size-4" />
          </button>
        {/if}

        {#if email.folder === 'trash'}
          <button
            type="button"
            onclick={() => mailStore.restoreFromTrash(email.id)}
            title="Restore to Inbox"
            aria-label="Restore to Inbox"
            class="size-8 rounded-full flex items-center justify-center text-[var(--st-done)] hover:bg-[var(--g-ghost-hover)] transition-colors cursor-pointer"
          >
            <RotateCcw class="size-4" />
          </button>
          <button
            type="button"
            onclick={() => (confirmPermDelete = true)}
            title="Delete Forever"
            aria-label="Delete Forever"
            class="size-8 rounded-full flex items-center justify-center text-hot hover:bg-[var(--g-ghost-hover)] transition-colors cursor-pointer"
          >
            <Trash2 class="size-4" />
          </button>
        {:else}
          <button
            type="button"
            onclick={() => mailStore.moveToTrash(email.id)}
            title="Move to Trash"
            aria-label="Move to Trash"
            class="size-8 rounded-full flex items-center justify-center text-fg-2 hover:text-hot hover:bg-[var(--g-ghost-hover)] transition-colors cursor-pointer"
          >
            <Trash2 class="size-4" />
          </button>
        {/if}
      </div>
    </div>

    {#if confirmPermDelete}
      <div class="px-5 py-2.5 bg-[var(--um-bg-banner-error)] border-b border-[var(--um-border-error)] flex items-center justify-between text-xs text-[var(--um-text-error)]">
        <span>Permanently delete this message? This cannot be undone.</span>
        <div class="flex items-center gap-2">
          <button
            type="button"
            onclick={() => (confirmPermDelete = false)}
            class="px-3 py-1 rounded-full bg-bg border border-line-2 text-fg cursor-pointer"
          >
            Cancel
          </button>
          <button
            type="button"
            onclick={async () => {
              confirmPermDelete = false;
              await mailStore.deletePermanently(email.id);
            }}
            class="px-3 py-1 rounded-full bg-hot text-white font-semibold cursor-pointer"
          >
            Delete Forever
          </button>
        </div>
      </div>
    {/if}

    <!-- Scrollable Thread Canvas -->
    <div class="flex-1 overflow-y-auto px-6 sm:px-8 py-6">
      <div class="max-w-3xl">
        <!-- Subject + Account Origin Pill -->
        <div class="flex flex-wrap items-start justify-between gap-3 mb-5">
          <div class="flex items-center gap-2.5 flex-wrap">
            <h2 class="font-display text-xl font-bold tracking-tight text-fg leading-snug">{email.subject}</h2>
            {#if threadMessages.length > 1}
              <span class="px-2.5 py-0.5 rounded-full bg-[var(--g-chip-on)] border border-line-2 font-mono text-[10.5px] font-medium text-fg-2 tabular-nums">
                {threadMessages.length} messages
              </span>
            {/if}
          </div>
          {#if originAcc}
            <span
              class="inline-flex items-center gap-1.5 px-3 py-1 rounded-full bg-bg/60 border border-line-2 text-[11px] font-medium text-fg-2 shrink-0"
              title={`Received in ${originAcc.email}`}
            >
              <span class="size-2 rounded-full" style={`background-color: ${originAcc.color}`}></span>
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
              class="card rounded-2xl transition-colors {msg.isUnread
                ? 'border-[var(--g-chip-border)]'
                : 'border-line'}"
            >
              <!-- Collapsible Message Header -->
              <button
                type="button"
                onclick={() => toggleMessageExpanded(msg.id)}
                class="w-full px-4 py-3.5 flex items-start justify-between gap-4 text-left cursor-pointer"
              >
                <div class="flex items-start gap-3 min-w-0">
                  <div
                    class="size-9 rounded-full flex items-center justify-center text-xs font-semibold text-fg shrink-0 bg-bg border border-line-2 shadow-card"
                  >
                    {getInitials(msg.fromName)}
                  </div>
                  <div class="min-w-0">
                    <div class="flex items-center gap-2 flex-wrap">
                      {#if msg.isUnread}
                        <span class="size-2 rounded-full bg-[var(--st-progress)] shrink-0" title="Unread"></span>
                      {/if}
                      <span class="text-sm font-semibold text-fg">{msg.fromName}</span>
                      <span class="text-xs text-fg-3 font-mono">&lt;{msg.fromEmail}&gt;</span>
                    </div>
                    {#if isExpanded}
                      <div class="text-xs text-fg-2 mt-0.5 truncate">
                        To: {msg.to.join(', ')}
                        {#if msg.cc.length > 0}
                          <span class="text-fg-3 ml-2">CC: {msg.cc.join(', ')}</span>
                        {/if}
                      </div>
                    {:else}
                      <div class="text-xs text-fg-3 mt-0.5 truncate">{msg.snippet}</div>
                    {/if}
                  </div>
                </div>
                <div class="flex items-center gap-2 shrink-0 font-mono text-[11px] text-fg-3 tabular-nums">
                  {#if msg.attachments.length > 0}
                    <Paperclip class="size-3.5" />
                  {/if}
                  <span>{formatFullDate(msg.internalDate)}</span>
                  {#if isExpanded}
                    <ChevronDown class="size-4" />
                  {:else}
                    <ChevronRight class="size-4" />
                  {/if}
                </div>
              </button>

              {#if isExpanded}
                <div class="px-5 pb-5 pt-3 border-t border-line">
                  <!-- Privacy Banner: Blocked Remote Images -->
                  {#if remoteImagesBlocked}
                    <div class="mb-4 px-3.5 py-2.5 rounded-xl bg-bg/60 border border-line-2 flex items-center justify-between gap-3 text-xs">
                      <div class="flex items-center gap-2 text-fg-2">
                        <EyeOff class="size-4 text-[var(--st-warn)] shrink-0" />
                        <span>
                          Remote images are blocked to protect your privacy. Loading them may reveal your IP address and read time to the sender.
                        </span>
                      </div>
                      <button
                        type="button"
                        onclick={() => mailStore.allowRemoteImages(msg.id)}
                        class="px-3 py-1 rounded-full bg-bg hover:bg-[var(--g-ghost-hover)] border border-line-2 text-fg font-semibold shrink-0 cursor-pointer"
                      >
                        Load images
                      </button>
                    </div>
                  {/if}

                  <!-- Sanitized Message Body -->
                  <article class="email-body-content">
                    {#if msg.bodyLoaded === false}
                      <div class="text-xs text-fg-3 py-4">Loading message...</div>
                    {:else}
                      {@html renderedHtml}
                    {/if}
                  </article>

                  <!-- Attachments -->
                  {#if msg.attachments.length > 0}
                    <div class="mt-6 pt-4 border-t border-line">
                      <div class="flex items-center gap-2 text-xs font-semibold text-fg-2 mb-3">
                        <Paperclip class="size-3.5" />
                        <span>{msg.attachments.length} Attachment{msg.attachments.length > 1 ? 's' : ''}</span>
                        <span class="text-[10.5px] font-normal text-fg-3 flex items-center gap-1 ml-2">
                          <ShieldAlert class="size-3" /> Filename &amp; MIME validated; Save As destination chosen by you
                        </span>
                      </div>
                      <div class="grid grid-cols-1 sm:grid-cols-2 gap-2.5">
                        {#each msg.attachments as att (att.id)}
                          <div class="flex items-center justify-between gap-3 px-3.5 py-2.5 rounded-xl bg-bg/60 border border-line-2 hover:border-[var(--g-ghost-border)] transition-colors">
                            <div class="min-w-0">
                              <div class="text-xs font-medium text-fg truncate">{att.filename}</div>
                              <div class="font-mono text-[10px] text-fg-3 mt-0.5">
                                {formatFileSize(att.sizeBytes)} · {att.mimeType}
                              </div>
                            </div>
                            <button
                              type="button"
                              disabled={mailStore.downloadingAttachmentId === att.id}
                              onclick={() => mailStore.downloadAttachment(msg, att)}
                              title="Save As..."
                              class="p-2 rounded-full bg-[var(--g-chip-on)] hover:bg-[var(--g-ghost-hover)] text-fg-2 hover:text-fg disabled:opacity-50 shrink-0 transition-colors cursor-pointer"
                            >
                              <Download class="size-3.5" />
                            </button>
                          </div>
                        {/each}
                      </div>
                    </div>
                  {/if}

                  <!-- Per-Message Quick Reply Actions -->
                  <div class="mt-4 pt-3 border-t border-line/60 flex items-center gap-2">
                    <button
                      type="button"
                      onclick={() => mailStore.openReply(msg, 'reply')}
                      class="flex items-center gap-1.5 px-3 h-7 rounded-full bg-bg/60 hover:bg-bg border border-line-2 text-[11px] font-medium text-fg-2 hover:text-fg transition-colors cursor-pointer"
                    >
                      <Reply class="size-3" />
                      <span>Reply</span>
                    </button>
                    <button
                      type="button"
                      onclick={() => mailStore.openReply(msg, 'reply_all')}
                      class="flex items-center gap-1.5 px-3 h-7 rounded-full bg-bg/60 hover:bg-bg border border-line-2 text-[11px] font-medium text-fg-2 hover:text-fg transition-colors cursor-pointer"
                    >
                      <ReplyAll class="size-3" />
                      <span>Reply All</span>
                    </button>
                    <button
                      type="button"
                      onclick={() => mailStore.openReply(msg, 'forward')}
                      class="flex items-center gap-1.5 px-3 h-7 rounded-full bg-bg/60 hover:bg-bg border border-line-2 text-[11px] font-medium text-fg-2 hover:text-fg transition-colors cursor-pointer"
                    >
                      <Forward class="size-3" />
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
