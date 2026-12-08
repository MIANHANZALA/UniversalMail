<script>
  import { store, formatFullDate, formatBytes } from '$lib/store.svelte.js';
  import { api, isTauri } from '$lib/api.js';
  import EmailShadowView from './ui/EmailShadowView.svelte';
  import ProviderIcon from './ui/ProviderIcon.svelte';
  import {
    Archive,
    BellRing,
    CalendarPlus,
    CheckCircle2,
    ChevronDown,
    ChevronRight,
    Clock,
    Crown,
    Download,
    Eye,
    EyeOff,
    Forward,
    Mail,
    MailMinus,
    Paperclip,
    Reply,
    ReplyAll,
    RotateCcw,
    Send,
    ShieldCheck,
    Star,
    SunMoon,
    Tag,
    Trash2
  } from 'lucide-svelte';

  let expandedIds = $state({});
  let quickReplyText = $state('');
  let confirmDelete = $state(false);
  let showFollowUpMenu = $state(false);
  let showLabelMenu = $state(false);

  $effect(() => {
    const msgs = store.threadMessages;
    if (msgs.length > 0) {
      const next = {};
      msgs.forEach((m, idx) => {
        if (idx === msgs.length - 1 || m.isUnread) {
          next[m.id] = true;
        }
      });
      expandedIds = next;
      confirmDelete = false;
      quickReplyText = '';
    }
  });

  function toggleExpand(id) {
    expandedIds = { ...expandedIds, [id]: !expandedIds[id] };
  }

  function getInitials(name) {
    const parts = String(name || '?').trim().split(/\s+/);
    if (parts.length >= 2) return (parts[0][0] + parts[1][0]).toUpperCase();
    return (parts[0] || '?').slice(0, 2).toUpperCase();
  }

  async function handleLoadImages() {
    if (!store.selectedThreadKey) return;
    await store.loadThread(store.selectedThreadKey, true);
    store.showToast('Remote images loaded');
  }

  async function handleTrustSender(email) {
    await api.trustSender(email);
    await store.loadThread(store.selectedThreadKey, true);
    store.showToast(`Always trusting images from ${email}`);
  }

  function handleQuickReply() {
    const latest = store.threadMessages[store.threadMessages.length - 1];
    if (!latest || !quickReplyText.trim()) return;
    store.queueSendWithUndo({
      accountId: latest.accountId,
      to: [latest.fromEmail],
      cc: [],
      bcc: [],
      subject: latest.subject.toLowerCase().startsWith('re:') ? latest.subject : `Re: ${latest.subject}`,
      bodyText: quickReplyText.trim(),
      bodyHtml: `<p>${quickReplyText.trim().replace(/\n/g, '<br/>')}</p>`,
      inReplyTo: latest.rfcMessageId || null,
      attachments: []
    });
    quickReplyText = '';
  }
</script>

