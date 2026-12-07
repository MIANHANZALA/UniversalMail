import {
  INITIAL_MOCK_ACCOUNTS,
  INITIAL_MOCK_EMAILS,
  INITIAL_MOCK_LABELS,
  INITIAL_NOTIFICATIONS
} from '$lib/services/mockData';
import {
  batchModifyEmailsBackend,
  deleteEmailPermanentlyBackend,
  fetchConnectedAccounts,
  fetchContacts,
  fetchEmailBody,
  fetchEmails,
  fetchEmailsPage,
  fetchLabels,
  fetchThreadMessages,
  isTauriRuntime,
  modifyEmailLabelsBackend,
  removeAccountBackend,
  saveAttachmentAsBackend,
  saveDraftViaBackend,
  saveSettingsToBackend,
  searchEmailsBackend,
  sendEmailViaBackend,
  setActiveSyncContext,
  snoozeEmailBackend,
  syncAccountNow,
  trashEmailBackend,
  unsnoozeEmailBackend,
  untrashEmailBackend
} from '$lib/services/tauriBridge';
import type {
  AccountNavState,
  AppSettings,
  ComposeState,
  ContactEntry,
  CustomLabel,
  EmailAttachment,
  EmailMessage,
  GmailAccount,
  MailboxFolder,
  NotificationItem,
  OAuthStatus,
  SyncDeltaPayload,
  ThemePreference,
  UnifiedFilters
} from '$lib/types/mail';
import { matchesSearchQuery } from '$lib/utils/format';
import {
  applySavedAccountOrder,
  loadSavedAccountOrder,
  reorderAccounts,
  saveAccountOrder
} from '$lib/utils/tabs';

export const THEME_STORAGE_KEY = 'universalmail.theme';
export const MOTION_STORAGE_KEY = 'universalmail.motion';

export const ACCOUNT_COLORS = [
  '#4c8bf5',
  '#10b981',
  '#f59e0b',
  '#a855f7',
  '#ec4899',
  '#06b6d4',
  '#ef4444',
  '#84cc16'
];

export class MailStore {
  accounts = $state<GmailAccount[]>(structuredClone(INITIAL_MOCK_ACCOUNTS));
  labels = $state<CustomLabel[]>(structuredClone(INITIAL_MOCK_LABELS));
  emails = $state<EmailMessage[]>(structuredClone(INITIAL_MOCK_EMAILS));
  contacts = $state<ContactEntry[]>([]);
  notifications = $state<NotificationItem[]>(structuredClone(INITIAL_NOTIFICATIONS));

  viewMode = $state<'account' | 'unified'>('unified');
  activeAccountId = $state<string>(INITIAL_MOCK_ACCOUNTS[0].id);

  accountNavStates = $state<Record<string, AccountNavState>>(
    Object.fromEntries(
      INITIAL_MOCK_ACCOUNTS.map((acc) => [
        acc.id,
        { folder: 'inbox', selectedLabelId: null, selectedEmailId: null }
      ])
    )
  );

  unifiedSelectedEmailId = $state<string | null>(INITIAL_MOCK_EMAILS[0].id);
  unifiedFilters = $state<UnifiedFilters>({
    accountId: 'all',
    unreadOnly: false,
    starredOnly: false,
    hasAttachmentsOnly: false,
    dateRange: 'any'
  });

  selectedEmailIds = $state<string[]>([]);
  snoozedEmailIds = $state<Record<string, number>>({});

  searchQuery = $state<string>('');
  searchOpen = $state<boolean>(false);
  allowedRemoteImageEmailIds = $state<Record<string, boolean>>({});
  systemPrefersLight = $state<boolean>(false);
  motionEnabled = $state<boolean>(this.loadInitialMotion());

  hasMoreEmails = $state<boolean>(false);
  nextCursorDate = $state<number | null>(null);
  nextCursorId = $state<string | null>(null);
  isLoadingMore = $state<boolean>(false);
  isSearchingBackend = $state<boolean>(false);
  activeThreadMessages = $state<EmailMessage[]>([]);
  downloadingAttachmentId = $state<string | null>(null);

  private loadedBodyOrder: string[] = [];
  private readonly MAX_CACHED_BODIES = 25;
  private pendingBodyLoads = new Set<string>();
  private toastTimer: ReturnType<typeof setTimeout> | null = null;
  private searchTimer: ReturnType<typeof setTimeout> | null = null;

  showSettings = $state<boolean>(false);
  showAccountModal = $state<boolean>(false);
  editingAccountId = $state<string | null>(null);
  showNotifications = $state<boolean>(false);
  toastMessage = $state<string | null>(null);

  oauthStatus = $state<OAuthStatus>({
    configured: true,
    project_id: 'your-google-cloud-project-id',
    client_id_preview: 'loading...',
    scopes: ['https://www.googleapis.com/auth/gmail.modify'],
    external_testing_notice:
      'Google OAuth apps in External Testing mode expire refresh tokens after 7 days.',
    config_path_hint: 'credentials/google-oauth.json'
  });

  settings = $state<AppSettings>({
    theme: this.loadInitialTheme(),
    sync_profile: 'fast',
    default_sync_interval_secs: 5,
    max_sync_concurrency: 4,
    background_sync_enabled: true,
    auto_retry_enabled: true,
    block_remote_images: true,
    desktop_notifications: true,
    compact_density: false,
    confirm_before_delete: true,
    signature: '',
    default_reply_mode: 'reply',
    default_send_account_id: null
  });

  effectiveTheme = $derived.by((): 'dark' | 'light' => {
    if (this.settings.theme === 'system') {
      return this.systemPrefersLight ? 'light' : 'dark';
    }
    return this.settings.theme;
  });

  constructor() {
    const savedOrder = loadSavedAccountOrder();
    if (savedOrder.length > 0) {
      this.accounts = applySavedAccountOrder(this.accounts, savedOrder);
    }
    if (typeof window !== 'undefined' && typeof window.matchMedia === 'function') {
      this.systemPrefersLight = window.matchMedia('(prefers-color-scheme: light)').matches;
    }
    this.applyThemeToDocument();
  }

