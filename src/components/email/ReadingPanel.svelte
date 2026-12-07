<script lang="ts">
  import { mailStore } from '$lib/stores/mailStore.svelte';
  import { formatFileSize, formatFullDate, getInitials } from '$lib/utils/format';
  import {
    AlertTriangle,
    Archive,
    BookmarkCheck,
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

  $effect(() => {
    const sel = mailStore.selectedEmail;
    if (sel && sel.bodyLoaded === false) {
      void mailStore.ensureEmailBodyLoaded(sel.id);
    }
  });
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
    {@const threadMsgs = mailStore.selectedThreadMessages}
    {@const remoteImagesBlocked =
      email.hasRemoteImages &&
      mailStore.settings.block_remote_images &&
      !mailStore.allowedRemoteImageEmailIds[email.id]}

    <!-- Reading Toolbar -->
    <div class="h-12 px-5 border-b border-[var(--um-border-subtle)] flex items-center justify-between gap-3 shrink-0 bg-[var(--um-bg-list)]">
      <div class="flex items-center gap-1.5">
        <button
          type="button"
          onclick={() => mailStore.openReply(email, 'reply')}
          class="flex items-center gap-1.5 px-2.5 h-7 rounded-md bg-[var(--um-bg-elevated)] hover:bg-[var(--um-bg-hover)] border border-[var(--um-border-strong)] text-xs font-medium text-[var(--um-text-primary)] cursor-pointer"
        >
          <Reply class="w-3.5 h-3.5" />
          <span>Reply</span>
        </button>

        <button
          type="button"
          onclick={() => mailStore.openReply(email, 'reply_all')}
          class="flex items-center gap-1.5 px-2.5 h-7 rounded-md bg-[var(--um-bg-elevated)] hover:bg-[var(--um-bg-hover)] border border-[var(--um-border-strong)] text-xs font-medium text-[var(--um-text-body)] cursor-pointer"
        >
          <ReplyAll class="w-3.5 h-3.5" />
          <span>Reply All</span>
        </button>

        <button
          type="button"
          onclick={() => mailStore.openReply(email, 'forward')}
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

    <!-- Scrollable Message Canvas -->
    <div class="flex-1 overflow-y-auto px-7 py-6">
      <div class="max-w-3xl">
        <!-- Subject + Account Origin Pill -->
        <div class="flex flex-wrap items-start justify-between gap-3 mb-5">
          <div class="flex items-center gap-2.5">
            <h2 class="text-lg font-semibold text-[var(--um-text-primary)] leading-snug">{email.subject}</h2>
            {#if threadMsgs.length > 1}
              <span class="px-2 py-0.5 rounded-full bg-[var(--um-bg-elevated)] border border-[var(--um-border-subtle)] text-[10px] font-semibold text-[var(--um-text-secondary)]">
                {threadMsgs.length} messages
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

        <!-- Sender Metadata Card -->
        <div class="flex items-start justify-between gap-4 pb-5 border-b border-[var(--um-border-subtle)]">
          <div class="flex items-start gap-3 min-w-0">
            <div
              class="w-9 h-9 rounded-full flex items-center justify-center text-xs font-semibold text-[var(--um-text-primary)] shrink-0"
              style={`background-color: ${originAcc?.color ?? '#4c8bf5'}28; border: 1px solid ${originAcc?.color ?? '#4c8bf5'}66;`}
            >
              {getInitials(email.fromName)}
            </div>
            <div class="min-w-0">
              <div class="flex items-baseline gap-2 flex-wrap">
                <span class="text-sm font-semibold text-[var(--um-text-primary)]">{email.fromName}</span>
                <span class="text-xs text-[var(--um-text-muted)] font-mono">&lt;{email.fromEmail}&gt;</span>
              </div>
              <div class="text-xs text-[var(--um-text-secondary)] mt-0.5 truncate">
                To: {email.to.join(', ')}
                {#if email.cc.length > 0}
                  <span class="text-[var(--um-text-muted)] ml-2">CC: {email.cc.join(', ')}</span>
                {/if}
              </div>
            </div>
          </div>
          <div class="text-xs text-[var(--um-text-muted)] shrink-0">{formatFullDate(email.internalDate)}</div>
        </div>

        <!-- Privacy Banner: Blocked Remote Images -->
        {#if remoteImagesBlocked}
          <div class="mt-4 px-3.5 py-2.5 rounded-lg bg-[var(--um-bg-elevated)] border border-[var(--um-border-strong)] flex items-center justify-between gap-3 text-xs">
            <div class="flex items-center gap-2 text-[var(--um-text-secondary)]">
              <EyeOff class="w-4 h-4 text-[#f59e0b] shrink-0" />
              <span>Remote images and tracking pixels were blocked to protect your privacy.</span>
            </div>
            <button
              type="button"
              onclick={() => mailStore.allowRemoteImages(email.id)}
              class="px-2.5 py-1 rounded bg-[var(--um-bg-active)] hover:bg-[var(--um-bg-hover)] border border-[var(--um-border-strong)] text-[var(--um-text-primary)] font-medium shrink-0 cursor-pointer"
            >
              Load images
            </button>
          </div>
        {/if}

        <!-- Sanitized Message Body -->
        <article class="mt-6 email-body-content">
          {#if email.bodyLoaded === false}
            <div class="text-xs text-[var(--um-text-muted)] py-6">Loading message...</div>
          {:else}
            {@html email.bodyHtmlSanitized}
          {/if}
        </article>

        <!-- Attachments -->
        {#if email.attachments.length > 0}
          <div class="mt-8 pt-5 border-t border-[var(--um-border-subtle)]">
            <div class="flex items-center gap-2 text-xs font-semibold text-[var(--um-text-secondary)] mb-3">
              <Paperclip class="w-3.5 h-3.5" />
              <span>{email.attachments.length} Attachment{email.attachments.length > 1 ? 's' : ''}</span>
              <span class="text-[10px] font-normal text-[var(--um-text-muted)] flex items-center gap-1 ml-2">
                <ShieldAlert class="w-3 h-3" /> Filename &amp; MIME validated; never auto-executed
              </span>
            </div>
            <div class="grid grid-cols-1 sm:grid-cols-2 gap-2.5">
              {#each email.attachments as att (att.id)}
                <div class="flex items-center justify-between gap-3 px-3 py-2.5 rounded-lg bg-[var(--um-bg-elevated)] border border-[var(--um-border-subtle)] hover:border-[var(--um-border-strong)] transition-colors">
                  <div class="min-w-0">
                    <div class="text-xs font-medium text-[var(--um-text-primary)] truncate">{att.filename}</div>
                    <div class="text-[10px] text-[var(--um-text-muted)] mt-0.5">
                      {formatFileSize(att.sizeBytes)} · {att.mimeType}
                    </div>
                  </div>
                  <button
                    type="button"
                    onclick={() => mailStore.downloadAttachment(email, att)}
                    title="Download safely"
                    class="p-1.5 rounded-md bg-[var(--um-bg-sidebar)] hover:bg-[var(--um-bg-active)] text-[var(--um-text-secondary)] hover:text-[var(--um-text-primary)] shrink-0 cursor-pointer"
                  >
                    <Download class="w-3.5 h-3.5" />
                  </button>
                </div>
              {/each}
            </div>
          </div>
        {/if}
      </div>
    </div>
  {/if}
</main>
