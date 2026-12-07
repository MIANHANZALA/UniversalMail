<script lang="ts">
  import { mailStore } from '$lib/stores/mailStore.svelte';
  import { formatFileSize } from '$lib/utils/format';
  import { AlertTriangle, Paperclip, Save, Send, X } from 'lucide-svelte';

  let showCcBcc = $state(false);
  let sending = $state(false);
  let fileInput: HTMLInputElement | undefined = $state();

  const isAccountMismatch = $derived(
    mailStore.compose.originatingAccountId !== null &&
      mailStore.compose.fromAccountId !== mailStore.compose.originatingAccountId
  );

  async function handleSend() {
    sending = true;
    await mailStore.sendComposeEmail();
    sending = false;
  }

  async function handleFileSelect(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    if (!input.files) return;

    for (const file of Array.from(input.files)) {
      if (file.size > 25 * 1024 * 1024) {
        mailStore.showToast(`${file.name} exceeds Gmail's 25 MB attachment limit`);
        continue;
      }
      const buffer = await file.arrayBuffer();
      const bytes = new Uint8Array(buffer);
      let binary = '';
      for (let i = 0; i < bytes.length; i++) {
        binary += String.fromCharCode(bytes[i]);
      }
      mailStore.compose.attachments.push({
        filename: file.name,
        mimeType: file.type || 'application/octet-stream',
        sizeBytes: file.size,
        dataBase64: btoa(binary)
      });
    }
    input.value = '';
  }

  function removeAttachment(idx: number) {
    mailStore.compose.attachments.splice(idx, 1);
  }
</script>