  private loadInitialTheme(): ThemePreference {
    try {
      if (typeof localStorage !== 'undefined') {
        const stored = localStorage.getItem(THEME_STORAGE_KEY);
        if (stored === 'dark' || stored === 'light' || stored === 'system') {
          return stored;
        }
      }
    } catch {
      // Ignore storage access errors
    }
    return 'dark';
  }

  private loadInitialMotion(): boolean {
    try {
      if (typeof localStorage !== 'undefined') {
        const stored = localStorage.getItem(MOTION_STORAGE_KEY);
        if (stored === 'off') return false;
        if (stored === 'on') return true;
      }
      if (typeof window !== 'undefined' && typeof window.matchMedia === 'function') {
        if (window.matchMedia('(prefers-reduced-motion: reduce)').matches) return false;
      }
    } catch {
      // Ignore storage access errors
    }
    return true;
  }

  setMotionEnabled(enabled: boolean) {
    this.motionEnabled = enabled;
    try {
      if (typeof localStorage !== 'undefined') {
        localStorage.setItem(MOTION_STORAGE_KEY, enabled ? 'on' : 'off');
      }
    } catch {
      // Ignore storage access errors
    }
    this.applyThemeToDocument();
  }

  applyThemeToDocument() {
    if (typeof document === 'undefined') return;
    const resolved =
      this.settings.theme === 'system'
        ? this.systemPrefersLight
          ? 'light'
          : 'dark'
        : this.settings.theme;
    const html = document.documentElement;
    html.setAttribute('data-theme', resolved);
    html.setAttribute('data-mode', resolved);
    html.setAttribute('data-mode-choice', this.settings.theme);
    html.setAttribute('data-motion', this.motionEnabled ? 'on' : 'off');
    html.classList.toggle('dark', resolved === 'dark');
    if (typeof window !== 'undefined') {
      window.dispatchEvent(new Event('um:theme'));
    }
  }

  setTheme(theme: ThemePreference) {
    this.settings.theme = theme;
    try {
      if (typeof localStorage !== 'undefined') {
        localStorage.setItem(THEME_STORAGE_KEY, theme);
      }
    } catch {
      // Ignore storage access errors
    }
    this.applyThemeToDocument();
    if (isTauriRuntime()) {
      void saveSettingsToBackend(this.settings).catch(() => {});
    }
  }

  toggleTheme() {
    const next: ThemePreference = this.effectiveTheme === 'dark' ? 'light' : 'dark';
    this.setTheme(next);
  }

  setSystemPrefersLight(prefersLight: boolean) {
    this.systemPrefersLight = prefersLight;
    if (this.settings.theme === 'system') {
      this.applyThemeToDocument();
    }
  }

  compose = $state<ComposeState>({
    isOpen: false,
    mode: 'new',
    fromAccountId: INITIAL_MOCK_ACCOUNTS[0].id,
    originatingAccountId: null,
    to: '',
    cc: '',
    bcc: '',
    subject: '',
    body: '',
    replyToEmailId: null,
    threadId: null,
    gmailDraftId: null,
    attachments: []
  });

  activeAccount = $derived.by(
    () => this.accounts.find((a) => a.id === this.activeAccountId) ?? this.accounts[0] ?? null
  );

  activeNavState = $derived.by((): AccountNavState => {
    const existing = this.accountNavStates[this.activeAccountId];
    if (existing) return existing;
    return { folder: 'inbox', selectedLabelId: null, selectedEmailId: null };
  });

  activeFolder = $derived.by((): MailboxFolder => {
    if (this.viewMode === 'unified') return 'unified';
    return this.activeNavState.folder;
  });

  activeAccountLabels = $derived.by(() => {
    if (this.viewMode === 'unified') return this.labels;
    return this.labels.filter((l) => l.accountId === this.activeAccountId);
  });

  totalUnreadCount = $derived.by(() =>
    this.emails.filter((e) => e.isUnread && e.folder === 'inbox').length
  );

  unreadNotificationCount = $derived.by(() => this.notifications.filter((n) => !n.read).length);

  filteredEmails = $derived.by(() => {
    const now = Date.now();
    const list = this.emails.filter((email) => {
      if (this.viewMode === 'unified') {
        if (email.folder === 'spam' || email.folder === 'trash') return false;
        if (this.unifiedFilters.accountId !== 'all' && email.accountId !== this.unifiedFilters.accountId) {
          return false;
        }
        if (this.unifiedFilters.unreadOnly && !email.isUnread) return false;
        if (this.unifiedFilters.starredOnly && !email.isStarred) return false;
        if (this.unifiedFilters.hasAttachmentsOnly && email.attachments.length === 0) return false;
        if (this.unifiedFilters.dateRange !== 'any') {
          const cutoff =
            this.unifiedFilters.dateRange === 'today'
              ? now - 86_400_000
              : this.unifiedFilters.dateRange === '7d'
                ? now - 7 * 86_400_000
                : now - 30 * 86_400_000;
          if (email.internalDate < cutoff) return false;
        }
      } else {
        if (email.accountId !== this.activeAccountId) return false;
        const nav = this.activeNavState;
        if (nav.selectedLabelId) {
          const targetLbl = this.labels.find((l) => l.id === nav.selectedLabelId);
          const matchKey = targetLbl?.gmailLabelId ?? nav.selectedLabelId;
          if (!email.labelIds.includes(matchKey) && !email.labelIds.includes(nav.selectedLabelId)) {
            return false;
          }
        } else if (nav.folder === 'starred') {
          if (!email.isStarred || email.folder === 'trash') return false;
        } else if (nav.folder === 'important') {
          if (!email.labelIds.includes('IMPORTANT') || email.folder === 'trash') return false;
        } else if (nav.folder === 'snoozed') {
          if (!this.snoozedEmailIds[email.id]) return false;
        } else if (nav.folder === 'cat_primary') {
          if (email.folder !== 'inbox' || !email.labelIds.includes('CATEGORY_PERSONAL')) return false;
        } else if (nav.folder === 'cat_social') {
          if (!email.labelIds.includes('CATEGORY_SOCIAL')) return false;
        } else if (nav.folder === 'cat_promotions') {
          if (!email.labelIds.includes('CATEGORY_PROMOTIONS')) return false;
        } else if (nav.folder === 'cat_updates') {
          if (!email.labelIds.includes('CATEGORY_UPDATES')) return false;
        } else if (nav.folder === 'cat_forums') {
          if (!email.labelIds.includes('CATEGORY_FORUMS')) return false;
        } else if (nav.folder === 'all') {
          if (email.folder === 'spam' || email.folder === 'trash') return false;
        } else {
          if (email.folder !== nav.folder) return false;
        }
      }

      return matchesSearchQuery(email, this.searchQuery);
    });

    return list.sort((a, b) => b.internalDate - a.internalDate);
  });

