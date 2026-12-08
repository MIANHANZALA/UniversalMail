<script>
  import { store, formatBytes } from '$lib/store.svelte.js';
  import { api } from '$lib/api.js';
  import GlassSelect from './ui/GlassSelect.svelte';
  import {
    AlertTriangle,
    BellRing,
    Bold,
    Clock,
    Code,
    FileText,
    Italic,
    Link2,
    List,
    Paperclip,
    Save,
    Send,
    Underline,
    X
  } from 'lucide-svelte';

  let showCcBcc = $state(false);
  let editorEl = $state(null);
  let fileInput = $state(null);
  let showSnippetsMenu = $state(false);
  let showScheduleMenu = $state(false);
  let customScheduleStr = $state('');
  let followUpDays = $state(0);

  const accountOptions = $derived(
    store.accounts.map((a) => ({
      value: a.id,
      label: `${a.customLabel} (${a.email})`
    }))
  );

  const isAccountMismatch = $derived(
    store.compose.originatingAccountId !== null &&
      store.compose.accountId !== store.compose.originatingAccountId
  );

  $effect(() => {
    if (store.compose.isOpen && editorEl && editorEl.innerHTML !== store.compose.bodyHtml) {
      editorEl.innerHTML = store.compose.bodyHtml || '';
    }
  });

  function execFormat(cmd, val = null) {
    document.execCommand(cmd, false, val);
    syncEditor();
  }

  function insertLink() {
    const url = window.prompt('Enter link URL (https://...)');
    if (url && (url.startsWith('https://') || url.startsWith('http://') || url.startsWith('mailto:'))) {
      execFormat('createLink', url);
    }
  }

  function syncEditor() {
    if (!editorEl) return;
    store.compose.bodyHtml = editorEl.innerHTML;
    store.compose.bodyText = editorEl.innerText;
  }

  async function handlePaste(e) {
    const items = e.clipboardData?.items;
    if (!items) return;
    for (const item of items) {
      if (item.type.startsWith('image/')) {
        e.preventDefault();
        const file = item.getAsFile();
        if (!file) continue;
        const reader = new FileReader();
        reader.onload = () => {
          const dataUrl = String(reader.result || '');
          document.execCommand('insertImage', false, dataUrl);
          syncEditor();
        };
        reader.readAsDataURL(file);
        return;
      }
    }
  }

  async function handleFiles(e) {
    const input = e.currentTarget;
    if (!input.files) return;
    for (const file of Array.from(input.files)) {
      if (file.size > 25 * 1024 * 1024) {
        store.showToast(`${file.name} exceeds 25 MB limit`);
        continue;
      }
      const buf = await file.arrayBuffer();
      const bytes = new Uint8Array(buf);
      let bin = '';
      for (let i = 0; i < bytes.length; i++) bin += String.fromCharCode(bytes[i]);
      store.compose.attachments = [
        ...store.compose.attachments,
        {
          filename: file.name,
          mimeType: file.type || 'application/octet-stream',
          sizeBytes: file.size,
          dataBase64: btoa(bin)
        }
      ];
    }
    input.value = '';
  }

  function buildPayload() {
    syncEditor();
    return {
      accountId: store.compose.accountId,
      to: store.compose.to.split(',').map((s) => s.trim()).filter(Boolean),
      cc: store.compose.cc.split(',').map((s) => s.trim()).filter(Boolean),
      bcc: store.compose.bcc.split(',').map((s) => s.trim()).filter(Boolean),
      subject: store.compose.subject || '(no subject)',
      bodyText: store.compose.bodyText,
      bodyHtml: store.compose.bodyHtml,
      inReplyTo: store.compose.inReplyTo,
      attachments: store.compose.attachments
    };
  }

  function handleSend() {
    const payload = buildPayload();
    if (!payload.accountId || payload.to.length === 0) {
      store.showToast('Select a sender account and enter at least one recipient');
      return;
    }
    const fDays = followUpDays;
    followUpDays = 0;
    store.queueSendWithUndo(payload);
    if (fDays > 0 && payload.to[0]) {
      void store.createFollowUp(
        payload.accountId,
        payload.inReplyTo || `sent:${Date.now()}`,
        payload.subject,
        payload.to[0],
        fDays
      );
    }
  }

  async function handleSchedule(sendAtMs) {
    const payload = buildPayload();
    if (!payload.accountId || payload.to.length === 0) {
      store.showToast('Select a sender account and enter at least one recipient');
      return;
    }
    const fDays = followUpDays;
    followUpDays = 0;
    showScheduleMenu = false;
    store.compose.isOpen = false;
    await store.scheduleEmailSend(payload, sendAtMs, fDays);
  }

  function nextMorningMs(daysAhead = 1, hour = 9) {
    const d = new Date();
    d.setDate(d.getDate() + daysAhead);
    d.setHours(hour, 0, 0, 0);
    return d.getTime();
  }

  function nextMondayMorningMs() {
    const d = new Date();
    const diff = (8 - d.getDay()) % 7 || 7;
    d.setDate(d.getDate() + diff);
    d.setHours(9, 0, 0, 0);
    return d.getTime();
  }

  function insertSnippet(snip) {
    if (!editorEl) return;
    const html = snip.body
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/\n/g, '<br/>');
    editorEl.focus();
    document.execCommand('insertHTML', false, html);
    syncEditor();
    showSnippetsMenu = false;
  }

  function tryExpandSlashShortcut() {
    if (!editorEl || !store.snippets.length) return false;
    const text = editorEl.innerText || '';
    const m = text.match(/\/([a-z0-9_-]+)$/i);
    if (!m) return false;
    const sc = m[1].toLowerCase();
    const found = store.snippets.find((s) => s.shortcut.toLowerCase() === sc);
    if (!found) return false;
    const escaped = found.body
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/\n/g, '<br/>');
    editorEl.innerHTML = editorEl.innerHTML.replace(new RegExp(`/${m[1]}(?:&nbsp;|\\s)*$`, 'i'), escaped);
    syncEditor();
    return true;
  }

  async function handleSaveDraft() {
    const payload = buildPayload();
    if (!payload.accountId) return;
    try {
      const res = await api.saveDraft({ ...payload, draftId: store.compose.draftId });
      store.compose.draftId = res.draftId;
      store.showToast('Draft saved locally');
    } catch (e) {
      store.showToast(e.message);
    }
  }
