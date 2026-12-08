<script>
  import { store } from '$lib/store.svelte.js';
  import { api } from '$lib/api.js';
  import { applyMotion, motionOn } from '$lib/theme.js';
  import GlassSelect from './ui/GlassSelect.svelte';
  import ModeSwitch from './ui/ModeSwitch.svelte';
  import ProviderIcon from './ui/ProviderIcon.svelte';
  import { Download, Lock, Plus, ShieldCheck, Trash2, X } from 'lucide-svelte';

  let newPin = $state('');
  let signature = $state(store.settings.signature || '');
  let animationsEnabled = $state(motionOn());
  let snipShortcut = $state('');
  let snipTitle = $state('');
  let snipBody = $state('');
  let backupPath = $state('');
  let backingUp = $state(false);
  let newLabelName = $state('');
  let newLabelColor = $state('#CFA867');
  let ruleField = $state('from');
  let ruleValue = $state('');
  let ruleCategory = $state('payments');
  let ruleLabelId = $state('');
  let ruleArchive = $state(false);
  let ruleMarkRead = $state(false);

  $effect(() => {
    if (store.showSettingsModal) {
      signature = store.settings.signature || '';
      newPin = '';
      animationsEnabled = motionOn();
    }
  });

  const syncOptions = [
    { value: 'fast', label: 'Fast (15s active)' },
    { value: 'balanced', label: 'Balanced (45s)' },
    { value: 'battery', label: 'Battery Saver (2m)' }
  ];

  const undoOptions = [
    { value: 0, label: 'Instant (0s)' },
    { value: 5, label: '5 seconds' },
    { value: 10, label: '10 seconds' }
  ];

  function toggleAnimations() {
    animationsEnabled = !animationsEnabled;
    applyMotion(animationsEnabled);
  }

  async function saveAll() {
    const payload = {
      syncProfile: store.settings.syncProfile,
      undoSendSecs: Number(store.settings.undoSendSecs),
      compactDensity: Boolean(store.settings.compactDensity),
      blockRemoteImages: Boolean(store.settings.blockRemoteImages),
      signature
    };
    if (newPin.trim()) payload.newPin = newPin.trim();
    const res = await api.saveSettings(payload);
    store.settings = res.settings;
    store.hasPin = Boolean(res.settings.hasPin);
    store.showSettingsModal = false;
    store.showToast('Settings saved');
  }

  async function removePin() {
    const res = await api.saveSettings({ newPin: '' });
    store.settings = res.settings;
    store.hasPin = false;
    store.showToast('Startup PIN disabled');
  }

  async function removeAccount(id, email) {
    await api.deleteAccount(id);
    await store.refreshWorkspace(false);
    store.showToast(`Removed ${email}`);
  }

  async function addSnippet() {
    if (!snipShortcut.trim() || !snipBody.trim()) return;
    try {
      await api.upsertSnippet(snipShortcut, snipTitle || snipShortcut, snipBody);
      snipShortcut = '';
      snipTitle = '';
      snipBody = '';
      await store.loadProductivityData();
      store.showToast('Template saved');
    } catch (e) {
      store.showToast(e.message || 'Could not save template');
    }
  }

  async function removeSnippet(id) {
    await api.deleteSnippet(id);
    await store.loadProductivityData();
  }

  async function handleExportBackup() {
    backingUp = true;
    try {
      const res = await store.exportVaultBackup();
      backupPath = res.path || '';
    } catch (e) {
      store.showToast(e.message || 'Backup failed');
    } finally {
      backingUp = false;
    }
  }

  async function addLabel() {
    if (!newLabelName.trim()) return;
    await api.createLabel(newLabelName.trim(), newLabelColor);
    newLabelName = '';
    await store.loadProductivityData();
    store.showToast('Label created');
  }

  async function addRule() {
    if (!ruleValue.trim()) return;
    await api.createRule({
      name: `${ruleField}: ${ruleValue.trim()}`,
      matchField: ruleField,
      matchValue: ruleValue.trim(),
      actionCategory: ruleCategory,
      actionLabelId: ruleLabelId,
      actionArchive: ruleArchive,
      actionMarkRead: ruleMarkRead
    });
    ruleValue = '';
    await store.loadProductivityData();
    await store.fetchMessages(0, false);
    store.showToast('Filter rule created and applied');
  }

  async function runAllRules() {
    const res = await api.runRulesNow();
    await store.fetchMessages(0, false);
    await store.loadProductivityData();
    store.showToast(`Applied rules to ${res.affected || 0} matches`);
  }
</script>