  selectedEmail = $derived.by(() => {
    const targetId =
      this.viewMode === 'unified'
        ? this.unifiedSelectedEmailId
        : this.activeNavState.selectedEmailId;
    const found = this.filteredEmails.find((e) => e.id === targetId);
    return found ?? this.filteredEmails[0] ?? null;
  });

  selectedThreadMessages = $derived.by(() => {
    const current = this.selectedEmail;
    if (!current) return [];
    return this.emails
      .filter((e) => e.accountId === current.accountId && e.threadId === current.threadId)
      .sort((a, b) => a.internalDate - b.internalDate);
  });

  getAccountById(id: string): GmailAccount | undefined {
    return this.accounts.find((a) => a.id === id);
  }

  getUnreadCountForAccount(accountId: string): number {
    return this.emails.filter((e) => e.accountId === accountId && e.isUnread && e.folder === 'inbox').length;
  }

  selectAccountTab(accountId: string) {
    this.viewMode = 'account';
    this.activeAccountId = accountId;
    this.showSettings = false;
    this.selectedEmailIds = [];
    if (!this.accountNavStates[accountId]) {
      this.accountNavStates[accountId] = {
        folder: 'inbox',
        selectedLabelId: null,
        selectedEmailId: null
      };
    }
    const focused = typeof document !== 'undefined' ? document.hasFocus() : true;
    void setActiveSyncContext(accountId, focused);
    if (isTauriRuntime()) {
      void this.refreshPageForCurrentView();
    }
  }

  selectUnifiedInbox() {
    this.viewMode = 'unified';
    this.showSettings = false;
    this.selectedEmailIds = [];
    const focused = typeof document !== 'undefined' ? document.hasFocus() : true;
    void setActiveSyncContext(null, focused);
    if (isTauriRuntime()) {
      void this.refreshPageForCurrentView();
    }
  }

  selectFolder(folder: MailboxFolder) {
    this.showSettings = false;
    this.selectedEmailIds = [];
    if (folder === 'unified') {
      this.viewMode = 'unified';
      return;
    }
    this.viewMode = 'account';
    const current = this.accountNavStates[this.activeAccountId] ?? {
      folder: 'inbox',
      selectedLabelId: null,
      selectedEmailId: null
    };
    this.accountNavStates[this.activeAccountId] = {
      ...current,
      folder,
      selectedLabelId: null
    };
  }

  selectLabel(labelId: string) {
    const lbl = this.labels.find((l) => l.id === labelId);
    if (!lbl) return;
    this.viewMode = 'account';
    this.activeAccountId = lbl.accountId;
    this.showSettings = false;
    this.selectedEmailIds = [];
    const current = this.accountNavStates[lbl.accountId] ?? {
      folder: 'inbox',
      selectedLabelId: null,
      selectedEmailId: null
    };
    this.accountNavStates[lbl.accountId] = {
      ...current,
      selectedLabelId: labelId
    };
  }

  selectEmail(emailId: string) {
    if (this.viewMode === 'unified') {
      this.unifiedSelectedEmailId = emailId;
    } else {
      const current = this.activeNavState;
      this.accountNavStates[this.activeAccountId] = {
        ...current,
        selectedEmailId: emailId
      };
    }

    const email = this.emails.find((e) => e.id === emailId);
    if (email && email.bodyLoaded === false) {
      void this.ensureEmailBodyLoaded(emailId);
    }
    if (email && email.isUnread) {
      email.isUnread = false;
      this.recomputeUnreadCounters();
      if (isTauriRuntime() && email.gmailMessageId) {
        void modifyEmailLabelsBackend(email.accountId, email.gmailMessageId, [], ['UNREAD']).catch(() => {});
      }
    }
  }

  async ensureEmailBodyLoaded(emailId: string) {
    if (!isTauriRuntime()) return;
    const email =
      this.emails.find((e) => e.id === emailId) ??
      this.activeThreadMessages.find((e) => e.id === emailId);
    if (!email || email.bodyLoaded !== false || this.pendingBodyLoads.has(emailId)) {
      return;
    }

    this.pendingBodyLoads.add(emailId);
    try {
      const payload = await fetchEmailBody(emailId);
      if (payload) {
        for (const target of [
          this.emails.find((e) => e.id === emailId),
          this.activeThreadMessages.find((e) => e.id === emailId)
        ]) {
          if (target) {
            target.bodyText = payload.bodyText;
            target.bodyHtmlSanitized = payload.bodyHtmlSanitized;
            target.hasRemoteImages = payload.hasRemoteImages;
            target.bodyLoaded = true;
          }
        }
        this.loadedBodyOrder = this.loadedBodyOrder.filter((id) => id !== emailId);
        this.loadedBodyOrder.push(emailId);

        while (this.loadedBodyOrder.length > this.MAX_CACHED_BODIES) {
          const oldestId = this.loadedBodyOrder.shift();
          if (!oldestId || oldestId === this.selectedEmail?.id) continue;
          for (const evict of [
            this.emails.find((e) => e.id === oldestId),
            this.activeThreadMessages.find((e) => e.id === oldestId)
          ]) {
            if (evict) {
              evict.bodyText = '';
              evict.bodyHtmlSanitized = '';
              evict.bodyLoaded = false;
            }
          }
        }
      }
    } catch {
      // Leave bodyLoaded = false on transient error
    } finally {
      this.pendingBodyLoads.delete(emailId);
    }
  }

