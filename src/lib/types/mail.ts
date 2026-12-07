export type AccountConnectionStatus =
  | 'connected'
  | 'syncing'
  | 'needs_reconnect'
  | 'offline'
  | 'error'
  | 'paused';

export type MailboxFolder =
  | 'unified'
  | 'all'
  | 'inbox'
  | 'starred'
  | 'important'
  | 'snoozed'
  | 'sent'
  | 'drafts'
  | 'archive'
  | 'spam'
  | 'trash'
  | 'cat_primary'
  | 'cat_social'
  | 'cat_promotions'
  | 'cat_updates'
  | 'cat_forums';

export interface CustomLabel {
  id: string;
  accountId: string;
  gmailLabelId?: string;
  name: string;
  color: string;
  unreadCount: number;
}

export interface GmailAccount {
  id: string;
  email: string;
  displayName: string;
  customLabel: string;
  color: string;
  tabOrder: number;
  status: AccountConnectionStatus;
  unreadCount: number;
  lastError: string | null;
  syncIntervalSecs: number;
  lastSyncedAt: string | null;
}

export interface EmailAttachment {
  id: string;
  gmailAttachmentId?: string;
  filename: string;
  mimeType: string;
  sizeBytes: number;
  isInline: boolean;
}

export interface EmailMessage {
  id: string;
  gmailMessageId?: string;
  accountId: string;
  threadId: string;
  fromName: string;
  fromEmail: string;
  to: string[];
  cc: string[];
  subject: string;
  snippet: string;
  bodyText: string;
  bodyHtmlSanitized: string;
  hasRemoteImages: boolean;
  isUnread: boolean;
  isStarred: boolean;
  folder: 'inbox' | 'sent' | 'drafts' | 'archive' | 'spam' | 'trash';
  labelIds: string[];
  attachments: EmailAttachment[];
  internalDate: number; // Unix ms
  sizeEstimate?: number;
  bodyLoaded?: boolean;
}

export interface ContactEntry {
  email: string;
  displayName: string;
  interactionCount: number;
}

export interface UnifiedFilters {
  accountId: string | 'all';
  unreadOnly: boolean;
  starredOnly: boolean;
  hasAttachmentsOnly: boolean;
  dateRange: 'any' | 'today' | '7d' | '30d';
}

export interface AccountNavState {
  folder: Exclude<MailboxFolder, 'unified'>;
  selectedLabelId: string | null;
  selectedEmailId: string | null;
}

export interface ComposeAttachment {
  filename: string;
  mimeType: string;
  sizeBytes: number;
  dataBase64: string;
}

export interface ComposeState {
  isOpen: boolean;
  mode: 'new' | 'reply' | 'reply_all' | 'forward';
  fromAccountId: string;
  originatingAccountId: string | null;
  to: string;
  cc: string;
  bcc: string;
  subject: string;
  body: string;
  replyToEmailId: string | null;
  threadId: string | null;
  gmailDraftId: string | null;
  attachments: ComposeAttachment[];
}

export interface OAuthStatus {
  configured: boolean;
  project_id: string | null;
  client_id_preview: string | null;
  scopes: string[];
  external_testing_notice: string;
  config_path_hint: string;
}

export type ThemePreference = 'dark' | 'light' | 'system';
export type SyncProfile = 'fast' | 'balanced' | 'battery' | 'custom';

export interface AppSettings {
  theme: ThemePreference;
  sync_profile: SyncProfile;
  default_sync_interval_secs: number;
  max_sync_concurrency: number;
  background_sync_enabled: boolean;
  auto_retry_enabled: boolean;
  block_remote_images: boolean;
  desktop_notifications: boolean;
  compact_density: boolean;
  confirm_before_delete: boolean;
  signature: string;
  default_reply_mode: 'reply' | 'reply_all';
  default_send_account_id: string | null;
}

export interface AccountSyncDiagnostics {
  account_id: string;
  email: string;
  custom_label: string;
  status: string;
  unread_count: number;
  last_history_id: string | null;
  last_sync_completed_at: string | null;
  consecutive_failures: number;
  next_retry_at: number | null;
  last_error: string | null;
}

export interface SyncDeltaPayload {
  accountId: string;
  upsertedEmails: EmailMessage[];
  deletedEmailIds: string[];
  unreadCount: number;
}

export interface NotificationItem {
  id: string;
  accountId: string;
  accountLabel: string;
  emailId?: string;
  title: string;
  body: string;
  timestamp: string;
  read: boolean;
}