{#if store.showSettingsModal}
  <div class="fixed inset-0 z-50 flex items-center justify-center p-3 sm:p-4">
    <div
      class="animate-fade-in absolute inset-0 bg-[rgb(10_10_12/0.28)] dark:bg-black/60 backdrop-blur-sm"
      onclick={() => (store.showSettingsModal = false)}
      role="presentation"
    ></div>

    <div
      role="dialog"
      aria-modal="true"
      aria-label="Settings and accounts"
      class="glass animate-dialog-in relative w-full max-w-2xl rounded-[24px] overflow-hidden [--g-glass:var(--g-glass-strong)]"
    >
      <div class="px-5 py-3.5 border-b border-line flex items-center justify-between">
        <div class="flex items-center gap-2">
          <ShieldCheck class="size-4 text-fg" />
          <span class="font-display text-sm font-bold text-fg">Settings and accounts</span>
        </div>
        <button
          type="button"
          onclick={() => (store.showSettingsModal = false)}
          aria-label="Close settings"
          class="size-7 rounded-full flex items-center justify-center text-fg-3 hover:text-fg hover:bg-[var(--g-ghost-hover)] cursor-pointer transition-colors"
        >
          <X class="size-4" />
        </button>
      </div>

      <div class="p-5 space-y-5 text-[13px] max-h-[78vh] overflow-y-auto">
        <section class="space-y-2.5">
          <div class="text-xs font-semibold text-fg-2">Connected mailboxes ({store.accounts.length})</div>
          {#if store.accounts.length === 0}
            <div class="p-3.5 rounded-xl bg-bg/50 border border-line text-fg-3">No accounts connected yet.</div>
          {:else}
            <div class="space-y-2">
              {#each store.accounts as acc (acc.id)}
                <div class="card rounded-2xl p-3.5 flex items-center justify-between gap-3">
                  <div class="flex items-center gap-3 min-w-0">
                    <ProviderIcon provider={acc.provider} size={18} />
                    <div class="min-w-0">
                      <div class="font-semibold text-fg truncate">
                        {acc.customLabel}
                        {#if acc.isDemo}
                          <span class="ml-1.5 px-2 py-0.5 rounded-full bg-[var(--g-chip-on)] border border-line-2 text-[10px] font-semibold text-fg-2">Demo</span>
                        {/if}
                      </div>
                      <div class="text-xs text-fg-3 truncate">{acc.email} · {acc.imapHost}</div>
                    </div>
                  </div>
                  <button
                    type="button"
                    onclick={() => removeAccount(acc.id, acc.email)}
                    class="inline-flex h-8 items-center gap-1.5 rounded-full border border-hot/30 bg-hot/10 px-3 text-xs font-medium text-hot hover:bg-hot/20 cursor-pointer transition-colors"
                  >
                    <Trash2 class="size-3.5" />
                    <span>Remove</span>
                  </button>
                </div>
              {/each}
            </div>
          {/if}
        </section>

        <section class="flex flex-wrap items-center justify-between gap-3 rounded-2xl border border-line bg-bg/50 px-4 py-3">
          <div>
            <div class="font-medium text-fg">Appearance</div>
            <div class="text-xs text-fg-3">Switch between System, Light, and Dark Graphite modes</div>
          </div>
          <ModeSwitch compact={false} />
        </section>

        <section class="grid grid-cols-1 sm:grid-cols-2 gap-3">
          <div>
            <span class="block text-xs font-medium text-fg-2 mb-1.5">Sync speed</span>
            <GlassSelect ariaLabel="Sync speed" bind:value={store.settings.syncProfile} options={syncOptions} />
          </div>
          <div>
            <span class="block text-xs font-medium text-fg-2 mb-1.5">Undo send delay</span>
            <GlassSelect ariaLabel="Undo send delay" bind:value={store.settings.undoSendSecs} options={undoOptions} />
          </div>
        </section>

        <section>
          <label for="set-sig" class="block text-xs font-medium text-fg-2 mb-1.5">Default email signature</label>
          <textarea
            id="set-sig"
            rows="2"
            bind:value={signature}
            placeholder="Best regards,&#10;UniversalMail Contributors"
            class="w-full rounded-xl bg-bg/70 border border-line-2 p-3 text-[13px] text-fg placeholder:text-fg-3 focus:outline-none focus:border-[var(--g-ghost-border)]"
          ></textarea>
        </section>

        <section class="rounded-2xl bg-bg/50 border border-line divide-y divide-line">
          <div class="flex items-center justify-between px-4 py-3">
            <div>
              <div class="font-medium text-fg">Animations</div>
              <div class="text-xs text-fg-3">Glass pointer light, reveals, and transitions</div>
            </div>
            <button
              type="button"
              role="switch"
              aria-checked={animationsEnabled}
              aria-label="Animations"
              onclick={toggleAnimations}
              class="lm-switch"
            ></button>
          </div>

          <div class="flex items-center justify-between px-4 py-3">
            <div>
              <div class="font-medium text-fg">Compact list density</div>
              <div class="text-xs text-fg-3">Fit more conversations in the inbox stream</div>
            </div>
            <button
              type="button"
              role="switch"
              aria-checked={store.settings.compactDensity}
              aria-label="Compact list density"
              onclick={() => (store.settings.compactDensity = !store.settings.compactDensity)}
              class="lm-switch"
            ></button>
          </div>

          <div class="flex items-center justify-between px-4 py-3">
            <div>
              <div class="font-medium text-fg">Block remote tracking images</div>
              <div class="text-xs text-fg-3">Hide external images until you choose to load them</div>
            </div>
            <button
              type="button"
              role="switch"
              aria-checked={store.settings.blockRemoteImages}
              aria-label="Block remote tracking images"
              onclick={() => (store.settings.blockRemoteImages = !store.settings.blockRemoteImages)}
              class="lm-switch"
            ></button>
          </div>

          <div class="flex flex-wrap items-center justify-between gap-2 px-4 py-3">
            <div class="flex items-center gap-2">
              <Lock class="size-4 text-fg-2" />
              <span class="font-medium text-fg">{store.hasPin ? 'Startup PIN active' : 'Startup PIN lock'}</span>
            </div>
            <div class="flex items-center gap-2">
              <input
                type="password"
                bind:value={newPin}
                placeholder={store.hasPin ? 'New PIN...' : 'Set PIN...'}
                class="w-28 h-8 px-3 rounded-full bg-bg/70 border border-line-2 text-xs text-fg focus:outline-none"
              />
              {#if store.hasPin}
                <button
                  type="button"
                  onclick={removePin}
                  class="h-8 px-3 rounded-full border border-hot/30 text-xs font-medium text-hot hover:bg-hot/10 cursor-pointer"
                >
                  Disable
                </button>
              {/if}
            </div>
          </div>
        </section>

        <!-- Slash Templates (/snippets) -->
        <section class="space-y-3 pt-4 border-t border-line">
          <div class="flex items-center justify-between gap-3">
            <div>
              <h3 class="text-xs font-semibold uppercase tracking-wider text-fg-3">UI Zoom & Readability</h3>
              <p class="text-xs text-fg-3 mt-0.5">Also use Ctrl+ / Ctrl- / Ctrl+0 anywhere.</p>
            </div>
            <div class="flex items-center gap-1.5">
              <button type="button" onclick={() => store.zoomOut()} class="h-8 w-8 rounded-full border border-line-2 bg-bg/70 text-xs font-bold text-fg cursor-pointer">-</button>
              <button type="button" onclick={() => store.resetZoom()} class="h-8 px-3 rounded-full border border-line-2 bg-bg/70 font-mono text-xs text-fg cursor-pointer">{store.uiZoom}%</button>
              <button type="button" onclick={() => store.zoomIn()} class="h-8 w-8 rounded-full border border-line-2 bg-bg/70 text-xs font-bold text-fg cursor-pointer">+</button>
            </div>
          </div>
        </section>

        <!-- Custom Labels -->
        <section class="space-y-2.5 pt-4 border-t border-line">
          <h3 class="text-xs font-semibold uppercase tracking-wider text-fg-3">Custom Labels</h3>
          <div class="flex flex-wrap gap-1.5">
            {#each store.labels as lbl (lbl.id)}
              <span class="inline-flex items-center gap-1.5 rounded-full border border-line-2 bg-bg/70 px-2.5 py-1 text-xs text-fg">
                <span class="size-2.5 rounded-sm" style={`background:${lbl.color}`}></span>
                <span>{lbl.name}</span>
                <button
                  type="button"
                  onclick={async () => {
                    await api.deleteLabel(lbl.id);
                    await store.loadProductivityData();
                  }}
                  class="text-fg-3 hover:text-hot cursor-pointer"
                >
                  <X class="size-3" />
                </button>
              </span>
            {/each}
          </div>
          <div class="flex items-center gap-2">
            <input type="color" bind:value={newLabelColor} class="h-8 w-10 rounded-lg border border-line-2 bg-bg cursor-pointer" />
            <input type="text" bind:value={newLabelName} placeholder="New label (e.g. Prop Firms, Taxes)" class="flex-1 h-8 rounded-xl border border-line-2 bg-bg/70 px-3 text-xs text-fg" />
            <button type="button" onclick={addLabel} class="inline-flex h-8 items-center gap-1 rounded-full border border-line-2 bg-bg/70 px-3 text-xs font-medium text-fg cursor-pointer">
              <Plus class="size-3.5" />
              <span>Add</span>
            </button>
          </div>
        </section>

        <!-- Auto-Filter Rules -->
        <section class="space-y-2.5 pt-4 border-t border-line">
          <div class="flex items-center justify-between">
            <h3 class="text-xs font-semibold uppercase tracking-wider text-fg-3">Auto-Filter Rules</h3>
            {#if store.rules.length > 0}
              <button type="button" onclick={runAllRules} class="text-xs font-medium text-fg-2 hover:text-fg cursor-pointer">Run Rules Now</button>
            {/if}
          </div>
          {#each store.rules as rl (rl.id)}
            <div class="flex items-center justify-between gap-2 rounded-xl border border-line-2 bg-bg/60 px-3 py-2 text-xs">
              <div class="min-w-0">
                <span class="font-semibold text-fg">{rl.matchField} contains "{rl.matchValue}"</span>
                <span class="text-fg-3 ml-2">
                  {rl.actionCategory ? `-> ${rl.actionCategory}` : ''}
                  {rl.actionArchive ? ' · Archive' : ''}
                  {rl.actionMarkRead ? ' · Read' : ''}
                </span>
              </div>
              <button
                type="button"
                onclick={async () => {
                  await api.deleteRule(rl.id);
                  await store.loadProductivityData();
                }}
                class="text-fg-3 hover:text-hot cursor-pointer"
              >
                <Trash2 class="size-3.5" />
              </button>
            </div>
          {/each}
          <div class="grid grid-cols-3 gap-2">
            <select bind:value={ruleField} class="h-8 rounded-xl border border-line-2 bg-bg px-2 text-xs text-fg">
              <option value="from">From contains</option>
              <option value="domain">Domain ends with</option>
              <option value="subject">Subject contains</option>
            </select>
            <input type="text" bind:value={ruleValue} placeholder="stripe.com or invoice" class="h-8 rounded-xl border border-line-2 bg-bg/70 px-2.5 text-xs text-fg" />
            <select bind:value={ruleCategory} class="h-8 rounded-xl border border-line-2 bg-bg px-2 text-xs text-fg">
              <option value="">Keep category</option>
              <option value="primary">Move to Primary</option>
              <option value="payments">Move to Payments</option>
              <option value="updates">Move to Updates</option>
              <option value="promotions">Move to Promotions</option>
              <option value="social">Move to Social</option>
            </select>
          </div>
          <div class="flex flex-wrap items-center gap-3 text-xs text-fg-2">
            <select bind:value={ruleLabelId} class="h-8 rounded-xl border border-line-2 bg-bg px-2 text-xs text-fg">
              <option value="">No label</option>
              {#each store.labels as lbl (lbl.id)}
                <option value={lbl.id}>Label: {lbl.name}</option>
              {/each}
            </select>
            <label class="inline-flex items-center gap-1.5 cursor-pointer">
              <input type="checkbox" bind:checked={ruleArchive} />
              <span>Auto-archive</span>
            </label>
            <label class="inline-flex items-center gap-1.5 cursor-pointer">
              <input type="checkbox" bind:checked={ruleMarkRead} />
              <span>Mark read</span>
            </label>
            <button type="button" onclick={addRule} class="ml-auto inline-flex h-8 items-center gap-1 rounded-full border border-line-2 bg-bg/70 px-3 text-xs font-semibold text-fg cursor-pointer">
              <Plus class="size-3.5" />
              <span>Create Rule</span>
            </button>
          </div>
        </section>

        <!-- Slash Templates (/snippets) -->
        <section class="space-y-3 pt-4 border-t border-line">
          <h3 class="text-xs font-semibold uppercase tracking-wider text-fg-3">Slash Templates (/shortcuts)</h3>
          <div class="space-y-1.5">
            {#each store.snippets as sn (sn.id)}
              <div class="flex items-center justify-between gap-2 rounded-xl border border-line-2 bg-bg/60 px-3 py-2 text-xs">
                <div class="min-w-0">
                  <span class="font-mono font-semibold text-fg">/{sn.shortcut}</span>
                  <span class="text-fg-3 ml-2">{sn.title}</span>
                </div>
                <button type="button" onclick={() => removeSnippet(sn.id)} class="text-fg-3 hover:text-hot cursor-pointer">
                  <Trash2 class="size-3.5" />
                </button>
              </div>
            {/each}
          </div>
          <div class="grid grid-cols-2 gap-2">
            <input type="text" bind:value={snipShortcut} placeholder="shortcut (e.g. bank)" class="h-8 rounded-xl border border-line-2 bg-bg/70 px-3 text-xs text-fg" />
            <input type="text" bind:value={snipTitle} placeholder="Label (e.g. Wire Details)" class="h-8 rounded-xl border border-line-2 bg-bg/70 px-3 text-xs text-fg" />
          </div>
          <textarea rows="2" bind:value={snipBody} placeholder="Template text inserted when you type /shortcut + Tab..." class="w-full rounded-xl border border-line-2 bg-bg/70 p-2.5 text-xs text-fg resize-none"></textarea>
          <button type="button" onclick={addSnippet} class="inline-flex h-8 items-center gap-1.5 rounded-full border border-line-2 bg-bg/70 px-3.5 text-xs font-medium text-fg hover:border-fg/40 cursor-pointer">
            <Plus class="size-3.5" />
            <span>Add Template</span>
          </button>
        </section>

        <!-- Scheduled Sends & Follow-Up Radar Queues -->
        {#if store.scheduledSends.length > 0 || store.followUps.length > 0}
          <section class="space-y-2.5 pt-4 border-t border-line">
            <h3 class="text-xs font-semibold uppercase tracking-wider text-fg-3">Scheduled & Follow-Up Radar</h3>
            {#each store.scheduledSends as sc (sc.id)}
              <div class="flex items-center justify-between gap-2 rounded-xl border border-line-2 bg-bg/60 px-3 py-2 text-xs">
                <div class="min-w-0">
                  <p class="font-medium text-fg truncate">Scheduled: {sc.subject}</p>
                  <p class="text-[11px] text-fg-3">To {sc.toPreview} at {new Date(sc.sendAt).toLocaleString()}</p>
                </div>
                <button
                  type="button"
                  onclick={async () => {
                    await api.cancelScheduledSend(sc.id);
                    await store.loadProductivityData();
                  }}
                  class="text-xs text-hot hover:underline cursor-pointer shrink-0"
                >
                  Cancel
                </button>
              </div>
            {/each}
            {#each store.followUps as fu (fu.id)}
              <div class="flex items-center justify-between gap-2 rounded-xl border border-line-2 bg-bg/60 px-3 py-2 text-xs">
                <div class="min-w-0">
                  <p class="font-medium text-fg truncate">Follow-up: {fu.subject}</p>
                  <p class="text-[11px] text-fg-3">If no reply from {fu.recipient} by {new Date(fu.remindAt).toLocaleDateString()}</p>
                </div>
                <button
                  type="button"
                  onclick={async () => {
                    await api.cancelFollowUp(fu.id);
                    await store.loadProductivityData();
                  }}
                  class="text-xs text-fg-3 hover:text-hot cursor-pointer shrink-0"
                >
                  Dismiss
                </button>
              </div>
            {/each}
          </section>
        {/if}

        <!-- 1-Click Encrypted Vault Backup -->
        <section class="space-y-2.5 pt-4 border-t border-line">
          <div class="flex items-center justify-between gap-3">
            <div>
              <h3 class="text-xs font-semibold uppercase tracking-wider text-fg-3">Encrypted Vault Backup</h3>
              <p class="text-xs text-fg-3 mt-0.5">Exports an online SQLite snapshot and your DPAPI key to Downloads.</p>
            </div>
            <button
              type="button"
              onclick={handleExportBackup}
              disabled={backingUp}
              class="inline-flex h-8 items-center gap-1.5 rounded-full border border-line-2 bg-bg/70 px-3.5 text-xs font-semibold text-fg hover:border-fg/40 cursor-pointer shrink-0"
            >
              <Download class="size-3.5" />
              <span>{backingUp ? 'Exporting...' : 'Export Backup'}</span>
            </button>
          </div>
          {#if backupPath}
            <p class="font-mono text-[11px] text-fg-2 break-all rounded-xl border border-line-2 bg-bg/60 px-3 py-2">{backupPath}</p>
          {/if}
        </section>
      </div>

      <div class="px-5 py-3.5 border-t border-line flex justify-end gap-2">
        <button
          type="button"
          onclick={() => (store.showSettingsModal = false)}
          class="h-9 px-4 rounded-full border border-line-2 bg-bg/60 text-xs font-medium text-fg-2 hover:text-fg cursor-pointer transition-colors"
        >
          Cancel
        </button>
        <button type="button" onclick={saveAll} class="btn-ink h-9 px-5 rounded-full text-xs font-semibold cursor-pointer">
          Save changes
        </button>
      </div>
    </div>
  </div>
{/if}