  toggleSelectEmail(emailId: string) {
    if (this.selectedEmailIds.includes(emailId)) {
      this.selectedEmailIds = this.selectedEmailIds.filter((id) => id !== emailId);
    } else {
      this.selectedEmailIds = [...this.selectedEmailIds, emailId];
    }
  }

  clearSelection() {
    this.selectedEmailIds = [];
  }

  async bulkMarkRead(markAsRead: boolean) {
    const ids = [...this.selectedEmailIds];
    if (ids.length === 0) return;

    const byAccount = new Map<string, string[]>();
    for (const id of ids) {
      const email = this.emails.find((e) => e.id === id);
      if (!email) continue;
      email.isUnread = !markAsRead;
      if (email.gmailMessageId) {
        const arr = byAccount.get(email.accountId) ?? [];
        arr.push(email.gmailMessageId);
        byAccount.set(email.accountId, arr);
      }
    }
    this.recomputeUnreadCounters();
    this.clearSelection();

    if (isTauriRuntime()) {
      for (const [accId, msgIds] of byAccount.entries()) {
        await batchModifyEmailsBackend(
          accId,
          msgIds,
          markAsRead ? [] : ['UNREAD'],
          markAsRead ? ['UNREAD'] : []
        ).catch((e) => this.showToast(`Gmail batch update failed: ${String(e)}`));
      }
    }
    this.showToast(markAsRead ? `Marked ${ids.length} as read` : `Marked ${ids.length} as unread`);
  }

  async bulkArchive() {
    const ids = [...this.selectedEmailIds];
    if (ids.length === 0) return;

    const byAccount = new Map<string, string[]>();
    for (const id of ids) {
      const email = this.emails.find((e) => e.id === id);
      if (!email) continue;
      email.folder = 'archive';
      email.isUnread = false;
      if (email.gmailMessageId) {
        const arr = byAccount.get(email.accountId) ?? [];
        arr.push(email.gmailMessageId);
        byAccount.set(email.accountId, arr);
      }
    }
    this.recomputeUnreadCounters();
    this.clearSelection();

    if (isTauriRuntime()) {
      for (const [accId, msgIds] of byAccount.entries()) {
        await batchModifyEmailsBackend(accId, msgIds, [], ['INBOX', 'UNREAD']).catch((e) =>
          this.showToast(`Gmail batch archive failed: ${String(e)}`)
        );
      }
    }
    this.showToast(`Archived ${ids.length} conversations`);
  }

  async bulkTrash() {
    const ids = [...this.selectedEmailIds];
    if (ids.length === 0) return;

    const byAccount = new Map<string, string[]>();
    for (const id of ids) {
      const email = this.emails.find((e) => e.id === id);
      if (!email) continue;
      email.folder = 'trash';
      email.isUnread = false;
      if (email.gmailMessageId) {
        const arr = byAccount.get(email.accountId) ?? [];
        arr.push(email.gmailMessageId);
        byAccount.set(email.accountId, arr);
      }
    }
    this.recomputeUnreadCounters();
    this.clearSelection();

    if (isTauriRuntime()) {
      for (const [accId, msgIds] of byAccount.entries()) {
        await batchModifyEmailsBackend(accId, msgIds, ['TRASH'], ['INBOX']).catch((e) =>
          this.showToast(`Gmail batch trash failed: ${String(e)}`)
        );
      }
    }
    this.showToast(`Moved ${ids.length} to Trash`);
  }

  async toggleRead(emailId: string) {
    const email = this.emails.find((e) => e.id === emailId);
    if (!email) return;
    const nextUnread = !email.isUnread;
    email.isUnread = nextUnread;
    this.recomputeUnreadCounters();

    if (isTauriRuntime() && email.gmailMessageId) {
      try {
        await modifyEmailLabelsBackend(
          email.accountId,
          email.gmailMessageId,
          nextUnread ? ['UNREAD'] : [],
          nextUnread ? [] : ['UNREAD']
        );
      } catch (err) {
        email.isUnread = !nextUnread;
        this.recomputeUnreadCounters();
        this.showToast(`Failed to update read status: ${String(err)}`);
      }
    }
  }

  async toggleStar(emailId: string) {
    const email = this.emails.find((e) => e.id === emailId);
    if (!email) return;
    const nextStar = !email.isStarred;
    email.isStarred = nextStar;

    if (isTauriRuntime() && email.gmailMessageId) {
      try {
        await modifyEmailLabelsBackend(
          email.accountId,
          email.gmailMessageId,
          nextStar ? ['STARRED'] : [],
          nextStar ? [] : ['STARRED']
        );
      } catch (err) {
        email.isStarred = !nextStar;
        this.showToast(`Failed to update star: ${String(err)}`);
      }
    }
  }

  async toggleImportant(emailId: string) {
    const email = this.emails.find((e) => e.id === emailId);
    if (!email) return;
    const isImp = email.labelIds.includes('IMPORTANT');
    if (isImp) {
      email.labelIds = email.labelIds.filter((l) => l !== 'IMPORTANT');
    } else {
      email.labelIds = [...email.labelIds, 'IMPORTANT'];
    }

    if (isTauriRuntime() && email.gmailMessageId) {
      await modifyEmailLabelsBackend(
        email.accountId,
        email.gmailMessageId,
        isImp ? [] : ['IMPORTANT'],
        isImp ? ['IMPORTANT'] : []
      ).catch((err) => this.showToast(`Failed to update importance: ${String(err)}`));
    }
  }

