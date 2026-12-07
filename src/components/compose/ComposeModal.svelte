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
  <div class="fixed inset-0 z-50 bg-black/55 flex items-center justify-center p-4">
    <div
      class="w-full max-w-2xl rounded-xl bg-[var(--um-bg-sidebar)] border border-[var(--um-border-strong)] flex flex-col overflow-hidden"
      style="box-shadow: var(--um-shadow-popover);"
    >
      <!-- Header -->
      <div class="px-4 py-3 bg-[var(--um-bg-elevated)] border-b border-[var(--um-border-subtle)] flex items-center justify-between">
        <span class="text-xs font-semibold text-[var(--um-text-primary)]">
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
          class="text-[var(--um-text-secondary)] hover:text-[var(--um-text-primary)] cursor-pointer"
        >
          <X class="w-4 h-4" />
        </button>
      </div>

      <!-- Contact autocomplete datalist -->
      <datalist id="um-contact-suggestions">
        {#each mailStore.contacts as c (c.email)}
          <option value={c.email}>{c.displayName ? `${c.displayName} <${c.email}>` : c.email}</option>
        {/each}
      </datalist>

      <!-- Fields -->
      <div class="p-4 space-y-2.5 text-xs">
        <div class="flex items-center gap-3 pb-2 border-b border-[var(--um-border-subtle)]">
          <label for="compose-from" class="w-14 text-[var(--um-text-muted)] shrink-0">From</label>
          <select
            id="compose-from"
            bind:value={mailStore.compose.fromAccountId}
            class="flex-1 bg-[var(--um-bg-elevated)] border border-[var(--um-border-strong)] rounded px-2.5 py-1.5 text-[var(--um-text-primary)] focus:outline-none focus:border-[var(--um-accent)]"
          >
            {#each mailStore.accounts as acc (acc.id)}
              <option value={acc.id}>{acc.customLabel} &lt;{acc.email}&gt;</option>
            {/each}
          </select>
        </div>

        {#if isAccountMismatch}
          <div class="p-2.5 rounded-md bg-[var(--um-bg-banner-warn)] border border-[var(--um-border-warn)] text-[var(--um-text-warn)] flex items-center gap-2 text-[11px]">
            <AlertTriangle class="w-4 h-4 shrink-0" />
            <span>
              Warning: You changed the sender account away from the email's originating Gmail account.
            </span>
          </div>
        {/if}

        <div class="flex items-center gap-3 pb-2 border-b border-[var(--um-border-subtle)]">
          <label for="compose-to" class="w-14 text-[var(--um-text-muted)] shrink-0">To</label>
          <input
            id="compose-to"
            type="text"
            list="um-contact-suggestions"
            bind:value={mailStore.compose.to}
            placeholder="recipient@example.com"
            class="flex-1 bg-transparent text-[var(--um-text-primary)] placeholder-[var(--um-text-muted)] focus:outline-none"
          />
          <button
            type="button"
            onclick={() => (showCcBcc = !showCcBcc)}
            class="text-[11px] text-[var(--um-text-muted)] hover:text-[var(--um-text-primary)] cursor-pointer"
          >
            CC/BCC
          </button>
        </div>

        {#if showCcBcc || mailStore.compose.cc}
          <div class="flex items-center gap-3 pb-2 border-b border-[var(--um-border-subtle)]">
            <label for="compose-cc" class="w-14 text-[var(--um-text-muted)] shrink-0">CC</label>
            <input
              id="compose-cc"
              type="text"
              list="um-contact-suggestions"
              bind:value={mailStore.compose.cc}
              placeholder="cc@example.com"
              class="flex-1 bg-transparent text-[var(--um-text-primary)] placeholder-[var(--um-text-muted)] focus:outline-none"
            />
          </div>
          <div class="flex items-center gap-3 pb-2 border-b border-[var(--um-border-subtle)]">
            <label for="compose-bcc" class="w-14 text-[var(--um-text-muted)] shrink-0">BCC</label>
            <input
              id="compose-bcc"
              type="text"
              list="um-contact-suggestions"
              bind:value={mailStore.compose.bcc}
              placeholder="bcc@example.com"
              class="flex-1 bg-transparent text-[var(--um-text-primary)] placeholder-[var(--um-text-muted)] focus:outline-none"
            />
          </div>
        {/if}

        <div class="flex items-center gap-3 pb-2 border-b border-[var(--um-border-subtle)]">
          <label for="compose-subject" class="w-14 text-[var(--um-text-muted)] shrink-0">Subject</label>
          <input
            id="compose-subject"
            type="text"
            bind:value={mailStore.compose.subject}
            placeholder="Subject"
            class="flex-1 bg-transparent text-[var(--um-text-primary)] placeholder-[var(--um-text-muted)] focus:outline-none font-medium"
          />
        </div>

        <textarea
          bind:value={mailStore.compose.body}
          rows="10"
          placeholder="Write your message..."
          class="w-full bg-transparent text-[var(--um-text-body)] placeholder-[var(--um-text-muted)] focus:outline-none resize-none leading-relaxed pt-1"
        ></textarea>

        {#if mailStore.compose.attachments.length > 0}
          <div class="flex flex-wrap gap-1.5 pt-1">
            {#each mailStore.compose.attachments as att, i (att.filename + i)}
              <span class="inline-flex items-center gap-1.5 px-2 py-1 rounded bg-[var(--um-bg-elevated)] border border-[var(--um-border-subtle)] text-[11px]">
                <Paperclip class="w-3 h-3 text-[var(--um-text-muted)]" />
                <span class="max-w-[160px] truncate">{att.filename}</span>
                <span class="text-[var(--um-text-muted)]">({formatFileSize(att.sizeBytes)})</span>
                <button
                  type="button"
                  onclick={() => removeAttachment(i)}
                  class="text-[var(--um-text-muted)] hover:text-[#ef4444] cursor-pointer"
                >
                  <X class="w-3 h-3" />
                </button>
              </span>
            {/each}
          </div>
        {/if}
      </div>

      <!-- Footer -->
      <div class="px-4 py-3 bg-[var(--um-bg-elevated)] border-t border-[var(--um-border-subtle)] flex items-center justify-between">
        <div class="flex items-center gap-2">
          <button
            type="button"
            onclick={() => mailStore.saveDraftLocally()}
            class="flex items-center gap-1.5 px-3 h-8 rounded-md bg-[var(--um-bg-sidebar)] hover:bg-[var(--um-bg-hover)] border border-[var(--um-border-strong)] text-xs font-medium text-[var(--um-text-body)] cursor-pointer"
          >
            <Save class="w-3.5 h-3.5" />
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
            class="flex items-center gap-1.5 px-2.5 h-8 rounded-md bg-[var(--um-bg-sidebar)] hover:bg-[var(--um-bg-hover)] border border-[var(--um-border-strong)] text-xs text-[var(--um-text-secondary)] hover:text-[var(--um-text-primary)] cursor-pointer"
          >
            <Paperclip class="w-3.5 h-3.5" />
            <span>Attach</span>
          </button>
        </div>

        <button
          type="button"
          disabled={sending}
          onclick={handleSend}
          class="flex items-center gap-1.5 px-4 h-8 rounded-md bg-[var(--um-accent)] hover:bg-[var(--um-accent-hover)] disabled:opacity-50 text-xs font-semibold text-white cursor-pointer"
        >
          <Send class="w-3.5 h-3.5" />
          <span>{sending ? 'Sending...' : 'Send via Gmail API'}</span>
        </button>
      </div>
    </div>
  </div>
{/if}
