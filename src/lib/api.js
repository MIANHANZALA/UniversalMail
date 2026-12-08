import { invoke } from '@tauri-apps/api/core';

let csrfToken = '';

export function setCsrfToken(token) {
  csrfToken = token || '';
}

export function isTauri() {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

async function request(path, options = {}) {
  const method = (options.method || 'GET').toUpperCase();
  const headers = { ...(options.headers || {}) };
  if (['POST', 'PUT', 'PATCH', 'DELETE'].includes(method)) {
    headers['Content-Type'] = 'application/json';
    if (csrfToken) headers['X-UMail-CSRF'] = csrfToken;
  }

  const res = await fetch(path, {
    ...options,
    method,
    headers,
    credentials: 'same-origin'
  });

  const text = await res.text();
  let data = {};
  try {
    data = text ? JSON.parse(text) : {};
  } catch {
    data = { raw: text };
  }

  if (!res.ok) {
    const err = new Error(data.error || `HTTP ${res.status}`);
    err.status = res.status;
    err.data = data;
    throw err;
  }
  return data;
}

function call(cmd, args, httpFn) {
  if (isTauri()) {
    return invoke(cmd, args);
  }
  return httpFn();
}

export const api = {
  session: () => call('cmd_session', {}, () => request('/api/session')),
  unlock: (pin) => call('cmd_unlock', { pin }, () => request('/api/unlock', { method: 'POST', body: JSON.stringify({ pin }) })),
  lock: () => call('cmd_lock', {}, () => request('/api/lock', { method: 'POST', body: '{}' })),
  bootstrap: () => call('cmd_bootstrap', {}, () => request('/api/bootstrap')),
  detectProvider: (email) =>
    call('cmd_detect_provider', { email }, () => request(`/api/providers/detect?email=${encodeURIComponent(email)}`)),
  testConnection: (payload) =>
    call('cmd_test_connection', { payload }, () =>
      request('/api/accounts/test', { method: 'POST', body: JSON.stringify(payload) })
    ),
  saveOAuthClient: (payload) =>
    call('cmd_save_oauth_client', { payload }, () =>
      request('/api/oauth-client', { method: 'POST', body: JSON.stringify(payload) })
    ),
  connectAccount: (payload) =>
    call('cmd_connect_account', { payload }, () =>
      request('/api/accounts', { method: 'POST', body: JSON.stringify(payload) })
    ),
  connectOAuth: (payload) =>
    call('cmd_connect_oauth', { payload }, () =>
      request('/api/accounts/oauth', { method: 'POST', body: JSON.stringify(payload) })
    ),
  connectBatch: (items) =>
    call('cmd_connect_batch', { items }, () =>
      request('/api/accounts/batch', { method: 'POST', body: JSON.stringify({ items }) })
    ),
  updateAccount: (id, patch) =>
    call('cmd_update_account', { id, patch }, () =>
      request(`/api/accounts/${encodeURIComponent(id)}`, { method: 'PATCH', body: JSON.stringify(patch) })
    ),
  deleteAccount: (id) =>
    call('cmd_delete_account', { id }, () =>
      request(`/api/accounts/${encodeURIComponent(id)}`, { method: 'DELETE' })
    ),
  reorderAccounts: (orderedIds) =>
    call('cmd_reorder_accounts', { orderedIds }, () =>
      request('/api/accounts/reorder', { method: 'POST', body: JSON.stringify({ orderedIds }) })
    ),
  syncAccount: (id) =>
    call('cmd_sync_account', { id }, () =>
      request(`/api/accounts/${encodeURIComponent(id)}/sync`, { method: 'POST', body: '{}' })
    ),
  syncAll: () => call('cmd_sync_all', {}, () => request('/api/sync-all', { method: 'POST', body: '{}' })),
  queryMessages: (params) =>
    call('cmd_query_messages', { params }, () => {
      const qs = new URLSearchParams();
      for (const [k, v] of Object.entries(params)) {
        if (v !== undefined && v !== null && v !== '') qs.set(k, String(v));
      }
      return request(`/api/messages?${qs.toString()}`);
    }),
  getThread: (threadKey, loadImages = false) =>
    call('cmd_get_thread', { threadKey, loadImages }, () =>
      request(`/api/threads/${encodeURIComponent(threadKey)}?loadImages=${loadImages ? '1' : '0'}`)
    ),
  messageAction: (messageIds, action, snoozeHours = 4) =>
    call('cmd_message_action', { messageIds, action, snoozeHours }, () =>
      request('/api/messages/action', {
        method: 'POST',
        body: JSON.stringify({ messageIds, action, snoozeHours })
      })
    ),
  trustSender: (email) =>
    call('cmd_trust_sender', { email }, () =>
      request('/api/trusted-senders', { method: 'POST', body: JSON.stringify({ email }) })
    ),
  attachmentUrl: (id) => `/api/attachments/${encodeURIComponent(id)}`,
  saveAttachment: (id) => invoke('cmd_save_attachment', { id }),
  sendEmail: (payload) =>
    call('cmd_send_email', { payload }, () =>
      request('/api/send', { method: 'POST', body: JSON.stringify(payload) })
    ),
  saveDraft: (payload) =>
    call('cmd_save_draft', { payload }, () =>
      request('/api/drafts', { method: 'POST', body: JSON.stringify(payload) })
    ),
  contacts: (q = '') =>
    call('cmd_contacts', { q }, () => request(`/api/contacts?q=${encodeURIComponent(q)}`)),
  saveSettings: (patch) =>
    call('cmd_save_settings', { patch }, () =>
      request('/api/settings', { method: 'POST', body: JSON.stringify(patch) })
    ),
  loadDemo: () => call('cmd_load_demo', {}, () => request('/api/demo/load', { method: 'POST', body: '{}' })),
  clearDemo: () => call('cmd_clear_demo', {}, () => request('/api/demo/clear', { method: 'POST', body: '{}' })),

  // Unified Calendar (2-way native Rust)
  queryCalendarEvents: (startMs, endMs, accountId = null) =>
    call('cmd_query_calendar_events', { startMs, endMs, accountId }, () => Promise.resolve([])),
  syncCalendars: (accountId = null, startMs = null, endMs = null) =>
    call('cmd_sync_calendars', { accountId, startMs, endMs }, () => Promise.resolve([])),
  createCalendarEvent: (payload) =>
    call('cmd_create_calendar_event', { payload }, () => Promise.reject(new Error('Desktop app required'))),
  updateCalendarEvent: (eventId, payload) =>
    call('cmd_update_calendar_event', { eventId, payload }, () => Promise.reject(new Error('Desktop app required'))),
  deleteCalendarEvent: (eventId) =>
    call('cmd_delete_calendar_event', { eventId }, () => Promise.reject(new Error('Desktop app required'))),
  rsvpCalendarEvent: (eventId, response) =>
    call('cmd_rsvp_calendar_event', { eventId, response }, () => Promise.reject(new Error('Desktop app required'))),
  connectCalendarOAuth: (accountId) =>
    call('cmd_connect_calendar_oauth', { accountId }, () => Promise.reject(new Error('Desktop app required'))),
  importIcsAttachment: (attachmentId, accountId = null) =>
    call('cmd_import_ics_attachment', { attachmentId, accountId }, () => Promise.reject(new Error('Desktop app required'))),

  // Productivity Pack: VIP Split Inbox, Unsubscribe, Follow-Up Radar, Snippets, Scheduled Send, Vault Backup
  toggleVip: (email) => call('cmd_toggle_vip', { email }, () => Promise.resolve({ ok: true, isVip: false })),
  setCategory: (messageIds, category) =>
    call('cmd_set_category', { messageIds, category }, () => Promise.resolve({ ok: true })),
  unsubscribe: (url, mailto, accountId) =>
    call('cmd_unsubscribe', { url, mailto, accountId }, () => Promise.reject(new Error('Desktop app required'))),
  createFollowUp: (accountId, threadKey, subject, recipient, days) =>
    call('cmd_create_follow_up', { accountId, threadKey, subject, recipient, days }, () => Promise.resolve(null)),
  listFollowUps: () => call('cmd_list_follow_ups', {}, () => Promise.resolve([])),
  cancelFollowUp: (id) => call('cmd_cancel_follow_up', { id }, () => Promise.resolve({ ok: true })),
  listSnippets: () => call('cmd_list_snippets', {}, () => Promise.resolve([])),
  upsertSnippet: (shortcut, title, body) =>
    call('cmd_upsert_snippet', { shortcut, title, body }, () => Promise.resolve(null)),
  deleteSnippet: (id) => call('cmd_delete_snippet', { id }, () => Promise.resolve({ ok: true })),
  scheduleSend: (payload, sendAt) =>
    call('cmd_schedule_send', { payload, sendAt }, () => Promise.reject(new Error('Desktop app required'))),
  listScheduledSends: () => call('cmd_list_scheduled_sends', {}, () => Promise.resolve([])),
  cancelScheduledSend: (id) => call('cmd_cancel_scheduled_send', { id }, () => Promise.resolve({ ok: true })),
  exportVaultBackup: () =>
    call('cmd_export_vault_backup', {}, () => Promise.reject(new Error('Desktop app required'))),

  // Labels & Auto-Filter Rules
  listLabels: () => call('cmd_list_labels', {}, () => Promise.resolve([])),
  createLabel: (name, color) => call('cmd_create_label', { name, color }, () => Promise.resolve(null)),
  deleteLabel: (id) => call('cmd_delete_label', { id }, () => Promise.resolve({ ok: true })),
  toggleMessageLabel: (messageId, labelId) =>
    call('cmd_toggle_message_label', { messageId, labelId }, () => Promise.resolve({ ok: true, labelIds: [] })),
  getMessageLabels: (messageId) => call('cmd_get_message_labels', { messageId }, () => Promise.resolve([])),
  listRules: () => call('cmd_list_rules', {}, () => Promise.resolve([])),
  createRule: (payload) => call('cmd_create_rule', payload, () => Promise.resolve(null)),
  deleteRule: (id) => call('cmd_delete_rule', { id }, () => Promise.resolve({ ok: true })),
  runRulesNow: () => call('cmd_run_rules_now', {}, () => Promise.resolve({ ok: true, affected: 0 })),
  setZoom: (factor) => call('cmd_set_zoom', { factor }, () => Promise.resolve({ ok: true, factor })),
  openExternal: (url) =>
    call('cmd_open_external_url', { url }, () => {
      window.open(url, '_blank', 'noopener,noreferrer');
      return Promise.resolve({ ok: true });
    })
};