{#if mailStore.compose.isOpen}
  <div class="fixed inset-0 z-50 flex items-center justify-center p-4">
    <div
      class="absolute inset-0 animate-fade-in bg-[rgb(10_10_12/0.28)] dark:bg-black/60 backdrop-blur-sm"
      onclick={() => mailStore.closeCompose()}
      aria-hidden="true"
    ></div>

    <div
      role="dialog"
      aria-modal="true"
      class="glass relative w-full max-w-2xl rounded-[24px] flex flex-col overflow-hidden animate-dialog-in [--g-glass:var(--g-glass-strong)]"
    >
      <!-- Header -->
      <div class="px-5 py-4 border-b border-line flex items-center justify-between">
        <span class="font-display text-base font-bold tracking-tight text-fg">
          {#if mailStore.compose.mode === 'reply'}
            Reply
          {:else if mailStore.compose.mode === 'reply_all'}
            Reply All
          {:else if mailStore.compose.mode === 'forward'}
            Forward Message
          {:else}
            New Message
          {/if}
        </span>
        <button
          type="button"
          onclick={() => mailStore.closeCompose()}
          aria-label="Close compose"
          class="size-8 rounded-full flex items-center justify-center text-fg-2 hover:text-fg hover:bg-[var(--g-ghost-hover)] transition-colors cursor-pointer"
        >
          <X class="size-4" />
        </button>
      </div>

      <!-- Contact autocomplete datalist -->
      <datalist id="um-contact-suggestions">
        {#each mailStore.contacts as c (c.email)}
          <option value={c.email}>{c.displayName ? `${c.displayName} <${c.email}>` : c.email}</option>
        {/each}
      </datalist>

      <!-- Fields -->
      <div class="p-5 space-y-3 text-xs">
        <div class="flex items-center gap-3 pb-2.5 border-b border-line">
          <label for="compose-from" class="w-14 text-fg-3 font-medium shrink-0">From</label>
          <select
            id="compose-from"
            bind:value={mailStore.compose.fromAccountId}
            class="flex-1 bg-bg/70 border border-line-2 rounded-xl px-3 py-1.5 text-fg focus:outline-none focus:border-[var(--g-chip-border)]"
          >
            {#each mailStore.accounts as acc (acc.id)}
              <option value={acc.id}>{acc.customLabel} &lt;{acc.email}&gt;</option>
            {/each}
          </select>
        </div>

        {#if isAccountMismatch}
          <div class="p-3 rounded-xl bg-[var(--um-bg-banner-warn)] border border-[var(--um-border-warn)] text-[var(--um-text-warn)] flex items-center gap-2 text-[11px]">
            <AlertTriangle class="size-4 shrink-0" />
            <span>
              Warning: You changed the sender account away from the email's originating Gmail account.
            </span>
          </div>
        {/if}

        <div class="flex items-center gap-3 pb-2.5 border-b border-line">
          <label for="compose-to" class="w-14 text-fg-3 font-medium shrink-0">To</label>
          <input
            id="compose-to"
            type="text"
            list="um-contact-suggestions"
            bind:value={mailStore.compose.to}
            placeholder="recipient@example.com"
            class="flex-1 bg-transparent text-fg placeholder:text-fg-3 focus:outline-none"
          />
          <button
            type="button"
            onclick={() => (showCcBcc = !showCcBcc)}
            class="text-[11px] font-medium text-fg-3 hover:text-fg cursor-pointer"
          >
            CC/BCC
          </button>
        </div>

        {#if showCcBcc || mailStore.compose.cc}
          <div class="flex items-center gap-3 pb-2.5 border-b border-line">
            <label for="compose-cc" class="w-14 text-fg-3 font-medium shrink-0">CC</label>
            <input
              id="compose-cc"
              type="text"
              list="um-contact-suggestions"
              bind:value={mailStore.compose.cc}
              placeholder="cc@example.com"
              class="flex-1 bg-transparent text-fg placeholder:text-fg-3 focus:outline-none"
            />
          </div>
          <div class="flex items-center gap-3 pb-2.5 border-b border-line">
            <label for="compose-bcc" class="w-14 text-fg-3 font-medium shrink-0">BCC</label>
            <input
              id="compose-bcc"
              type="text"
              list="um-contact-suggestions"
              bind:value={mailStore.compose.bcc}
              placeholder="bcc@example.com"
              class="flex-1 bg-transparent text-fg placeholder:text-fg-3 focus:outline-none"
            />
          </div>
        {/if}

        <div class="flex items-center gap-3 pb-2.5 border-b border-line">
          <label for="compose-subject" class="w-14 text-fg-3 font-medium shrink-0">Subject</label>
          <input
            id="compose-subject"
            type="text"
            bind:value={mailStore.compose.subject}
            placeholder="Subject"
            class="flex-1 bg-transparent text-fg placeholder:text-fg-3 focus:outline-none font-semibold"
          />
        </div>

        <textarea
          bind:value={mailStore.compose.body}
          rows="10"
          placeholder="Write your message..."
          class="w-full bg-transparent text-fg-2 placeholder:text-fg-3 focus:outline-none resize-none leading-relaxed pt-1"
        ></textarea>

        {#if mailStore.compose.attachments.length > 0}
          <div class="flex flex-wrap gap-1.5 pt-1">
            {#each mailStore.compose.attachments as att, i (att.filename + i)}
              <span class="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-full bg-bg/70 border border-line-2 text-[11px]">
                <Paperclip class="size-3 text-fg-3" />
                <span class="max-w-[160px] truncate text-fg">{att.filename}</span>
                <span class="font-mono text-fg-3">({formatFileSize(att.sizeBytes)})</span>
                <button
                  type="button"
                  onclick={() => removeAttachment(i)}
                  class="text-fg-3 hover:text-hot cursor-pointer"
                >
                  <X class="size-3" />
                </button>
              </span>
            {/each}
          </div>
        {/if}
      </div>

      <!-- Footer -->
      <div class="px-5 py-3.5 border-t border-line bg-bg/40 flex items-center justify-between">
        <div class="flex items-center gap-2">
          <button
            type="button"
            onclick={() => mailStore.saveDraftLocally()}
            class="flex items-center gap-1.5 px-3.5 h-8.5 rounded-full bg-bg/70 hover:bg-bg border border-line-2 text-xs font-medium text-fg-2 hover:text-fg transition-colors cursor-pointer"
          >
            <Save class="size-3.5" />
            <span>Save Draft</span>
          </button>

          <input
            bind:this={fileInput}
            type="file"
            multiple
            onchange={handleFileSelect}
            class="hidden"
          />
          <button
            type="button"
            onclick={() => fileInput?.click()}
            title="Attach files"
            class="flex items-center gap-1.5 px-3.5 h-8.5 rounded-full bg-bg/70 hover:bg-bg border border-line-2 text-xs font-medium text-fg-2 hover:text-fg transition-colors cursor-pointer"
          >
            <Paperclip class="size-3.5" />
            <span>Attach</span>
          </button>
        </div>

        <button
          type="button"
          data-magnetic
          disabled={sending}
          onclick={handleSend}
          class="btn-ink flex items-center gap-1.5 px-5 h-9 rounded-full disabled:opacity-50 text-xs font-semibold transition-[transform,translate,box-shadow,background] duration-300 ease-brand hover:-translate-y-px active:scale-[0.97] cursor-pointer"
        >
          <Send class="size-3.5" />
          <span>{sending ? 'Sending...' : 'Send via Gmail API'}</span>
        </button>
      </div>
    </div>
  </div>
{/if}
