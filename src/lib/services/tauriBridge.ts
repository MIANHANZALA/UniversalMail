import type {
  AccountConnectionStatus,
  AccountSyncDiagnostics,
  AppSettings,
  ComposeAttachment,
  ContactEntry,
  CustomLabel,
  EmailAttachment,
  EmailMessage,
  GmailAccount,
  OAuthStatus,
  SyncDeltaPayload
} from '$lib/types/mail';

declare global {
  interface Window {
    __TAURI_INTERNALS__?: unknown;
  }
}

interface RustAccountSummary {
  id: string;
  email: string;
  display_name: string;
  custom_label: string;
  color: string;
  tab_order: number;
  status: AccountConnectionStatus;
  unread_count: number;
  last_error: string | null;
  sync_interval_secs: number;
  last_synced_at: string | null;
}

interface RustAttachmentDto {
  id: string;
  gmail_attachment_id: string;
  filename: string;
  mime_type: string;
  size_bytes: number;
  is_inline: boolean;
}

interface RustEmailDto {
  id: string;
  gmail_message_id: string;
  account_id: string;
  thread_id: string;
  from_name: string;
  from_email: string;
  to: string[];
  cc: string[];
  subject: string;
  snippet: string;
  body_text: string;
  body_html_sanitized: string;
  has_remote_images: boolean;
  is_unread: boolean;
  is_starred: boolean;
  folder: EmailMessage['folder'];
  label_ids: string[];
  attachments: RustAttachmentDto[];
  internal_date: number;
  size_estimate: number;
  body_loaded?: boolean;
}

interface RustLabelDto {
  id: string;
  account_id: string;
  gmail_label_id: string;
  name: string;
  color: string;
  unread_count: number;
}

interface RustContactDto {
  email: string;
  display_name: string;
  interaction_count: number;
}

export interface SyncReportDto {
  account_id: string;
  synced_messages: number;
  unread_count: number;
  total_messages: number;
  used_history_api: boolean;
}

export interface NewMailEventPayload {
  account_id: string;
  account_label: string;
  email_id: string;
  from_name: string;
  subject: string;
}

interface RustSyncDeltaEvent {
  account_id: string;
  upserted_emails: RustEmailDto[];
  deleted_email_ids: string[];
  unread_count: number;
}

export function mapAccountSummary(raw: RustAccountSummary): GmailAccount {
  return {
    id: raw.id,
    email: raw.email,
    displayName: raw.display_name,
    customLabel: raw.custom_label,
    color: raw.color,
    tabOrder: raw.tab_order,
    status: raw.status,
    unreadCount: raw.unread_count,
    lastError: raw.last_error,
    syncIntervalSecs: raw.sync_interval_secs,
    lastSyncedAt: raw.last_synced_at
  };
}

function mapAttachment(raw: RustAttachmentDto): EmailAttachment {
  return {
    id: raw.id,
    gmailAttachmentId: raw.gmail_attachment_id,
    filename: raw.filename,
    mimeType: raw.mime_type,
    sizeBytes: raw.size_bytes,
    isInline: raw.is_inline
  };
}

function mapEmail(raw: RustEmailDto): EmailMessage {
  const validFolder: EmailMessage['folder'] = ['inbox', 'sent', 'drafts', 'archive', 'spam', 'trash'].includes(
    raw.folder
  )
    ? raw.folder
    : 'archive';

  return {
    id: raw.id,
    gmailMessageId: raw.gmail_message_id,
    accountId: raw.account_id,
    threadId: raw.thread_id,
    fromName: raw.from_name,
    fromEmail: raw.from_email,
    to: raw.to,
    cc: raw.cc,
    subject: raw.subject,
    snippet: raw.snippet,
    bodyText: raw.body_text,
    bodyHtmlSanitized: raw.body_html_sanitized,
    hasRemoteImages: raw.has_remote_images,
    isUnread: raw.is_unread,
    isStarred: raw.is_starred,
    folder: validFolder,
    labelIds: raw.label_ids,
    attachments: raw.attachments.map(mapAttachment),
    internalDate: raw.internal_date,
    sizeEstimate: raw.size_estimate,
    bodyLoaded: raw.body_loaded ?? true
  };
}

