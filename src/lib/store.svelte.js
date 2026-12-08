import { api, isTauri, setCsrfToken } from './api.js';
import { applyMode, readResolvedMode } from './theme.js';

export function formatRelativeTime(ms) {
  const diff = Date.now() - Number(ms || 0);
  if (diff < 60_000) return 'Now';
  if (diff < 3_600_000) return `${Math.floor(diff / 60_000)}m`;
  if (diff < 86_400_000) return `${Math.floor(diff / 3_600_000)}h`;
  const d = new Date(ms);
  const now = new Date();
  if (d.getFullYear() === now.getFullYear()) {
    return d.toLocaleDateString(undefined, { month: 'short', day: 'numeric' });
  }
  return d.toLocaleDateString(undefined, { month: 'short', day: 'numeric', year: '2-digit' });
}

export function formatFullDate(ms) {
  return new Date(ms).toLocaleString(undefined, {
    weekday: 'short',
    month: 'short',
    day: 'numeric',
    hour: 'numeric',
    minute: '2-digit'
  });
}

export function formatBytes(bytes) {
  const n = Number(bytes || 0);
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
  return `${(n / (1024 * 1024)).toFixed(1)} MB`;
}

class MailStore {
  locked = $state(false);
  hasPin = $state(false);
  loading = $state(true);
  memoryMb = $state(48);
  providers = $state([]);

  accounts = $state([]);
  savedOAuth = $state({
    google: { configured: false, clientIdPreview: '' },
    outlook: { configured: false, clientIdPreview: '' }
  });
  settings = $state({
    theme: 'light',
    syncProfile: 'fast',
    undoSendSecs: 5,
    blockRemoteImages: true,
    desktopNotifications: true,
    compactDensity: false,
    signature: '',
    hasPin: false
  });
  stats = $state({
    totalMessages: 0,
    totalUnread: 0,
    snoozedCount: 0,
    byProvider: [],
    folderCounts: {
      inbox: 0,
      starred: 0,
      snoozed: 0,
      sent: 0,
      drafts: 0,
      archive: 0,
      spam: 0,
      trash: 0
    },
    dailyActivity: [],
    hasDemo: false
  });

  viewMode = $state('unified');
  activeAccountId = $state('all');
  activeFolder = $state('inbox');
  filterUnread = $state(false);
  filterStarred = $state(false);
  filterAttachments = $state(false);
  dateRange = $state('any');
  providerFilter = $state('all');
  categoryFilter = $state('primary');
  labelFilter = $state('all');
  searchQuery = $state('');

  messages = $state([]);
  totalCount = $state(0);
  hasMore = $state(false);
  loadingMore = $state(false);

  selectedMessageId = $state(null);
  selectedThreadKey = $state(null);
  threadMessages = $state([]);
  selectedIds = $state([]);

  showConnectModal = $state(false);
  showSettingsModal = $state(false);
  showCommandPalette = $state(false);
  readerPaperMode = $state(false);

  compose = $state({
    isOpen: false,
    mode: 'new',
    accountId: '',
    originatingAccountId: null,
    to: '',
    cc: '',
    bcc: '',
    subject: '',
    bodyText: '',
    bodyHtml: '',
    inReplyTo: null,
    draftId: null,
    attachments: []
  });

  contacts = $state([]);
  toast = $state(null);
  undoSendState = $state(null);

  // Unified Calendar state
  calendarEvents = $state([]);
  calendarSyncStatuses = $state([]);
  calendarSyncing = $state(false);
  calendarView = $state('month');
  calendarAnchorMs = $state(Date.now());
  calendarHiddenAccounts = $state({});
  calendarDraft = $state(null);

  // Productivity Pack state
  snippets = $state([]);
  followUps = $state([]);
  scheduledSends = $state([]);
  labels = $state([]);
  rules = $state([]);
  activeMessageLabelIds = $state([]);
  meetingAlert = $state(null);
  uiZoom = $state(100);
  sidebarWidth = $state(244);
  listWidth = $state(380);