  async archiveEmail(emailId: string) {
    const email = this.emails.find((e) => e.id === emailId);
    if (!email) return;
    const prevFolder = email.folder;
    email.folder = 'archive';
    email.isUnread = false;
    this.recomputeUnreadCounters();

    if (isTauriRuntime() && email.gmailMessageId) {
      try {
        await modifyEmailLabelsBackend(email.accountId, email.gmailMessageId, [], ['INBOX', 'UNREAD']);
      } catch (err) {
        email.folder = prevFolder;
        this.showToast(`Archive failed: ${String(err)}`);
        return;
      }
    }
    this.showToast('Conversation archived');
  }

  async markAsSpam(emailId: string) {
    const email = this.emails.find((e) => e.id === emailId);
    if (!email) return;
    email.folder = 'spam';
    this.recomputeUnreadCounters();
    if (isTauriRuntime() && email.gmailMessageId) {
      await modifyEmailLabelsBackend(email.accountId, email.gmailMessageId, ['SPAM'], ['INBOX']).catch(
        (err) => this.showToast(`Spam report failed: ${String(err)}`)
      );
    }
    this.showToast('Reported as Spam');
  }

  async reportNotSpam(emailId: string) {
    const email = this.emails.find((e) => e.id === emailId);
    if (!email) return;
    email.folder = 'inbox';
    this.recomputeUnreadCounters();
    if (isTauriRuntime() && email.gmailMessageId) {
      await modifyEmailLabelsBackend(email.accountId, email.gmailMessageId, ['INBOX'], ['SPAM']).catch(
        (err) => this.showToast(`Not-spam update failed: ${String(err)}`)
      );
    }
    this.showToast('Moved back to Inbox');
  }

  async moveToTrash(emailId: string) {
    const email = this.emails.find((e) => e.id === emailId);
    if (!email) return;
    const prevFolder = email.folder;
    email.folder = 'trash';
    email.isUnread = false;
    this.recomputeUnreadCounters();

    if (isTauriRuntime() && email.gmailMessageId) {
      try {
        await trashEmailBackend(email.accountId, email.gmailMessageId);
      } catch (err) {
        email.folder = prevFolder;
        this.showToast(`Move to Trash failed: ${String(err)}`);
        return;
      }
    }
    this.showToast('Moved to Trash');
  }

  async restoreFromTrash(emailId: string) {
    const email = this.emails.find((e) => e.id === emailId);
    if (!email) return;
    email.folder = 'inbox';
    this.recomputeUnreadCounters();

    if (isTauriRuntime() && email.gmailMessageId) {
      await untrashEmailBackend(email.accountId, email.gmailMessageId).catch((err) =>
        this.showToast(`Restore failed: ${String(err)}`)
      );
    }
    this.showToast('Restored to Inbox');
  }

  async deletePermanently(emailId: string) {
    const email = this.emails.find((e) => e.id === emailId);
    if (!email) return;
    if (isTauriRuntime() && email.gmailMessageId) {
      try {
        await deleteEmailPermanentlyBackend(email.accountId, email.gmailMessageId);
      } catch (err) {
        this.showToast(`Permanent delete failed: ${String(err)}`);
        return;
      }
    }
    this.emails = this.emails.filter((e) => e.id !== emailId);
    this.recomputeUnreadCounters();
    this.showToast('Permanently deleted');
  }

  snoozeEmail(emailId: string, hours = 4) {
    const email = this.emails.find((e) => e.id === emailId);
    if (!email) return;
    const wakeAtUtc = Date.now() + hours * 3_600_000;
    const wasUnread = email.isUnread;
    this.snoozedEmailIds[emailId] = wakeAtUtc;
    email.folder = 'archive';
    if (isTauriRuntime() && email.gmailMessageId) {
      void snoozeEmailBackend({
        accountId: email.accountId,
        emailId: email.id,
        gmailMessageId: email.gmailMessageId,
        wakeAtUtc,
        wasUnread
      }).catch((err) => this.showToast(`Failed to persist snooze: ${String(err)}`));
    }
    this.showToast(`Snoozed for ${hours} hours`);
  }

  unsnoozeEmail(emailId: string) {
    delete this.snoozedEmailIds[emailId];
    const email = this.emails.find((e) => e.id === emailId);
    if (email) {
      email.folder = 'inbox';
      if (isTauriRuntime() && email.gmailMessageId) {
        void unsnoozeEmailBackend(email.accountId, email.id, email.gmailMessageId).catch((err) =>
          this.showToast(`Failed to unsnooze: ${String(err)}`)
        );
      }
    }
    this.showToast('Unsnoozed back to Inbox');
  }

  async downloadAttachment(email: EmailMessage, att: EmailAttachment) {
    if (!isTauriRuntime() || !email.gmailMessageId || !att.gmailAttachmentId) {
      this.showToast(`Attachment download requires connected Gmail runtime (${att.filename})`);
      return;
    }
    this.downloadingAttachmentId = att.id;
    try {
      const res = await saveAttachmentAsBackend({
        accountId: email.accountId,
        gmailMessageId: email.gmailMessageId,
        gmailAttachmentId: att.gmailAttachmentId,
        filename: att.filename,
        mimeType: att.mimeType || 'application/octet-stream'
      });
      if (res.cancelled) {
        return;
      }
      this.showToast(`Saved ${att.filename} (${res.size_bytes} bytes)`);
    } catch (err) {
      this.showToast(`Attachment download failed: ${String(err)}`);
    } finally {
      this.downloadingAttachmentId = null;
    }
  }

  allowRemoteImages(emailId: string) {
    this.allowedRemoteImageEmailIds[emailId] = true;
  }