export function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && typeof window.__TAURI_INTERNALS__ !== 'undefined';
}

export async function fetchOAuthStatus(): Promise<OAuthStatus> {
  if (isTauriRuntime()) {
    const { invoke } = await import('@tauri-apps/api/core');
    return invoke<OAuthStatus>('get_oauth_status');
  }
  return {
    configured: true,
    project_id: 'your-google-cloud-project-id',
    client_id_preview: 'desktop-pkce...googleusercontent.com',
    scopes: ['https://www.googleapis.com/auth/gmail.modify'],
    external_testing_notice:
      'Google OAuth apps in External Testing mode expire refresh tokens after 7 days. Reconnect smoothly when prompted until Production verification is complete.',
    config_path_hint: 'credentials/google-oauth.json'
  };
}

export async function fetchConnectedAccounts(): Promise<GmailAccount[]> {
  if (!isTauriRuntime()) return [];
  const { invoke } = await import('@tauri-apps/api/core');
  const raw = await invoke<RustAccountSummary[]>('list_accounts');
  return raw.map(mapAccountSummary);
}

export async function fetchEmails(accountId?: string, limit = 200): Promise<EmailMessage[]> {
  if (!isTauriRuntime()) return [];
  const { invoke } = await import('@tauri-apps/api/core');
  const raw = await invoke<RustEmailDto[]>('list_emails', {
    accountId: accountId ?? null,
    limit
  });
  return raw.map(mapEmail);
}

export interface EmailBodyPayload {
  id: string;
  bodyText: string;
  bodyHtmlSanitized: string;
  hasRemoteImages: boolean;
}

export interface EmailPagePayload {
  emails: EmailMessage[];
  hasMore: boolean;
  nextCursorDate: number | null;
  nextCursorId: string | null;
}

export async function fetchEmailsPage(
  accountId?: string | null,
  beforeDate?: number | null,
  beforeId?: string | null,
  limit = 50
): Promise<EmailPagePayload> {
  if (!isTauriRuntime()) {
    return { emails: [], hasMore: false, nextCursorDate: null, nextCursorId: null };
  }
  const { invoke } = await import('@tauri-apps/api/core');
  const raw = await invoke<{
    emails: RustEmailDto[];
    has_more: boolean;
    next_cursor_date: number | null;
    next_cursor_id: string | null;
  }>('list_emails_page', {
    accountId: accountId ?? null,
    beforeDate: beforeDate ?? null,
    beforeId: beforeId ?? null,
    limit
  });
  return {
    emails: raw.emails.map(mapEmail),
    hasMore: raw.has_more,
    nextCursorDate: raw.next_cursor_date,
    nextCursorId: raw.next_cursor_id
  };
}

export async function searchEmailsBackend(
  query: string,
  accountId?: string | null,
  beforeDate?: number | null,
  beforeId?: string | null,
  limit = 50
): Promise<EmailPagePayload> {
  if (!isTauriRuntime()) {
    return { emails: [], hasMore: false, nextCursorDate: null, nextCursorId: null };
  }
  const { invoke } = await import('@tauri-apps/api/core');
  const raw = await invoke<{
    emails: RustEmailDto[];
    has_more: boolean;
    next_cursor_date: number | null;
    next_cursor_id: string | null;
  }>('search_emails', {
    query,
    accountId: accountId ?? null,
    beforeDate: beforeDate ?? null,
    beforeId: beforeId ?? null,
    limit
  });
  return {
    emails: raw.emails.map(mapEmail),
    hasMore: raw.has_more,
    nextCursorDate: raw.next_cursor_date,
    nextCursorId: raw.next_cursor_id
  };
}