<main class="glass flex-1 flex flex-col min-w-0 min-h-0 rounded-[24px] overflow-hidden">
  {#if store.threadMessages.length === 0}
    <div class="flex-1 flex flex-col items-center justify-center p-8 text-center">
      <div class="flex size-12 items-center justify-center rounded-2xl border border-line-2 bg-bg/60 mb-3 shadow-card">
        <Mail class="size-5 text-fg-2" />
      </div>
      <h2 class="font-display text-lg font-bold tracking-[-0.02em] text-fg">Select a conversation</h2>
      <p class="text-[13px] text-fg-3 mt-1 max-w-xs">
        Choose a message on the left, or press <kbd class="rounded-md border border-line-2 bg-bg/70 px-1.5 font-mono text-[10px]">J</kbd> / <kbd class="rounded-md border border-line-2 bg-bg/70 px-1.5 font-mono text-[10px]">K</kbd> to step through your inbox.
      </p>
    </div>
  {:else}
    {@const latest = store.threadMessages[store.threadMessages.length - 1]}
    {@const allIds = store.threadMessages.map((m) => m.id)}
    {@const anyBlockedImages = store.threadMessages.some((m) => m.hasRemoteImages && !m.imagesLoaded)}

    <!-- Top Action Ribbon -->
    <div class="h-14 px-5 border-b border-line flex items-center justify-between gap-3 shrink-0">
      <div class="flex items-center gap-2">
        <button
          type="button"
          data-magnetic
          onclick={() => store.openCompose('reply', latest)}
          class="btn-ink inline-flex h-8 items-center gap-1.5 rounded-full px-3.5 text-[12.5px] font-semibold cursor-pointer transition-transform active:scale-[0.97]"
        >
          <Reply class="size-3.5" />
          <span>Reply</span>
        </button>
        <button
          type="button"
          onclick={() => store.openCompose('reply_all', latest)}
          class="inline-flex h-8 items-center gap-1.5 rounded-full border border-line-2 bg-bg/60 px-3 text-[12.5px] font-medium text-fg-2 hover:border-[var(--g-ghost-border)] hover:text-fg cursor-pointer transition-colors"
        >
          <ReplyAll class="size-3.5" />
          <span>Reply all</span>
        </button>
        <button
          type="button"
          onclick={() => store.openCompose('forward', latest)}
          class="inline-flex h-8 items-center gap-1.5 rounded-full border border-line-2 bg-bg/60 px-3 text-[12.5px] font-medium text-fg-2 hover:border-[var(--g-ghost-border)] hover:text-fg cursor-pointer transition-colors"
        >
          <Forward class="size-3.5" />
          <span>Forward</span>
        </button>
      </div>

      <div class="flex items-center gap-1">
        <button
          type="button"
          onclick={() => (store.readerPaperMode = !store.readerPaperMode)}
          title="Toggle Paper backdrop for white-background emails"
          class="inline-flex h-8 items-center gap-1.5 rounded-full border px-3 text-[12px] font-medium cursor-pointer transition-colors {store.readerPaperMode
            ? 'border-[var(--g-chip-border)] bg-bg text-fg shadow-card'
            : 'border-line-2 bg-bg/50 text-fg-2 hover:border-[var(--g-ghost-border)] hover:text-fg'}"
        >
          <SunMoon class="size-3.5" />
          <span>{store.readerPaperMode ? 'Paper on' : 'Paper view'}</span>
        </button>

        <div class="relative">
          <button
            type="button"
            onclick={async () => {
              showLabelMenu = !showLabelMenu;
              if (showLabelMenu) {
                store.activeMessageLabelIds = await api.getMessageLabels(latest.id).catch(() => []);
              }
            }}
            title="Apply Labels"
            class="flex size-8 items-center justify-center rounded-full text-fg-3 hover:bg-[var(--g-ghost-hover)] hover:text-fg cursor-pointer transition-colors"
          >
            <Tag class="size-4" />
          </button>
          {#if showLabelMenu}
            <div class="glass absolute right-0 top-9 z-30 w-48 rounded-2xl border border-line-2 bg-bg/95 p-1.5 shadow-xl space-y-0.5">
              <p class="px-2.5 py-1 text-[10.5px] font-semibold uppercase tracking-wider text-fg-3">Labels</p>
              {#each store.labels as lbl (lbl.id)}
                {@const has = store.activeMessageLabelIds.includes(lbl.id)}
                <button
                  type="button"
                  onclick={() => store.toggleLabelOnMessage(latest.id, lbl.id)}
                  class="w-full flex items-center gap-2 rounded-xl px-2.5 py-1.5 text-[12px] text-fg hover:bg-[var(--g-ghost-hover)] cursor-pointer"
                >
                  <span class="size-2.5 rounded-sm shrink-0" style={`background:${lbl.color}`}></span>
                  <span class="truncate flex-1 text-left">{lbl.name}</span>
                  {#if has}
                    <span class="text-[11px] font-bold text-[#CFA867]">✓</span>
                  {/if}
                </button>
              {/each}
            </div>
          {/if}
        </div>

        <button
          type="button"
          onclick={() => store.toggleVip(latest.fromEmail)}
          title={latest.isVip ? 'Remove VIP sender' : 'Mark sender as VIP (always Priority)'}
          class="flex size-8 items-center justify-center rounded-full hover:bg-[var(--g-ghost-hover)] cursor-pointer transition-colors {latest.isVip
            ? 'text-[#CFA867]'
            : 'text-fg-3 hover:text-fg'}"
        >
          <Crown class="size-4" />
        </button>

        <button
          type="button"
          onclick={() =>
            store.openCalendarWithDraft({
              accountId: latest.accountId,
              title: `Follow-up: ${latest.subject}`,
              attendees: latest.fromEmail || '',
              description: `From: ${latest.fromName} <${latest.fromEmail}>\n\n${latest.snippet || ''}`
            })
          }
          title="Schedule in Unified Calendar"
          class="flex size-8 items-center justify-center rounded-full text-fg-3 hover:bg-[var(--g-ghost-hover)] hover:text-fg cursor-pointer transition-colors"
        >
          <CalendarPlus class="size-4" />
        </button>

        <div class="relative">
          <button
            type="button"
            onclick={() => (showFollowUpMenu = !showFollowUpMenu)}
            title="Follow-Up Radar (remind if no reply)"
            class="flex size-8 items-center justify-center rounded-full text-fg-3 hover:bg-[var(--g-ghost-hover)] hover:text-fg cursor-pointer transition-colors"
          >
            <BellRing class="size-4" />
          </button>
          {#if showFollowUpMenu}
            <div class="glass absolute right-0 top-9 z-30 w-44 rounded-2xl border border-line-2 bg-bg/95 p-1.5 shadow-xl space-y-0.5">
              <p class="px-2.5 py-1 text-[10.5px] font-semibold uppercase tracking-wider text-fg-3">Remind if no reply</p>
              {#each [2, 3, 7] as d}
                <button
                  type="button"
                  onclick={() => {
                    showFollowUpMenu = false;
                    void store.createFollowUp(
                      latest.accountId,
                      latest.threadKey,
                      latest.subject,
                      latest.fromEmail,
                      d
                    );
                  }}
                  class="w-full text-left rounded-xl px-2.5 py-1.5 text-[12px] text-fg hover:bg-[var(--g-ghost-hover)] cursor-pointer"
                >
                  In {d} days
                </button>
              {/each}
            </div>
          {/if}
        </div>

        {#if latest.unsubscribeUrl || latest.unsubscribeMailto}
          <button
            type="button"
            onclick={() => store.unsubscribeMessage(latest)}
            title="1-Click Unsubscribe"
            class="inline-flex h-8 items-center gap-1 rounded-full border border-line-2 bg-bg/70 px-2.5 text-[11.5px] font-medium text-fg-2 hover:text-fg hover:border-fg/30 cursor-pointer transition-colors"
          >
            <MailMinus class="size-3.5" />
            <span>Unsubscribe</span>
          </button>
        {/if}

        <button
          type="button"
          onclick={() => store.performAction([latest.id], latest.isStarred ? 'unstar' : 'star')}
          title="Star (S)"
          class="flex size-8 items-center justify-center rounded-full text-fg-3 hover:bg-[var(--g-ghost-hover)] hover:text-fg cursor-pointer transition-colors"
        >
          <Star class="size-4 {latest.isStarred ? 'fill-[var(--pr-medium)] text-[var(--pr-medium)]' : ''}" />
        </button>

        <button
          type="button"
          onclick={() => store.performAction(allIds, 'snooze', 4)}
          title="Snooze 4h"
          class="flex size-8 items-center justify-center rounded-full text-fg-3 hover:bg-[var(--g-ghost-hover)] hover:text-fg cursor-pointer transition-colors"
        >
          <Clock class="size-4" />
        </button>

        {#if latest.folder !== 'archive' && latest.folder !== 'trash'}
          <button
            type="button"
            onclick={() => store.performAction(allIds, 'archive')}
            title="Archive (E)"
            class="flex size-8 items-center justify-center rounded-full text-fg-3 hover:bg-[var(--g-ghost-hover)] hover:text-fg cursor-pointer transition-colors"
          >
            <Archive class="size-4" />
          </button>
        {/if}

        {#if latest.folder === 'trash'}
          <button
            type="button"
            onclick={() => store.performAction(allIds, 'restore')}
            title="Restore to Inbox"
            class="flex size-8 items-center justify-center rounded-full text-[var(--st-done)] hover:bg-[var(--g-ghost-hover)] cursor-pointer transition-colors"
          >
            <RotateCcw class="size-4" />
          </button>
          <button
            type="button"
            onclick={() => (confirmDelete = true)}
            title="Delete forever"
            class="flex size-8 items-center justify-center rounded-full text-hot hover:bg-hot/10 cursor-pointer transition-colors"
          >
            <Trash2 class="size-4" />
          </button>
        {:else}
          <button
            type="button"
            onclick={() => store.performAction(allIds, 'trash')}
            title="Move to Trash (#)"
            class="flex size-8 items-center justify-center rounded-full text-fg-3 hover:bg-hot/10 hover:text-hot cursor-pointer transition-colors"
          >
            <Trash2 class="size-4" />
          </button>
        {/if}
      </div>
    </div>

    {#if confirmDelete}
      <div class="px-6 py-2.5 bg-hot/10 border-b border-hot/25 flex items-center justify-between text-xs text-hot">
        <span>Permanently delete this conversation from your local vault?</span>
        <div class="flex items-center gap-2">
          <button
            type="button"
            onclick={() => (confirmDelete = false)}
            class="h-7 px-3 rounded-full border border-line-2 bg-bg text-fg text-xs font-medium cursor-pointer"
          >
            Cancel
          </button>
          <button
            type="button"
            onclick={() => store.performAction(allIds, 'delete')}
            class="h-7 px-3 rounded-full bg-hot text-white font-semibold text-xs cursor-pointer"
          >
            Delete forever
          </button>
        </div>
      </div>
    {/if}

    <!-- Thread Canvas -->
    <div class="flex-1 overflow-y-auto px-7 py-6">
      <div class="max-w-4xl mx-auto space-y-5">
        <!-- Editorial Subject Header -->
        <div class="space-y-3">
          <div class="flex flex-wrap items-start justify-between gap-4">
            <div class="space-y-1.5 min-w-0">
              <div class="flex items-center gap-2.5 flex-wrap">
                <h2 class="font-display text-[24px] font-bold tracking-[-0.025em] text-fg leading-snug">
                  {latest.subject}
                </h2>
                {#if store.threadMessages.length > 1}
                  <span class="px-2.5 py-0.5 rounded-full border border-[var(--g-chip-border)] bg-bg text-xs font-mono font-medium text-fg-2 tabular-nums">
                    {store.threadMessages.length} messages
                  </span>
                {/if}
              </div>
              <div class="flex items-center gap-3 text-xs text-fg-3">
                <span class="inline-flex items-center gap-1.5 text-[var(--st-done)] font-medium">
                  <ShieldCheck class="size-3.5" />
                  <span>Encrypted locally</span>
                </span>
                <span>Received in {latest.accountEmail}</span>
              </div>
            </div>

            <span class="inline-flex items-center gap-2 px-3 py-1.5 rounded-full border border-line-2 bg-bg/70 text-xs font-medium text-fg shrink-0 shadow-card">
              <ProviderIcon provider={latest.provider} size={14} />
              <span>{latest.accountLabel}</span>
            </span>
          </div>

          <div class="divider-run"></div>
        </div>

        <!-- Privacy Shield Banner -->
        {#if anyBlockedImages}
          <div class="card rounded-2xl p-3.5 flex flex-wrap items-center justify-between gap-3 text-[13px]">
            <div class="flex items-center gap-2.5 text-fg-2">
              <span class="flex size-8 items-center justify-center rounded-full border border-line-2 bg-bg/70 text-fg">
                <EyeOff class="size-4" />
              </span>
              <span>Remote images are blocked to protect your IP address and read privacy.</span>
            </div>
            <div class="flex items-center gap-2">
              <button
                type="button"
                onclick={handleLoadImages}
                class="btn-ink inline-flex h-8 items-center gap-1.5 rounded-full px-3.5 text-xs font-semibold cursor-pointer"
              >
                <Eye class="size-3.5" />
                <span>Load images</span>
              </button>
              <button
                type="button"
                onclick={() => handleTrustSender(latest.fromEmail)}
                class="inline-flex h-8 items-center gap-1.5 rounded-full border border-line-2 bg-bg/60 px-3 text-xs font-medium text-fg-2 hover:border-[var(--g-ghost-border)] hover:text-fg cursor-pointer transition-colors"
              >
                <CheckCircle2 class="size-3.5 text-[var(--st-done)]" />
                <span>Always trust sender</span>
              </button>
            </div>
          </div>
        {/if}

        <!-- Collapsible Thread Cards -->
        {#each store.threadMessages as msg (msg.id)}
          {@const isOpen = Boolean(expandedIds[msg.id])}
          <article class="card rounded-card overflow-hidden">
            <button
              type="button"
              onclick={() => toggleExpand(msg.id)}
              class="w-full px-5 py-3.5 flex items-center justify-between gap-3 text-left hover:bg-[var(--g-ghost-hover)] cursor-pointer transition-colors"
            >
              <div class="flex items-center gap-3 min-w-0">
                {#if isOpen}
                  <ChevronDown class="size-4 text-fg-3 shrink-0" />
                {:else}
                  <ChevronRight class="size-4 text-fg-3 shrink-0" />
                {/if}
                <div class="size-9 rounded-xl flex items-center justify-center text-xs font-semibold shrink-0 border border-line-2 bg-bg text-fg">
                  {getInitials(msg.fromName)}
                </div>
                <div class="min-w-0">
                  <div class="flex items-baseline gap-2 flex-wrap">
                    <span class="text-[14px] font-semibold text-fg">{msg.fromName}</span>
                    <span class="text-xs text-fg-3 font-mono">&lt;{msg.fromEmail}&gt;</span>
                  </div>
                  {#if !isOpen}
                    <div class="text-xs text-fg-3 truncate mt-0.5">{msg.snippet}</div>
                  {:else}
                    <div class="text-xs text-fg-2 truncate mt-0.5">To: {(msg.to || []).join(', ')}</div>
                  {/if}
                </div>
              </div>
              <span class="font-mono text-[11px] text-fg-3 shrink-0 tabular-nums">
                {formatFullDate(msg.internalDate)}
              </span>
            </button>

            {#if isOpen}
              <div class="px-5 pb-5 pt-2 border-t border-line space-y-4">
                {#if msg.attachments && msg.attachments.length > 0}
                  <div class="flex flex-wrap gap-2 pt-1">
                    {#each msg.attachments as att (att.id)}
                      {#if isTauri()}
                        <button
                          type="button"
                          onclick={async () => {
                            try {
                              const res = await api.saveAttachment(att.id);
                              store.showToast(`Saved ${res.filename} to Downloads`);
                            } catch (e) {
                              store.showToast(e.message || 'Could not save attachment');
                            }
                          }}
                          class="inline-flex items-center gap-2 px-3 py-1.5 rounded-full border border-line-2 bg-bg/70 hover:border-[var(--g-ghost-border)] text-xs text-fg transition-colors cursor-pointer"
                        >
                          <Paperclip class="size-3.5 text-fg-2" />
                          <span class="font-medium">{att.filename}</span>
                          <span class="text-fg-3 font-mono tabular-nums">({formatBytes(att.sizeBytes)})</span>
                          <Download class="size-3 text-fg-3" />
                        </button>
                        {#if (att.filename || '').toLowerCase().endsWith('.ics') || (att.mimeType || '').toLowerCase().includes('calendar')}
                          <button
                            type="button"
                            onclick={() => store.importIcsAttachment(att.id, msg.accountId)}
                            class="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-full bg-fg text-bg text-xs font-semibold hover:opacity-90 cursor-pointer"
                          >
                            <span>Add to Calendar</span>
                          </button>
                        {/if}
                      {:else}
                        <a
                          href={api.attachmentUrl(att.id)}
                          download={att.filename}
                          class="inline-flex items-center gap-2 px-3 py-1.5 rounded-full border border-line-2 bg-bg/70 hover:border-[var(--g-ghost-border)] text-xs text-fg transition-colors"
                        >
                          <Paperclip class="size-3.5 text-fg-2" />
                          <span class="font-medium">{att.filename}</span>
                          <span class="text-fg-3 font-mono tabular-nums">({formatBytes(att.sizeBytes)})</span>
                          <Download class="size-3 text-fg-3" />
                        </a>
                      {/if}
                    {/each}
                  </div>
                {/if}

                <EmailShadowView html={msg.bodyHtml} paperMode={store.readerPaperMode} />
              </div>
            {/if}
          </article>
        {/each}

        <!-- Quick Reply Box -->
        <div class="card rounded-card p-4 space-y-3">
          <div class="flex items-center justify-between text-xs text-fg-3">
            <span>Quick reply to <strong class="text-fg">{latest.fromName}</strong></span>
            <span>Via {latest.accountLabel}</span>
          </div>
          <textarea
            rows="3"
            bind:value={quickReplyText}
            placeholder="Write a quick reply..."
            class="w-full rounded-xl border border-line-2 bg-bg/60 p-3 text-[13.5px] text-fg placeholder:text-fg-3 focus:border-[var(--g-ghost-border)] focus:outline-none resize-none"
          ></textarea>
          <div class="flex justify-end">
            <button
              type="button"
              disabled={!quickReplyText.trim()}
              onclick={handleQuickReply}
              class="btn-ink inline-flex h-9 items-center gap-2 rounded-full px-4 text-[13px] font-semibold cursor-pointer disabled:opacity-45"
            >
              <Send class="size-3.5" />
              <span>Send reply</span>
            </button>
          </div>
        </div>
      </div>
    </div>
  {/if}
</main>