  #toastTimer = null;
  #undoTimer = null;
  #eventSource = null;

  applyTheme() {
    if (typeof document === 'undefined') return;
    let hasLocal = false;
    try {
      hasLocal = Boolean(localStorage.getItem('lm-mode'));
    } catch {}
    if (!hasLocal && (this.settings.theme === 'dark' || this.settings.theme === 'light')) {
      applyMode(this.settings.theme);
    } else {
      const resolved = readResolvedMode();
      this.settings.theme = resolved;
      document.documentElement.classList.toggle('dark', resolved === 'dark');
    }
  }

  async init() {
    this.loading = true;
    try {
      const sess = await api.session();
      setCsrfToken(sess.csrfToken);
      this.locked = Boolean(sess.locked);
      this.hasPin = Boolean(sess.hasPin);
      this.memoryMb = sess.memoryMb || 48;
      this.providers = sess.providers || [];

      if (!this.locked) {
        await this.refreshWorkspace();
        this.connectEvents();
      }
    } catch (e) {
      this.showToast(e.message || 'Unable to connect to local UniversalMail service');
    } finally {
      this.loading = false;
    }
  }

  connectEvents() {
    if (isTauri()) {
      if (this.#eventSource) return;
      this.#eventSource = { close: () => {} };
      import('@tauri-apps/api/event')
        .then(({ listen }) =>
          listen('umail-event', (event) => {
            const d = event?.payload || {};
            if (d.type === 'telemetry' && d.memoryMb) {
              this.memoryMb = d.memoryMb;
            } else if (d.type === 'sync_batch' || d.type === 'sync_complete') {
              void this.refreshWorkspace(false);
            } else if (d.type === 'account_status') {
              const acc = this.accounts.find((a) => a.id === d.accountId);
              if (acc) {
                acc.status = d.status;
                acc.lastError = d.lastError || null;
              }
            } else if (d.type === 'snooze_wakeup') {
              this.showToast('Snoozed message returned to Inbox');
              void this.refreshWorkspace(false);
            } else if (d.type === 'calendar_synced') {
              if (this.viewMode === 'calendar') {
                void this.fetchCalendarEvents();
              }
            } else if (d.type === 'open_calendar') {
              void this.openCalendar();
            } else if (d.type === 'followup_due') {
              this.showToast(`Follow-up due: ${d.subject}`);
              void this.refreshWorkspace(false);
              void this.loadProductivityData();
            } else if (d.type === 'scheduled_sent') {
              this.showToast(`Scheduled email sent: ${d.subject}`);
              void this.loadProductivityData();
              void this.refreshWorkspace(false);
            } else if (d.type === 'meeting_alert') {
              this.meetingAlert = d;
            }
          })
        )
        .then((unlisten) => {
          this.#eventSource = { close: unlisten };
        })
        .catch(() => {});
      return;
    }

    if (this.#eventSource || typeof EventSource === 'undefined') return;
    const es = new EventSource('/api/events');
    es.addEventListener('telemetry', (e) => {
      try {
        const d = JSON.parse(e.data);
        if (d.memoryMb) this.memoryMb = d.memoryMb;
      } catch {}
    });
    es.addEventListener('sync_batch', () => {
      void this.refreshWorkspace(false);
    });
    es.addEventListener('sync_complete', () => {
      void this.refreshWorkspace(false);
    });
    es.addEventListener('account_status', (e) => {
      try {
        const d = JSON.parse(e.data);
        const acc = this.accounts.find((a) => a.id === d.accountId);
        if (acc) {
          acc.status = d.status;
          acc.lastError = d.lastError || null;
        }
      } catch {}
    });
    es.addEventListener('snooze_wakeup', () => {
      this.showToast('Snoozed message returned to Inbox');
      void this.refreshWorkspace(false);
    });
    this.#eventSource = es;
  }

  async unlock(pin) {
    await api.unlock(pin);
    this.locked = false;
    await this.refreshWorkspace();
    this.connectEvents();
  }

  async lockNow() {
    await api.lock();
    this.locked = true;
  }

  async refreshWorkspace(reloadThread = true) {
    const boot = await api.bootstrap();
    this.accounts = boot.accounts || [];
    if (boot.savedOAuth) this.savedOAuth = boot.savedOAuth;
    this.settings = boot.settings || this.settings;
    this.hasPin = Boolean(this.settings.hasPin);
    this.stats = boot.stats || this.stats;
    this.memoryMb = boot.memoryMb || this.memoryMb;
    this.applyTheme();
    await this.fetchMessages(0, false);
    void this.loadProductivityData();
    if (reloadThread && this.selectedThreadKey) {
      await this.loadThread(this.selectedThreadKey);
    }
  }

  async fetchMessages(offset = 0, append = false) {
    const data = await api.queryMessages({
      viewMode: this.viewMode,
      accountId: this.viewMode === 'unified' ? this.activeAccountId : this.activeAccountId,
      folder: this.activeFolder,
      unread: this.filterUnread ? '1' : '0',
      starred: this.filterStarred ? '1' : '0',
      attachments: this.filterAttachments ? '1' : '0',
      dateRange: this.dateRange,
      provider: this.providerFilter,
      category: this.categoryFilter,
      labelId: this.labelFilter,
      q: this.searchQuery,
      limit: 60,
      offset
    });
    if (append) {
      const seen = new Set(this.messages.map((m) => m.id));
      const fresh = (data.items || []).filter((m) => !seen.has(m.id));
      this.messages = [...this.messages, ...fresh];
    } else {
      this.messages = data.items || [];
      if (this.messages.length > 0 && !this.messages.some((m) => m.id === this.selectedMessageId)) {
        await this.selectMessage(this.messages[0]);
      } else if (this.messages.length === 0) {
        this.selectedMessageId = null;
        this.selectedThreadKey = null;
        this.threadMessages = [];
      }
    }
    this.totalCount = data.totalCount || 0;
    this.hasMore = Boolean(data.hasMore);
  }

  async loadMore() {
    if (this.loadingMore || !this.hasMore) return;
    this.loadingMore = true;
    try {
      await this.fetchMessages(this.messages.length, true);
    } finally {
      this.loadingMore = false;
    }
  }

  async selectMessage(msg) {
    if (!msg) return;
    this.selectedMessageId = msg.id;
    this.selectedThreadKey = msg.threadKey;
    await this.loadThread(msg.threadKey, false);
    if (msg.isUnread) {
      msg.isUnread = false;
      await api.messageAction([msg.id], 'markRead').catch(() => {});
      const boot = await api.bootstrap().catch(() => null);
      if (boot) {
        this.accounts = boot.accounts;
        this.stats = boot.stats;
      }
    }
  }

  async loadThread(threadKey, forceLoadImages = false) {
    if (!threadKey) return;
    const res = await api.getThread(threadKey, forceLoadImages);
    this.threadMessages = res.messages || [];
  }

  async selectUnified() {
    this.viewMode = 'unified';
    this.activeAccountId = 'all';
    this.activeFolder = 'inbox';
    this.providerFilter = 'all';
    this.labelFilter = 'all';
    this.selectedIds = [];
    await this.fetchMessages(0, false);
  }

  async selectAccount(accountId) {
    this.viewMode = 'account';
    this.activeAccountId = accountId;
    this.activeFolder = 'inbox';
    this.selectedIds = [];
    await this.fetchMessages(0, false);
  }

  async selectFolder(folder) {
    this.activeFolder = folder;
    if (folder !== 'inbox' && this.viewMode === 'unified' && this.accounts.length > 0) {
      this.viewMode = 'account';
      if (this.activeAccountId === 'all') {
        this.activeAccountId = this.accounts[0].id;
      }
    }
    this.selectedIds = [];
    await this.fetchMessages(0, false);
  }

  toggleSelectId(id) {
    if (this.selectedIds.includes(id)) {
      this.selectedIds = this.selectedIds.filter((x) => x !== id);
    } else {
      this.selectedIds = [...this.selectedIds, id];
    }
  }

  async performAction(messageIds, action, snoozeHours = 4) {
    if (!messageIds || messageIds.length === 0) return;
    await api.messageAction(messageIds, action, snoozeHours);
    this.selectedIds = [];
    await this.refreshWorkspace(true);
    const labelMap = {
      archive: 'Archived',
      trash: 'Moved to Trash',
      spam: 'Reported as Spam',
      restore: 'Restored to Inbox',
      snooze: `Snoozed for ${snoozeHours}h`,
      delete: 'Deleted permanently',
      markRead: 'Marked as read',
      markUnread: 'Marked as unread',
      star: 'Starred',
      unstar: 'Removed star'
    };
    if (labelMap[action]) this.showToast(labelMap[action]);
  }

  async setModeChoice(choice) {
    const resolved = applyMode(choice);
    this.settings.theme = resolved;
    await api.saveSettings({ theme: resolved }).catch(() => {});
  }

  async toggleTheme() {
    const next = readResolvedMode() === 'dark' ? 'light' : 'dark';
    await this.setModeChoice(next);
  }

  openCompose(mode = 'new', refMessage = null) {
    const fallbackAcc =
      (this.viewMode === 'account' && this.activeAccountId !== 'all' ? this.activeAccountId : null) ||
      this.accounts[0]?.id ||
      '';
    const sig = this.settings.signature?.trim() ? `\n\n${this.settings.signature.trim()}` : '';

    if (!refMessage || mode === 'new') {
      this.compose = {
        isOpen: true,
        mode: 'new',
        accountId: fallbackAcc,
        originatingAccountId: null,
        to: '',
        cc: '',
        bcc: '',
        subject: '',
        bodyText: sig,
        bodyHtml: sig ? `<p>${sig.replace(/\n/g, '<br/>')}</p>` : '',
        inReplyTo: null,
        draftId: null,
        attachments: []
      };
    } else {
      const prefix = mode === 'forward' ? 'Fwd: ' : 'Re: ';
      const subj = refMessage.subject.toLowerCase().startsWith(prefix.trim().toLowerCase())
        ? refMessage.subject
        : `${prefix}${refMessage.subject}`;
      const to = mode === 'forward' ? '' : refMessage.fromEmail;
      const cc =
        mode === 'reply_all'
          ? [...(refMessage.to || []), ...(refMessage.cc || [])]
              .filter((e) => e && e.toLowerCase() !== refMessage.accountEmail?.toLowerCase())
              .join(', ')
          : '';
      const quote =
        mode === 'forward'
          ? `\n\n--- Forwarded message ---\nFrom: ${refMessage.fromName} <${refMessage.fromEmail}>\nSubject: ${refMessage.subject}\n\n${refMessage.bodyText || ''}`
          : '';

      this.compose = {
        isOpen: true,
        mode,
        accountId: refMessage.accountId,
        originatingAccountId: refMessage.accountId,
        to,
        cc,
        bcc: '',
        subject: subj,
        bodyText: `${sig}${quote}`,
        bodyHtml: `${sig ? `<p>${sig.replace(/\n/g, '<br/>')}</p>` : ''}${quote ? `<pre>${quote}</pre>` : ''}`,
        inReplyTo: refMessage.rfcMessageId || null,
        draftId: null,
        attachments: []
      };
    }

    api.contacts('').then((r) => (this.contacts = r.contacts || [])).catch(() => {});
  }

  queueSendWithUndo(payload) {
    const delaySecs = Math.max(0, Number(this.settings.undoSendSecs ?? 5));
    this.compose.isOpen = false;

    if (delaySecs === 0) {
      void this.#executeSend(payload);
      return;
    }

    if (this.#undoTimer) clearInterval(this.#undoTimer);
    this.undoSendState = {
      remaining: delaySecs,
      toLabel: payload.to.join(', '),
      payload
    };

    this.#undoTimer = setInterval(() => {
      if (!this.undoSendState) {
        clearInterval(this.#undoTimer);
        return;
      }
      if (this.undoSendState.remaining <= 1) {
        const finalPayload = this.undoSendState.payload;
        clearInterval(this.#undoTimer);
        this.#undoTimer = null;
        this.undoSendState = null;
        void this.#executeSend(finalPayload);
      } else {
        this.undoSendState.remaining -= 1;
      }
    }, 1000);
  }

  cancelUndoSend() {
    if (this.#undoTimer) {
      clearInterval(this.#undoTimer);
      this.#undoTimer = null;
    }
    if (this.undoSendState) {
      const p = this.undoSendState.payload;
      this.undoSendState = null;
      this.compose = {
        isOpen: true,
        mode: 'new',
        accountId: p.accountId,
        originatingAccountId: null,
        to: p.to.join(', '),
        cc: (p.cc || []).join(', '),
        bcc: (p.bcc || []).join(', '),
        subject: p.subject,
        bodyText: p.bodyText,
        bodyHtml: p.bodyHtml,
        inReplyTo: p.inReplyTo,
        draftId: null,
        attachments: p.attachments || []
      };
      this.showToast('Send cancelled');
    }
  }

  async #executeSend(payload) {
    try {
      await api.sendEmail(payload);
      this.showToast(`Sent to ${payload.to[0]}`);
      await this.refreshWorkspace(false);
    } catch (e) {
      this.showToast(`Send failed: ${e.message}`);
    }
  }

  async loadDemo() {
    await api.loadDemo();
    await this.refreshWorkspace(true);
    this.showToast('Loaded multi-provider Demo Inbox (Google, Apple, Outlook, Hostinger)');
  }

  async clearDemo() {
    await api.clearDemo();
    await this.refreshWorkspace(false);
    this.showToast('Demo workspace cleared');
  }

  async openCalendar() {
    this.viewMode = 'calendar';
    await this.fetchCalendarEvents();
    if (!this.calendarSyncing && this.calendarSyncStatuses.length === 0 && this.accounts.length > 0) {
      void this.syncCalendars();
    }
  }

  getCalendarRange() {
    const d = new Date(this.calendarAnchorMs);
    const start = new Date(d.getFullYear(), d.getMonth() - 1, 1);
    const end = new Date(d.getFullYear(), d.getMonth() + 2, 0, 23, 59, 59, 999);
    return { startMs: start.getTime(), endMs: end.getTime() };
  }

  async fetchCalendarEvents() {
    try {
      const { startMs, endMs } = this.getCalendarRange();
      const events = await api.queryCalendarEvents(startMs, endMs, null);
      this.calendarEvents = Array.isArray(events) ? events : [];
    } catch (e) {
      this.showToast(`Calendar load failed: ${e.message || e}`);
    }
  }

  async syncCalendars(accountId = null) {
    this.calendarSyncing = true;
    try {
      const { startMs, endMs } = this.getCalendarRange();
      const res = await api.syncCalendars(accountId, startMs, endMs);
      if (Array.isArray(res)) {
        if (accountId) {
          const others = this.calendarSyncStatuses.filter((s) => s.accountId !== accountId);
          this.calendarSyncStatuses = [...others, ...res];
        } else {
          this.calendarSyncStatuses = res;
        }
      }
      await this.fetchCalendarEvents();
      const okCount = (res || []).filter((r) => r.ok).length;
      const needAuth = (res || []).filter((r) => r.needsReconnect).length;
      if (needAuth > 0) {
        this.showToast(`Synced ${okCount} calendars. ${needAuth} account(s) need Enable Calendar click.`);
      } else {
        this.showToast(`Synced ${okCount} calendar(s)`);
      }
    } catch (e) {
      this.showToast(`Calendar sync failed: ${e.message || e}`);
    } finally {
      this.calendarSyncing = false;
    }
  }

  async connectCalendarOAuth(accountId) {
    try {
      this.showToast('Opening browser to authorize calendar...');
      await api.connectCalendarOAuth(accountId);
      await this.syncCalendars(accountId);
      this.showToast('Calendar connected and synced');
    } catch (e) {
      this.showToast(`Calendar auth failed: ${e.message || e}`);
    }
  }

  async createCalendarEvent(payload) {
    const created = await api.createCalendarEvent(payload);
    await this.fetchCalendarEvents();
    this.showToast(`Created "${created.title}"`);
    return created;
  }

  async updateCalendarEvent(eventId, payload) {
    const updated = await api.updateCalendarEvent(eventId, payload);
    await this.fetchCalendarEvents();
    this.showToast(`Updated "${updated.title}"`);
    return updated;
  }

  async deleteCalendarEvent(eventId) {
    await api.deleteCalendarEvent(eventId);
    await this.fetchCalendarEvents();
    this.showToast('Event deleted');
  }

  async rsvpCalendarEvent(eventId, response) {
    await api.rsvpCalendarEvent(eventId, response);
    await this.fetchCalendarEvents();
    this.showToast(`RSVP saved: ${response}`);
  }

  async importIcsAttachment(attachmentId, accountId = null) {
    try {
      const created = await api.importIcsAttachment(attachmentId, accountId);
      this.showToast(`Added ${created.length} event(s) to Unified Calendar`);
    } catch (e) {
      this.showToast(`Import failed: ${e.message || e}`);
    }
  }

  toggleCalendarAccount(accountId) {
    const next = { ...this.calendarHiddenAccounts };
    if (next[accountId]) delete next[accountId];
    else next[accountId] = true;
    this.calendarHiddenAccounts = next;
  }

  async openCalendarWithDraft(draft) {
    this.calendarDraft = draft;
    await this.openCalendar();
  }

  async loadProductivityData() {
    try {
      const [snips, fus, scheds, lbls, rls] = await Promise.all([
        api.listSnippets().catch(() => []),
        api.listFollowUps().catch(() => []),
        api.listScheduledSends().catch(() => []),
        api.listLabels().catch(() => []),
        api.listRules().catch(() => [])
      ]);
      this.snippets = Array.isArray(snips) ? snips : [];
      this.followUps = Array.isArray(fus) ? fus : [];
      this.scheduledSends = Array.isArray(scheds) ? scheds : [];
      this.labels = Array.isArray(lbls) ? lbls : [];
      this.rules = Array.isArray(rls) ? rls : [];
    } catch {}
  }

  initZoom() {
    try {
      const saved = Number(localStorage.getItem('UniversalMail.zoom') || '100');
      this.setZoom(Number.isFinite(saved) ? saved : 100);
      const sw = Number(localStorage.getItem('UniversalMail.sidebarWidth') || '244');
      const lw = Number(localStorage.getItem('UniversalMail.listWidth') || '380');
      if (Number.isFinite(sw)) this.sidebarWidth = Math.max(196, Math.min(340, sw));
      if (Number.isFinite(lw)) this.listWidth = Math.max(280, Math.min(560, lw));
    } catch {
      this.setZoom(100);
    }
  }

  setSidebarWidth(px) {
    const clamped = Math.max(196, Math.min(340, Math.round(px)));
    this.sidebarWidth = clamped;
    try {
      localStorage.setItem('UniversalMail.sidebarWidth', String(clamped));
    } catch {}
  }

  setListWidth(px) {
    const clamped = Math.max(280, Math.min(560, Math.round(px)));
    this.listWidth = clamped;
    try {
      localStorage.setItem('UniversalMail.listWidth', String(clamped));
    } catch {}
  }

  setZoom(pct) {
    const clamped = Math.max(75, Math.min(145, Math.round(pct / 5) * 5));
    this.uiZoom = clamped;
    if (typeof document !== 'undefined') {
      document.documentElement.style.zoom = '';
    }
    if (isTauri()) {
      void api.setZoom(clamped / 100).catch(() => {});
    }
    try {
      localStorage.setItem('UniversalMail.zoom', String(clamped));
    } catch {}
  }

  zoomIn() {
    this.setZoom(this.uiZoom + 5);
    this.showToast(`UI Zoom: ${this.uiZoom}%`);
  }

  zoomOut() {
    this.setZoom(this.uiZoom - 5);
    this.showToast(`UI Zoom: ${this.uiZoom}%`);
  }

  resetZoom() {
    this.setZoom(100);
    this.showToast('UI Zoom reset to 100%');
  }

  selectLabel(labelId) {
    this.viewMode = 'unified';
    this.labelFilter = this.labelFilter === labelId ? 'all' : labelId;
    void this.fetchMessages(0, false);
  }

  async toggleLabelOnMessage(messageId, labelId) {
    const res = await api.toggleMessageLabel(messageId, labelId);
    this.activeMessageLabelIds = res.labelIds || [];
    await this.loadProductivityData();
  }

  async toggleVip(email) {
    try {
      const res = await api.toggleVip(email);
      this.showToast(res.isVip ? `Marked ${email} as VIP (Priority)` : `Removed ${email} from VIP`);
      await this.fetchMessages(0, false);
      if (this.selectedThreadKey) await this.loadThread(this.selectedThreadKey, false);
    } catch (e) {
      this.showToast(e.message || 'VIP update failed');
    }
  }

  async unsubscribeMessage(msg) {
    try {
      const res = await api.unsubscribe(msg.unsubscribeUrl || null, msg.unsubscribeMailto || null, msg.accountId);
      if (res.method === 'one-click-post') {
        this.showToast(`Unsubscribed from ${msg.fromName} via One-Click`);
      } else if (res.method === 'mailto-sent') {
        this.showToast(`Sent unsubscribe email to ${msg.fromName}`);
      } else {
        this.showToast(`Opened unsubscribe page for ${msg.fromName}`);
      }
    } catch (e) {
      this.showToast(e.message || 'Unsubscribe failed');
    }
  }

  async createFollowUp(accountId, threadKey, subject, recipient, days) {
    try {
      await api.createFollowUp(accountId, threadKey, subject, recipient, days);
      await this.loadProductivityData();
      this.showToast(`Follow-up radar set for ${days}d if no reply`);
    } catch (e) {
      this.showToast(e.message || 'Could not set follow-up');
    }
  }

  async scheduleEmailSend(payload, sendAtMs, followUpDays = 0) {
    try {
      await api.scheduleSend(payload, sendAtMs);
      await this.loadProductivityData();
      const when = new Date(sendAtMs).toLocaleString(undefined, {
        month: 'short',
        day: 'numeric',
        hour: 'numeric',
        minute: '2-digit'
      });
      this.showToast(`Scheduled for ${when}`);
      if (followUpDays > 0 && payload.to?.[0]) {
        await api.createFollowUp(
          payload.accountId,
          payload.inReplyTo || `sched:${Date.now()}`,
          payload.subject || '(no subject)',
          payload.to[0],
          followUpDays
        );
      }
    } catch (e) {
      this.showToast(`Schedule failed: ${e.message || e}`);
    }
  }

  async exportVaultBackup() {
    const res = await api.exportVaultBackup();
    this.showToast(`Encrypted backup saved to Downloads`);
    return res;
  }

  showToast(message) {
    if (this.#toastTimer) clearTimeout(this.#toastTimer);
    this.toast = message;
    this.#toastTimer = setTimeout(() => {
      if (this.toast === message) this.toast = null;
      this.#toastTimer = null;
    }, 3200);
  }
}

export const store = new MailStore();