</script>

{#if store.compose.isOpen}
  <div class="fixed inset-0 z-50 flex items-center justify-center p-3 sm:p-4">
    <div
      class="animate-fade-in absolute inset-0 bg-[rgb(10_10_12/0.28)] dark:bg-black/60 backdrop-blur-sm"
      onclick={() => (store.compose.isOpen = false)}
      role="presentation"
    ></div>

    <div
      role="dialog"
      aria-modal="true"
      aria-label="Compose message"
      class="glass animate-dialog-in relative w-full max-w-2xl rounded-[24px] flex flex-col overflow-hidden [--g-glass:var(--g-glass-strong)]"
    >
      <div class="px-5 py-3.5 border-b border-line flex items-center justify-between">
        <span class="font-display text-sm font-bold text-fg">
          {store.compose.mode === 'reply'
            ? 'Reply'
            : store.compose.mode === 'reply_all'
              ? 'Reply all'
              : store.compose.mode === 'forward'
                ? 'Forward message'
                : 'New message'}
        </span>
        <button
          type="button"
          onclick={() => (store.compose.isOpen = false)}
          aria-label="Close compose"
          class="size-7 rounded-full flex items-center justify-center text-fg-3 hover:text-fg hover:bg-[var(--g-ghost-hover)] cursor-pointer transition-colors"
        >
          <X class="size-4" />
        </button>
      </div>

      <datalist id="lm-contacts-list">
        {#each store.contacts as c (c.email)}
          <option value={c.email}>{c.displayName ? `${c.displayName} <${c.email}>` : c.email}</option>
        {/each}
      </datalist>

      <div class="p-5 space-y-3 text-[13.5px]">
        <div class="flex items-center gap-3 pb-2.5 border-b border-line">
          <span class="w-14 text-xs font-medium text-fg-3 shrink-0">From</span>
          <div class="flex-1">
            <GlassSelect ariaLabel="Sender account" bind:value={store.compose.accountId} options={accountOptions} />
          </div>
        </div>

        {#if isAccountMismatch}
          <div class="p-2.5 rounded-xl bg-[var(--pr-medium)]/10 border border-[var(--pr-medium)]/30 text-xs text-[var(--pr-medium)] flex items-center gap-2">
            <AlertTriangle class="size-4 shrink-0" />
            <span>You switched sender away from the account that received this email.</span>
          </div>
        {/if}

        <div class="flex items-center gap-3 pb-2.5 border-b border-line">
          <label for="cmp-to" class="w-14 text-xs font-medium text-fg-3 shrink-0">To</label>
          <input
            id="cmp-to"
            type="text"
            list="lm-contacts-list"
            bind:value={store.compose.to}
            placeholder="recipient@domain.com"
            class="flex-1 bg-transparent text-fg placeholder:text-fg-3 focus:outline-none focus:shadow-none"
          />
          <button
            type="button"
            onclick={() => (showCcBcc = !showCcBcc)}
            class="text-xs font-medium text-fg-3 hover:text-fg cursor-pointer"
          >
            CC / BCC
          </button>
        </div>

        {#if showCcBcc || store.compose.cc}
          <div class="flex items-center gap-3 pb-2.5 border-b border-line">
            <label for="cmp-cc" class="w-14 text-xs font-medium text-fg-3 shrink-0">CC</label>
            <input
              id="cmp-cc"
              type="text"
              list="lm-contacts-list"
              bind:value={store.compose.cc}
              placeholder="cc@domain.com"
              class="flex-1 bg-transparent text-fg focus:outline-none focus:shadow-none"
            />
          </div>
          <div class="flex items-center gap-3 pb-2.5 border-b border-line">
            <label for="cmp-bcc" class="w-14 text-xs font-medium text-fg-3 shrink-0">BCC</label>
            <input
              id="cmp-bcc"
              type="text"
              list="lm-contacts-list"
              bind:value={store.compose.bcc}
              placeholder="bcc@domain.com"
              class="flex-1 bg-transparent text-fg focus:outline-none focus:shadow-none"
            />
          </div>
        {/if}

        <div class="flex items-center gap-3 pb-2.5 border-b border-line">
          <label for="cmp-subj" class="w-14 text-xs font-medium text-fg-3 shrink-0">Subject</label>
          <input
            id="cmp-subj"
            type="text"
            bind:value={store.compose.subject}
            placeholder="Subject"
            class="flex-1 bg-transparent text-fg font-medium focus:outline-none focus:shadow-none"
          />
        </div>

        <!-- Rich Text Toolbar -->
        <div class="flex items-center gap-1 pb-1.5 border-b border-line">
          <button type="button" onclick={() => execFormat('bold')} title="Bold" class="p-1.5 rounded-lg hover:bg-[var(--g-ghost-hover)] text-fg-2 hover:text-fg cursor-pointer"><Bold class="size-4" /></button>
          <button type="button" onclick={() => execFormat('italic')} title="Italic" class="p-1.5 rounded-lg hover:bg-[var(--g-ghost-hover)] text-fg-2 hover:text-fg cursor-pointer"><Italic class="size-4" /></button>
          <button type="button" onclick={() => execFormat('underline')} title="Underline" class="p-1.5 rounded-lg hover:bg-[var(--g-ghost-hover)] text-fg-2 hover:text-fg cursor-pointer"><Underline class="size-4" /></button>
          <button type="button" onclick={() => execFormat('insertUnorderedList')} title="Bullet list" class="p-1.5 rounded-lg hover:bg-[var(--g-ghost-hover)] text-fg-2 hover:text-fg cursor-pointer"><List class="size-4" /></button>
          <button type="button" onclick={insertLink} title="Insert link" class="p-1.5 rounded-lg hover:bg-[var(--g-ghost-hover)] text-fg-2 hover:text-fg cursor-pointer"><Link2 class="size-4" /></button>
          <button type="button" onclick={() => execFormat('formatBlock', 'PRE')} title="Code block" class="p-1.5 rounded-lg hover:bg-[var(--g-ghost-hover)] text-fg-2 hover:text-fg cursor-pointer"><Code class="size-4" /></button>
          <div class="relative ml-1">
            <button
              type="button"
              onclick={() => (showSnippetsMenu = !showSnippetsMenu)}
              title="Insert Slash Template (/intro, /followup, /call)"
              class="inline-flex h-7 items-center gap-1 rounded-full border border-line-2 bg-bg/60 px-2.5 text-[11px] font-medium text-fg-2 hover:text-fg cursor-pointer"
            >
              <FileText class="size-3" />
              <span>Templates</span>
            </button>
            {#if showSnippetsMenu}
              <div class="glass absolute left-0 top-8 z-30 w-60 rounded-2xl border border-line-2 bg-bg/95 p-1.5 shadow-xl space-y-0.5">
                <p class="px-2.5 py-1 text-[10px] font-semibold uppercase tracking-wider text-fg-3">Slash Templates (or type /key + Tab)</p>
                {#each store.snippets as sn (sn.id)}
                  <button
                    type="button"
                    onclick={() => insertSnippet(sn)}
                    class="w-full text-left rounded-xl px-2.5 py-1.5 hover:bg-[var(--g-ghost-hover)] cursor-pointer"
                  >
                    <div class="flex items-center justify-between gap-2">
                      <span class="text-[12px] font-semibold text-fg">{sn.title}</span>
                      <span class="font-mono text-[10.5px] text-fg-3">/{sn.shortcut}</span>
                    </div>
                  </button>
                {/each}
              </div>
            {/if}
          </div>
          <span class="ml-auto text-[11px] text-fg-3">Type /shortcut + Tab</span>
        </div>

        <!-- Editable Rich Canvas -->
        <div
          bind:this={editorEl}
          contenteditable="true"
          role="textbox"
          tabindex="0"
          aria-label="Message body"
          aria-multiline="true"
          oninput={syncEditor}
          onpaste={handlePaste}
          onkeydown={(e) => {
            if (e.key === 'Tab' && tryExpandSlashShortcut()) {
              e.preventDefault();
              return;
            }
            if ((e.ctrlKey || e.metaKey) && e.key === 'Enter') {
              e.preventDefault();
              handleSend();
            }
          }}
          class="min-h-[210px] max-h-[300px] overflow-y-auto p-3.5 rounded-xl bg-bg/70 border border-line-2 focus:border-[var(--g-ghost-border)] text-[14px] text-fg leading-relaxed focus:outline-none"
        ></div>

        {#if store.compose.attachments.length > 0}
          <div class="flex flex-wrap gap-2">
            {#each store.compose.attachments as att, i (att.filename + i)}
              <span class="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-full bg-bg/70 border border-line-2 text-xs text-fg">
                <Paperclip class="size-3.5 text-fg-2" />
                <span class="max-w-[160px] truncate">{att.filename}</span>
                <span class="text-fg-3 font-mono">({formatBytes(att.sizeBytes)})</span>
                <button
                  type="button"
                  onclick={() => (store.compose.attachments = store.compose.attachments.filter((_, idx) => idx !== i))}
                  class="text-fg-3 hover:text-hot cursor-pointer"
                >
                  <X class="size-3.5" />
                </button>
              </span>
            {/each}
          </div>
        {/if}
      </div>

      <div class="px-5 py-3.5 border-t border-line flex items-center justify-between">
        <div class="flex items-center gap-2">
          <button
            type="button"
            onclick={handleSaveDraft}
            class="inline-flex h-9 items-center gap-1.5 rounded-full border border-line-2 bg-bg/60 px-3.5 text-xs font-medium text-fg hover:border-[var(--g-ghost-border)] cursor-pointer transition-colors"
          >
            <Save class="size-3.5" />
            <span>Save draft</span>
          </button>
          <input bind:this={fileInput} type="file" multiple onchange={handleFiles} class="hidden" />
          <button
            type="button"
            onclick={() => fileInput?.click()}
            class="inline-flex h-9 items-center gap-1.5 rounded-full border border-line-2 bg-bg/60 px-3.5 text-xs font-medium text-fg-2 hover:text-fg hover:border-[var(--g-ghost-border)] cursor-pointer transition-colors"
          >
            <Paperclip class="size-3.5" />
            <span>Attach</span>
          </button>

          <button
            type="button"
            onclick={() => (followUpDays = followUpDays === 0 ? 2 : followUpDays === 2 ? 3 : followUpDays === 3 ? 7 : 0)}
            title="Auto-remind if no reply"
            class="inline-flex h-9 items-center gap-1.5 rounded-full border px-3 text-xs font-medium cursor-pointer transition-colors {followUpDays > 0
              ? 'border-[#CFA867]/60 bg-[#CFA867]/15 text-[#b07a00] dark:text-[#CFA867]'
              : 'border-line-2 bg-bg/60 text-fg-2 hover:text-fg'}"
          >
            <BellRing class="size-3.5" />
            <span>{followUpDays > 0 ? `Remind ${followUpDays}d` : 'Follow-up'}</span>
          </button>
        </div>

        <div class="flex items-center gap-2 relative">
          <button
            type="button"
            onclick={() => (showScheduleMenu = !showScheduleMenu)}
            class="inline-flex h-9 items-center gap-1.5 rounded-full border border-line-2 bg-bg/60 px-3.5 text-xs font-medium text-fg-2 hover:text-fg hover:border-[var(--g-ghost-border)] cursor-pointer transition-colors"
          >
            <Clock class="size-3.5" />
            <span>Send Later</span>
          </button>

          {#if showScheduleMenu}
            <div class="glass absolute right-0 bottom-11 z-30 w-64 rounded-2xl border border-line-2 bg-bg/95 p-2 shadow-xl space-y-1">
              <p class="px-2 py-1 text-[10.5px] font-semibold uppercase tracking-wider text-fg-3">Schedule Send</p>
              <button
                type="button"
                onclick={() => handleSchedule(Date.now() + 2 * 3_600_000)}
                class="w-full text-left rounded-xl px-2.5 py-1.5 text-[12px] text-fg hover:bg-[var(--g-ghost-hover)] cursor-pointer"
              >
                In 2 hours
              </button>
              <button
                type="button"
                onclick={() => handleSchedule(nextMorningMs(1, 9))}
                class="w-full text-left rounded-xl px-2.5 py-1.5 text-[12px] text-fg hover:bg-[var(--g-ghost-hover)] cursor-pointer"
              >
                Tomorrow 9:00 AM
              </button>
              <button
                type="button"
                onclick={() => handleSchedule(nextMondayMorningMs())}
                class="w-full text-left rounded-xl px-2.5 py-1.5 text-[12px] text-fg hover:bg-[var(--g-ghost-hover)] cursor-pointer"
              >
                Monday 9:00 AM
              </button>
              <div class="pt-1 border-t border-line flex items-center gap-1.5">
                <input
                  type="datetime-local"
                  bind:value={customScheduleStr}
                  class="flex-1 h-8 rounded-lg border border-line-2 bg-bg px-2 text-[11px] text-fg"
                />
                <button
                  type="button"
                  onclick={() => {
                    const ms = new Date(customScheduleStr).getTime();
                    if (Number.isFinite(ms) && ms > Date.now()) void handleSchedule(ms);
                    else store.showToast('Pick a future date and time');
                  }}
                  class="h-8 px-2.5 rounded-lg bg-fg text-bg text-[11px] font-semibold cursor-pointer"
                >
                  Set
                </button>
              </div>
            </div>
          {/if}

          <button
            type="button"
            onclick={handleSend}
            class="btn-ink inline-flex h-9 items-center gap-1.5 rounded-full px-5 text-xs font-semibold cursor-pointer"
          >
            <Send class="size-3.5" />
            <span>Send</span>
          </button>
        </div>
      </div>
    </div>
  </div>
{/if}