export async function fetchThreadMessages(
  accountId: string,
  threadId: string
): Promise<EmailMessage[]> {
  if (!isTauriRuntime()) return [];
  const { invoke } = await import('@tauri-apps/api/core');
  const raw = await invoke<RustEmailDto[]>('list_thread_messages', { accountId, threadId });
  return raw.map(mapEmail);
}

export async function fetchEmailBody(emailId: string): Promise<EmailBodyPayload | null> {
  if (!isTauriRuntime()) return null;
  const { invoke } = await import('@tauri-apps/api/core');
  const raw = await invoke<{
    id: string;
    body_text: string;
    body_html_sanitized: string;
    has_remote_images: boolean;
  } | null>('get_email_body', { emailId });
  if (!raw) return null;
  return {
    id: raw.id,
    bodyText: raw.body_text,
    bodyHtmlSanitized: raw.body_html_sanitized,
    hasRemoteImages: raw.has_remote_images
  };
}

export async function fetchLabels(accountId?: string): Promise<CustomLabel[]> {
  if (!isTauriRuntime()) return [];
  const { invoke } = await import('@tauri-apps/api/core');
  const raw = await invoke<RustLabelDto[]>('list_labels', { accountId: accountId ?? null });
  return raw.map((l) => ({
    id: l.id,
    accountId: l.account_id,
    gmailLabelId: l.gmail_label_id,
    name: l.name,
    color: l.color,
    unreadCount: l.unread_count
  }));
}

export async function fetchContacts(query = ''): Promise<ContactEntry[]> {
  if (!isTauriRuntime()) return [];
  const { invoke } = await import('@tauri-apps/api/core');
  const raw = await invoke<RustContactDto[]>('list_contacts', { query, limit: 25 });
  return raw.map((c) => ({
    email: c.email,
    displayName: c.display_name,
    interactionCount: c.interaction_count
  }));
}

export async function sendEmailViaBackend(payload: {
  accountId: string;
  fromEmail: string;
  fromName: string;
  to: string[];
  cc: string[];
  bcc: string[];
  subject: string;
  bodyText: string;
  bodyHtml?: string;
  inReplyTo?: string | null;
  threadId?: string | null;
  attachments: ComposeAttachment[];
}) {
  const { invoke } = await import('@tauri-apps/api/core');
  return invoke('send_email', {
    request: {
      account_id: payload.accountId,
      from_email: payload.fromEmail,
      from_name: payload.fromName,
      to: payload.to,
      cc: payload.cc,
      bcc: payload.bcc,
      subject: payload.subject,
      body_text: payload.bodyText,
      body_html: payload.bodyHtml ?? null,
      in_reply_to: payload.inReplyTo ?? null,
      thread_id: payload.threadId ?? null,
      attachments: payload.attachments.map((a) => ({
        filename: a.filename,
        mime_type: a.mimeType,
        data_base64: a.dataBase64
      }))
    }
  });
}

export async function saveDraftViaBackend(
  payload: {
    accountId: string;
    fromEmail: string;
    fromName: string;
    to: string[];
    cc: string[];
    bcc: string[];
    subject: string;
    bodyText: string;
  },
  gmailDraftId?: string | null
): Promise<{ id: string }> {
  const { invoke } = await import('@tauri-apps/api/core');
  return invoke<{ id: string }>('save_draft', {
    request: {
      account_id: payload.accountId,
      from_email: payload.fromEmail,
      from_name: payload.fromName,
      to: payload.to,
      cc: payload.cc,
      bcc: payload.bcc,
      subject: payload.subject,
      body_text: payload.bodyText,
      attachments: []
    },
    gmailDraftId: gmailDraftId ?? null
  });
}

export async function modifyEmailLabelsBackend(
  accountId: string,
  gmailMessageId: string,
  addLabels: string[],
  removeLabels: string[]
): Promise<void> {
  if (!isTauriRuntime()) return;
  const { invoke } = await import('@tauri-apps/api/core');
  await invoke('modify_email_labels', { accountId, gmailMessageId, addLabels, removeLabels });
}