  openComposeNew() {
    const defaultAccountId =
      this.settings.default_send_account_id ??
      (this.viewMode === 'account' ? this.activeAccountId : this.accounts[0]?.id ?? '');
    const sig = this.settings.signature.trim() ? `\n\n--\n${this.settings.signature.trim()}` : '';
    this.compose = {
      isOpen: true,
      mode: 'new',
      fromAccountId: defaultAccountId,
      originatingAccountId: null,
      to: '',
      cc: '',
      bcc: '',
      subject: '',
      body: sig,
      replyToEmailId: null,
      threadId: null,
      gmailDraftId: null,
      attachments: []
    };
    void this.refreshContacts();
  }

  async openReply(email: EmailMessage, mode: 'reply' | 'reply_all' | 'forward') {
    if (mode === 'forward' && email.bodyLoaded === false) {
      await this.ensureEmailBodyLoaded(email.id);
    }
    const prefix = mode === 'forward' ? 'Fwd: ' : 'Re: ';
    const subject = email.subject.toLowerCase().startsWith(prefix.trim().toLowerCase())
      ? email.subject
      : `${prefix}${email.subject}`;

    const to = mode === 'forward' ? '' : email.fromEmail;
    const cc =
      mode === 'reply_all'
        ? [...email.to, ...email.cc]
            .filter((addr) => addr !== this.getAccountById(email.accountId)?.email)
            .join(', ')
        : '';

    const sig = this.settings.signature.trim() ? `\n\n--\n${this.settings.signature.trim()}` : '';

    this.compose = {
      isOpen: true,
      mode,
      fromAccountId: email.accountId,
      originatingAccountId: email.accountId,
      to,
      cc,
      bcc: '',
      subject,
      body:
        mode === 'forward'
          ? `${sig}\n\n---------- Forwarded message ----------\nFrom: ${email.fromName} <${email.fromEmail}>\nSubject: ${email.subject}\n\n${email.bodyText}`
          : sig,
      replyToEmailId: email.id,
      threadId: email.threadId.includes(':') ? email.threadId.split(':')[1] : email.threadId,
      gmailDraftId: null,
      attachments: []
    };
    void this.refreshContacts();
  }

  closeCompose() {
    this.compose.isOpen = false;
  }

  async sendComposeEmail(): Promise<boolean> {
    const account = this.getAccountById(this.compose.fromAccountId);
    const toList = this.compose.to.split(',').map((s) => s.trim()).filter(Boolean);
    if (!account || toList.length === 0) {
      this.showToast('Please enter at least one recipient');
      return false;
    }

    if (!isTauriRuntime()) {
      this.showToast('Real Gmail API sending requires the native Tauri desktop runtime.');
      return false;
    }

    try {
      await sendEmailViaBackend({
        accountId: account.id,
        fromEmail: account.email,
        fromName: account.displayName,
        to: toList,
        cc: this.compose.cc.split(',').map((s) => s.trim()).filter(Boolean),
        bcc: this.compose.bcc.split(',').map((s) => s.trim()).filter(Boolean),
        subject: this.compose.subject || '(no subject)',
        bodyText: this.compose.body,
        threadId: this.compose.threadId,
        attachments: this.compose.attachments
      });
      this.compose.isOpen = false;
      const freshEmails = await fetchEmails();
      this.setEmails(freshEmails);
      this.showToast(`Sent via ${account.email}`);
      return true;
    } catch (err) {
      this.showToast(`Send failed: ${String(err)}`);
      return false;
    }
  }

  async saveDraftLocally() {
    const account = this.getAccountById(this.compose.fromAccountId);
    if (!account) return;

    if (isTauriRuntime()) {
      try {
        const res = await saveDraftViaBackend(
          {
            accountId: account.id,
            fromEmail: account.email,
            fromName: account.displayName,
            to: this.compose.to.split(',').map((s) => s.trim()).filter(Boolean),
            cc: this.compose.cc.split(',').map((s) => s.trim()).filter(Boolean),
            bcc: this.compose.bcc.split(',').map((s) => s.trim()).filter(Boolean),
            subject: this.compose.subject || '(no subject)',
            bodyText: this.compose.body
          },
          this.compose.gmailDraftId
        );
        this.compose.gmailDraftId = res.id;
        this.showToast(`Draft saved to Gmail (${account.customLabel})`);
        return;
      } catch (err) {
        this.showToast(`Gmail draft save failed: ${String(err)}`);
        return;
      }
    }

    const draftMsg: EmailMessage = {
      id: `draft-${Date.now()}`,
      accountId: account.id,
      threadId: `thr-draft-${Date.now()}`,
      fromName: account.displayName,
      fromEmail: account.email,
      to: this.compose.to.split(',').map((s) => s.trim()).filter(Boolean),
      cc: this.compose.cc.split(',').map((s) => s.trim()).filter(Boolean),
      subject: this.compose.subject || '(no subject)',
      snippet: this.compose.body.slice(0, 120),
      bodyText: this.compose.body,
      bodyHtmlSanitized: `<p>${this.compose.body.replace(/\n/g, '<br/>')}</p>`,
      hasRemoteImages: false,
      isUnread: false,
      isStarred: false,
      folder: 'drafts',
      labelIds: [],
      attachments: [],
      internalDate: Date.now()
    };
    this.emails.unshift(draftMsg);
    this.compose.isOpen = false;
    this.showToast(`Draft saved to ${account.customLabel}`);
  }

  async refreshContacts(query = '') {
    if (!isTauriRuntime()) return;
    try {
      this.contacts = await fetchContacts(query);
    } catch {
      // Ignore
    }
  }

  updateAccountMeta(accountId: string, customLabel: string, color: string, syncIntervalSecs: number) {
    const acc = this.accounts.find((a) => a.id === accountId);
    if (!acc) return;
    acc.customLabel = customLabel.trim() || acc.email;
    acc.color = color;
    acc.syncIntervalSecs = Math.max(5, syncIntervalSecs);
    this.showToast(`Updated ${acc.customLabel}`);
  }

  upsertConnectedAccount(account: GmailAccount) {
    const idx = this.accounts.findIndex(
      (a) => a.id === account.id || a.email.toLowerCase() === account.email.toLowerCase()
    );
    if (idx >= 0) {
      const existingOrder = this.accounts[idx].tabOrder;
      this.accounts[idx] = { ...this.accounts[idx], ...account, tabOrder: existingOrder };
    } else {
      this.accounts.push({ ...account, tabOrder: this.accounts.length });
    }

    saveAccountOrder(this.accounts.map((a) => a.id));

    if (!this.accountNavStates[account.id]) {
      this.accountNavStates[account.id] = {
        folder: 'inbox',
        selectedLabelId: null,
        selectedEmailId: null
      };
    }

    this.selectAccountTab(account.id);
    this.showToast(`Connected ${account.email}`);
  }

  reorderAccount(draggedId: string, targetIndex: number) {
    const updated = reorderAccounts(this.accounts, draggedId, targetIndex);
    this.accounts = updated;
    saveAccountOrder(updated.map((a) => a.id));
  }

  async removeAccount(accountId: string) {
    let googleRevoked = false;
    if (isTauriRuntime()) {
      const res = await removeAccountBackend(accountId);
      googleRevoked = res.google_revoked;
    }
    this.applyAccountRemovedLocally(accountId);
    if (isTauriRuntime()) {
      this.showToast(
        googleRevoked
          ? 'Account removed locally and Google OAuth access revoked'
          : 'Account removed locally (Google token already expired or offline)'
      );
    }
  }

  applyAccountRemovedLocally(accountId: string) {
    const remaining = this.accounts
      .filter((a) => a.id !== accountId)
      .map((a, idx) => ({ ...a, tabOrder: idx }));
    this.accounts = remaining;
    this.emails = this.emails.filter((e) => e.accountId !== accountId);
    this.labels = this.labels.filter((l) => l.accountId !== accountId);
    this.activeThreadMessages = this.activeThreadMessages.filter((e) => e.accountId !== accountId);
    delete this.accountNavStates[accountId];
    saveAccountOrder(remaining.map((a) => a.id));

    if (this.activeAccountId === accountId) {
      this.activeAccountId = remaining[0]?.id ?? '';
    }
  }

  hydrateFromDesktop(
    realAccounts: GmailAccount[],
    realEmails: EmailMessage[],
    realLabels: CustomLabel[] = [],
    pageMeta?: { hasMore: boolean; nextCursorDate: number | null; nextCursorId: string | null },
    persistedSettings?: AppSettings | null,
    persistedSnoozes?: Array<{ email_id: string; wake_at_utc: number }>
  ) {
    if (persistedSettings) {
      this.settings = persistedSettings;
      this.applyThemeToDocument();
    }
    if (persistedSnoozes) {
      const map: Record<string, number> = {};
      for (const s of persistedSnoozes) {
        map[s.email_id] = s.wake_at_utc;
      }
      this.snoozedEmailIds = map;
    }
    if (pageMeta) {
      this.hasMoreEmails = pageMeta.hasMore;
      this.nextCursorDate = pageMeta.nextCursorDate;
      this.nextCursorId = pageMeta.nextCursorId;
    }

    const savedOrder = loadSavedAccountOrder();
    const ordered = applySavedAccountOrder(realAccounts, savedOrder);
    this.accounts = ordered;
    this.emails = realEmails;
    this.labels = realLabels;
    this.notifications = [];
    if (savedOrder.length > 0 && ordered.length > 0) {
      saveAccountOrder(ordered.map((a) => a.id));
    }

    for (const acc of ordered) {
      if (!this.accountNavStates[acc.id]) {
        this.accountNavStates[acc.id] = {
          folder: 'inbox',
          selectedLabelId: null,
          selectedEmailId: null
        };
      }
      if (acc.status === 'needs_reconnect') {
        this.pushReconnectNotification(acc);
      }
    }

    if (ordered.length > 0 && !ordered.some((a) => a.id === this.activeAccountId)) {
      this.activeAccountId = ordered[0].id;
    }
    this.unifiedSelectedEmailId = realEmails[0]?.id ?? null;
  }

  async refreshPageForCurrentView() {
    if (!isTauriRuntime()) return;
    const accId = this.viewMode === 'account' ? this.activeAccountId : null;
    const q = this.searchQuery.trim();
    this.isSearchingBackend = q.length > 0;
    try {
      const page = q
        ? await searchEmailsBackend(q, accId, null, null, 50)
        : await fetchEmailsPage(accId, null, null, 50);
      this.emails = page.emails;
      this.hasMoreEmails = page.hasMore;
      this.nextCursorDate = page.nextCursorDate;
      this.nextCursorId = page.nextCursorId;
    } catch {
      // Keep current list on transient error
    } finally {
      this.isSearchingBackend = false;
    }
  }

  async loadMoreEmails() {
    if (!isTauriRuntime() || !this.hasMoreEmails || this.isLoadingMore) return;
    this.isLoadingMore = true;
    const accId = this.viewMode === 'account' ? this.activeAccountId : null;
    const q = this.searchQuery.trim();
    try {
      const page = q
        ? await searchEmailsBackend(q, accId, this.nextCursorDate, this.nextCursorId, 50)
        : await fetchEmailsPage(accId, this.nextCursorDate, this.nextCursorId, 50);

      const seen = new Set(this.emails.map((e) => e.id));
      const appended = page.emails.filter((e) => !seen.has(e.id));
      if (appended.length > 0) {
        this.emails = [...this.emails, ...appended];
      }
      this.hasMoreEmails = page.hasMore;
      this.nextCursorDate = page.nextCursorDate;
      this.nextCursorId = page.nextCursorId;
    } finally {
      this.isLoadingMore = false;
    }
  }