export async function batchModifyEmailsBackend(
  accountId: string,
  gmailMessageIds: string[],
  addLabels: string[],
  removeLabels: string[]
): Promise<void> {
  if (!isTauriRuntime()) return;
  const { invoke } = await import('@tauri-apps/api/core');
  await invoke('batch_modify_emails', { accountId, gmailMessageIds, addLabels, removeLabels });
}

export async function trashEmailBackend(accountId: string, gmailMessageId: string): Promise<void> {
  if (!isTauriRuntime()) return;
  const { invoke } = await import('@tauri-apps/api/core');
  await invoke('trash_email', { accountId, gmailMessageId });
}

export async function untrashEmailBackend(accountId: string, gmailMessageId: string): Promise<void> {
  if (!isTauriRuntime()) return;
  const { invoke } = await import('@tauri-apps/api/core');
  await invoke('untrash_email', { accountId, gmailMessageId });
}

export async function deleteEmailPermanentlyBackend(
  accountId: string,
  gmailMessageId: string
): Promise<void> {
  if (!isTauriRuntime()) return;
  const { invoke } = await import('@tauri-apps/api/core');
  await invoke('delete_email_permanently', { accountId, gmailMessageId });
}

export async function saveAttachmentAsBackend(payload: {
  accountId: string;
  gmailMessageId: string;
  gmailAttachmentId: string;
  filename: string;
  mimeType: string;
}): Promise<{ saved_path: string | null; size_bytes: number; sha256: string; cancelled: boolean }> {
  const { invoke } = await import('@tauri-apps/api/core');
  return invoke('save_attachment_as', {
    accountId: payload.accountId,
    gmailMessageId: payload.gmailMessageId,
    gmailAttachmentId: payload.gmailAttachmentId,
    filename: payload.filename,
    mimeType: payload.mimeType
  });
}

export async function downloadAttachmentBackend(
  accountId: string,
  gmailMessageId: string,
  gmailAttachmentId: string,
  localAttachmentId: string
): Promise<{ local_path: string; size_bytes: number; sha256: string }> {
  const { invoke } = await import('@tauri-apps/api/core');
  return invoke('download_attachment', {
    accountId,
    gmailMessageId,
    gmailAttachmentId,
    localAttachmentId
  });
}

export async function syncAccountNow(accountId: string): Promise<SyncReportDto | null> {
  if (!isTauriRuntime()) return null;
  const { invoke } = await import('@tauri-apps/api/core');
  return invoke<SyncReportDto>('sync_account_now', { accountId });
}

export async function syncAllAccounts(): Promise<GmailAccount[]> {
  if (!isTauriRuntime()) return [];
  const { invoke } = await import('@tauri-apps/api/core');
  const raw = await invoke<RustAccountSummary[]>('sync_all_accounts');
  return raw.map(mapAccountSummary);
}

export type OAuthTriggerResult =
  | { ok: true; account: GmailAccount }
  | { ok: false; code: string; message: string };

export async function triggerGoogleOAuth(): Promise<OAuthTriggerResult> {
  if (isTauriRuntime()) {
    try {
      const { invoke } = await import('@tauri-apps/api/core');
      const raw = await invoke<RustAccountSummary>('start_google_oauth');
      return { ok: true, account: mapAccountSummary(raw) };
    } catch (err: unknown) {
      if (typeof err === 'object' && err !== null && 'code' in err && 'message' in err) {
        return {
          ok: false,
          code: String((err as { code: unknown }).code),
          message: String((err as { message: unknown }).message)
        };
      }
      return { ok: false, code: 'AUTH_ERROR', message: String(err) };
    }
  }

  return {
    ok: false,
    code: 'RUNTIME_REQUIRED',
    message:
      'Google OAuth loopback authentication requires the native Tauri 2 Rust desktop runtime.'
  };
}

export async function fetchSettingsFromBackend(): Promise<AppSettings | null> {
  if (!isTauriRuntime()) return null;
  const { invoke } = await import('@tauri-apps/api/core');
  return invoke<AppSettings>('get_settings');
}