  scheduleBackendSearch(query: string) {
    this.searchQuery = query;
    if (!isTauriRuntime()) return;
    if (this.searchTimer !== null) {
      clearTimeout(this.searchTimer);
    }
    this.searchTimer = setTimeout(() => {
      void this.refreshPageForCurrentView();
      this.searchTimer = null;
    }, 200);
  }

  async loadActiveThread(email: EmailMessage | null) {
    if (!email) {
      this.activeThreadMessages = [];
      return;
    }
    if (!isTauriRuntime()) {
      this.activeThreadMessages = this.selectedThreadMessages;
      return;
    }
    try {
      const msgs = await fetchThreadMessages(email.accountId, email.threadId);
      this.activeThreadMessages = msgs.length > 0 ? msgs : [email];
      for (const m of this.activeThreadMessages) {
        if (m.bodyLoaded === false && (m.id === email.id || m.isUnread)) {
          void this.ensureEmailBodyLoaded(m.id);
        }
      }
    } catch {
      this.activeThreadMessages = [email];
    }
  }

  setEmails(realEmails: EmailMessage[]) {
    this.emails = realEmails;
    this.recomputeUnreadCounters();
  }

  /**
   * Applies incremental Gmail History API deltas in-place without reloading the entire inbox.
   */
  applySyncDelta(delta: SyncDeltaPayload) {
    if (delta.deletedEmailIds.length > 0) {
      const delSet = new Set(delta.deletedEmailIds);
      this.emails = this.emails.filter((e) => !delSet.has(e.id));
    }

    for (const incoming of delta.upsertedEmails) {
      const idx = this.emails.findIndex((e) => e.id === incoming.id);
      if (idx >= 0) {
        this.emails[idx] = incoming;
      } else {
        this.emails.unshift(incoming);
      }
    }

    const acc = this.accounts.find((a) => a.id === delta.accountId);
    if (acc) {
      acc.unreadCount = delta.unreadCount;
    }
  }

  pushReconnectNotification(account: GmailAccount) {
    const notifId = `reconnect-${account.id}`;
    if (this.notifications.some((n) => n.id === notifId && !n.read)) return;
    this.notifications.unshift({
      id: notifId,
      accountId: account.id,
      accountLabel: account.customLabel,
      title: 'Account Reconnection Needed',
      body:
        account.lastError ??
        'OAuth refresh token expired or revoked. Reconnect this account to resume sync.',
      timestamp: 'Just now',
      read: false
    });
  }

  pushNewMailNotification(evt: {
    account_id: string;
    account_label: string;
    email_id: string;
    from_name: string;
    subject: string;
  }) {
    if (!this.settings.desktop_notifications) return;
    const notifId = `mail-${evt.email_id}`;
    if (this.notifications.some((n) => n.id === notifId)) return;
    this.notifications.unshift({
      id: notifId,
      accountId: evt.account_id,
      accountLabel: evt.account_label,
      emailId: evt.email_id,
      title: evt.from_name,
      body: evt.subject,
      timestamp: 'Just now',
      read: false
    });
  }

  openNotification(item: NotificationItem) {
    item.read = true;
    this.showNotifications = false;
    this.selectAccountTab(item.accountId);
    if (item.emailId) {
      this.selectEmail(item.emailId);
    }
  }

  togglePauseSync(accountId: string) {
    const acc = this.accounts.find((a) => a.id === accountId);
    if (!acc) return;
    if (acc.status === 'paused') {
      acc.status = 'connected';
      this.showToast(`Resumed sync for ${acc.customLabel}`);
    } else if (acc.status === 'connected' || acc.status === 'syncing') {
      acc.status = 'paused';
      this.showToast(`Paused sync for ${acc.customLabel}`);
    }
  }

  async triggerSyncNow(accountId: string) {
    const acc = this.accounts.find((a) => a.id === accountId);
    if (!acc) return;

    if (isTauriRuntime()) {
      acc.status = 'syncing';
      try {
        const report = await syncAccountNow(accountId);
        const [freshAccounts, freshEmails, freshLabels] = await Promise.all([
          fetchConnectedAccounts(),
          fetchEmails(),
          fetchLabels()
        ]);
        this.accounts = applySavedAccountOrder(freshAccounts, loadSavedAccountOrder());
        this.emails = freshEmails;
        this.labels = freshLabels;
        if (report) {
          this.showToast(`Synced ${report.synced_messages} messages for ${acc.customLabel}`);
        }
      } catch (err: unknown) {
        const freshAccounts = await fetchConnectedAccounts().catch(() => this.accounts);
        this.accounts = applySavedAccountOrder(freshAccounts, loadSavedAccountOrder());
        const updated = this.accounts.find((a) => a.id === accountId);
        if (updated?.status === 'needs_reconnect') {
          this.pushReconnectNotification(updated);
        }
        const msg =
          typeof err === 'object' && err !== null && 'message' in err
            ? String((err as { message: unknown }).message)
            : String(err);
        this.showToast(msg);
      }
      return;
    }

    if (acc.status === 'needs_reconnect') {
      this.showToast(`${acc.customLabel} requires Google OAuth reconnection first`);
      return;
    }
    acc.status = 'syncing';
    setTimeout(() => {
      acc.status = 'connected';
      acc.lastSyncedAt = new Date().toISOString();
    }, 900);
    this.showToast(`Sync requested for ${acc.customLabel}`);
  }

  markAllNotificationsRead() {
    for (const n of this.notifications) {
      n.read = true;
    }
  }

  recomputeUnreadCounters() {
    for (const acc of this.accounts) {
      acc.unreadCount = this.getUnreadCountForAccount(acc.id);
    }
  }

  showToast(message: string) {
    if (this.toastTimer !== null) {
      clearTimeout(this.toastTimer);
    }
    this.toastTimer = null;
    this.toastMessage = message;
    this.toastTimer = setTimeout(() => {
      if (this.toastMessage === message) {
        this.toastMessage = null;
      }
      this.toastTimer = null;
    }, 3200);
  }
}

export const mailStore = new MailStore();