export async function saveSettingsToBackend(settings: AppSettings): Promise<AppSettings> {
  if (isTauriRuntime()) {
    const { invoke } = await import('@tauri-apps/api/core');
    return invoke<AppSettings>('update_settings', { newSettings: settings });
  }
  return settings;
}

export async function removeAccountBackend(
  accountId: string
): Promise<{ account_id: string; removed: boolean; google_revoked: boolean }> {
  if (!isTauriRuntime()) {
    return { account_id: accountId, removed: true, google_revoked: false };
  }
  const { invoke } = await import('@tauri-apps/api/core');
  return invoke('remove_account', { accountId });
}

export async function snoozeEmailBackend(payload: {
  accountId: string;
  emailId: string;
  gmailMessageId: string;
  wakeAtUtc: number;
  wasUnread: boolean;
}): Promise<void> {
  if (!isTauriRuntime()) return;
  const { invoke } = await import('@tauri-apps/api/core');
  await invoke('snooze_email', {
    accountId: payload.accountId,
    emailId: payload.emailId,
    gmailMessageId: payload.gmailMessageId,
    wakeAtUtc: payload.wakeAtUtc,
    wasUnread: payload.wasUnread
  });
}

export async function unsnoozeEmailBackend(
  accountId: string,
  emailId: string,
  gmailMessageId: string
): Promise<void> {
  if (!isTauriRuntime()) return;
  const { invoke } = await import('@tauri-apps/api/core');
  await invoke('unsnooze_email', { accountId, emailId, gmailMessageId });
}

export async function fetchSnoozedEmails(): Promise<
  Array<{ email_id: string; account_id: string; wake_at_utc: number }>
> {
  if (!isTauriRuntime()) return [];
  const { invoke } = await import('@tauri-apps/api/core');
  return invoke('list_snoozed_emails');
}

export async function setActiveSyncContext(
  activeAccountId: string | null,
  windowFocused: boolean
): Promise<void> {
  if (!isTauriRuntime()) return;
  const { invoke } = await import('@tauri-apps/api/core');
  await invoke('set_active_sync_context', {
    activeAccountId,
    windowFocused
  }).catch(() => {});
}

export async function fetchSyncDiagnostics(): Promise<AccountSyncDiagnostics[]> {
  if (!isTauriRuntime()) return [];
  const { invoke } = await import('@tauri-apps/api/core');
  return invoke<AccountSyncDiagnostics[]>('list_sync_diagnostics');
}

export async function listenDesktopSyncEvents(
  onAccountUpdated: (account: GmailAccount) => void,
  onSyncDelta: (delta: SyncDeltaPayload) => void,
  onNewMail: (evt: NewMailEventPayload) => void,
  onAccountRemoved?: (accountId: string) => void,
  onSnoozeWoke?: (emailId: string) => void
): Promise<() => void> {
  if (!isTauriRuntime()) return () => {};
  const { listen } = await import('@tauri-apps/api/event');
  const unlistenAcc = await listen<RustAccountSummary>('universalmail://account-updated', (e) => {
    onAccountUpdated(mapAccountSummary(e.payload));
  });
  const unlistenDelta = await listen<RustSyncDeltaEvent>('universalmail://sync-delta', (e) => {
    onSyncDelta({
      accountId: e.payload.account_id,
      upsertedEmails: e.payload.upserted_emails.map(mapEmail),
      deletedEmailIds: e.payload.deleted_email_ids,
      unreadCount: e.payload.unread_count
    });
  });
  const unlistenMail = await listen<NewMailEventPayload>('universalmail://new-mail', (e) => {
    onNewMail(e.payload);
  });
  const unlistenRemoved = await listen<string>('universalmail://account-removed', (e) => {
    onAccountRemoved?.(e.payload);
  });
  const unlistenSnooze = await listen<string>('universalmail://snooze-woke', (e) => {
    onSnoozeWoke?.(e.payload);
  });
  return () => {
    unlistenAcc();
    unlistenDelta();
    unlistenMail();
    unlistenRemoved();
    unlistenSnooze();
  };
}
