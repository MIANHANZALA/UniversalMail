import type { EmailMessage } from '$lib/types/mail';

export function formatRelativeDate(timestampMs: number, nowMs: number = Date.now()): string {
  const date = new Date(timestampMs);
  const now = new Date(nowMs);
  const diffMs = nowMs - timestampMs;
  const diffMins = Math.floor(diffMs / 60000);

  if (diffMins < 1) return 'Just now';
  if (diffMins < 60 && date.toDateString() === now.toDateString()) {
    return `${diffMins}m ago`;
  }
  if (date.toDateString() === now.toDateString()) {
    return date.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
  }
  const yesterday = new Date(nowMs - 86400000);
  if (date.toDateString() === yesterday.toDateString()) {
    return 'Yesterday';
  }
  if (date.getFullYear() === now.getFullYear()) {
    return date.toLocaleDateString([], { month: 'short', day: 'numeric' });
  }
  return date.toLocaleDateString([], { year: 'numeric', month: 'short', day: 'numeric' });
}

export function formatFullDate(timestampMs: number): string {
  return new Date(timestampMs).toLocaleString([], {
    weekday: 'short',
    month: 'short',
    day: 'numeric',
    year: 'numeric',
    hour: '2-digit',
    minute: '2-digit'
  });
}

export function formatFileSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

export function getInitials(name: string): string {
  const parts = name.trim().split(/\s+/).filter(Boolean);
  if (parts.length === 0) return '?';
  if (parts.length === 1) return parts[0].slice(0, 2).toUpperCase();
  return (parts[0][0] + parts[parts.length - 1][0]).toUpperCase();
}

export interface ParsedSearchQuery {
  freeText: string[];
  from?: string;
  to?: string;
  subject?: string;
  filename?: string;
  label?: string;
  inFolder?: string;
  after?: string;
  before?: string;
  newerThan?: string;
  olderThan?: string;
  larger?: string;
  smaller?: string;
  hasAttachment: boolean;
  isUnread: boolean;
  isRead: boolean;
  isStarred: boolean;
  isImportant: boolean;
}

function parseRelativeDurationMs(spec: string): number | null {
  const m = /^(\d+)([dmyh])$/i.exec(spec.trim());
  if (!m) return null;
  const qty = Number(m[1]);
  const unit = m[2].toLowerCase();
  if (unit === 'h') return qty * 3_600_000;
  if (unit === 'd') return qty * 86_400_000;
  if (unit === 'm') return qty * 30 * 86_400_000;
  if (unit === 'y') return qty * 365 * 86_400_000;
  return null;
}

function parseByteSize(spec: string): number | null {
  const m = /^(\d+)([kmg]?b?)?$/i.exec(spec.trim());
  if (!m) return null;
  const n = Number(m[1]);
  const unit = (m[2] ?? '').toLowerCase();
  if (unit.startsWith('k')) return n * 1024;
  if (unit.startsWith('m')) return n * 1024 * 1024;
  if (unit.startsWith('g')) return n * 1024 * 1024 * 1024;
  return n;
}

export function parseGmailSearchQuery(raw: string): ParsedSearchQuery {
  const parsed: ParsedSearchQuery = {
    freeText: [],
    hasAttachment: false,
    isUnread: false,
    isRead: false,
    isStarred: false,
    isImportant: false
  };

  for (const token of raw.trim().split(/\s+/).filter(Boolean)) {
    const lower = token.toLowerCase();
    if (lower.startsWith('from:')) {
      parsed.from = lower.slice(5);
    } else if (lower.startsWith('to:')) {
      parsed.to = lower.slice(3);
    } else if (lower.startsWith('subject:')) {
      parsed.subject = lower.slice(8);
    } else if (lower.startsWith('filename:')) {
      parsed.filename = lower.slice(9);
    } else if (lower.startsWith('label:')) {
      parsed.label = lower.slice(6);
    } else if (lower.startsWith('in:')) {
      parsed.inFolder = lower.slice(3);
    } else if (lower.startsWith('after:')) {
      parsed.after = lower.slice(6);
    } else if (lower.startsWith('before:')) {
      parsed.before = lower.slice(7);
    } else if (lower.startsWith('newer_than:')) {
      parsed.newerThan = lower.slice(11);
    } else if (lower.startsWith('older_than:')) {
      parsed.olderThan = lower.slice(11);
    } else if (lower.startsWith('larger:')) {
      parsed.larger = lower.slice(7);
    } else if (lower.startsWith('smaller:')) {
      parsed.smaller = lower.slice(8);
    } else if (lower === 'has:attachment') {
      parsed.hasAttachment = true;
    } else if (lower === 'is:unread') {
      parsed.isUnread = true;
    } else if (lower === 'is:read') {
      parsed.isRead = true;
    } else if (lower === 'is:starred') {
      parsed.isStarred = true;
    } else if (lower === 'is:important') {
      parsed.isImportant = true;
    } else {
      parsed.freeText.push(lower);
    }
  }
  return parsed;
}

export function matchesSearchQuery(email: EmailMessage, rawQuery: string, nowMs = Date.now()): boolean {
  if (!rawQuery.trim()) return true;
  const q = parseGmailSearchQuery(rawQuery);

  if (q.isUnread && !email.isUnread) return false;
  if (q.isRead && email.isUnread) return false;
  if (q.isStarred && !email.isStarred) return false;
  if (q.isImportant && !email.labelIds.includes('IMPORTANT')) return false;
  if (q.hasAttachment && email.attachments.length === 0) return false;

  if (q.filename) {
    const hasMatch = email.attachments.some((a) =>
      a.filename.toLowerCase().includes(q.filename!)
    );
    if (!hasMatch) return false;
  }

  if (q.label) {
    const hasLbl = email.labelIds.some((l) => l.toLowerCase().includes(q.label!));
    if (!hasLbl) return false;
  }

  if (q.inFolder && email.folder !== q.inFolder) {
    return false;
  }

  if (q.from) {
    const sender = `${email.fromName} ${email.fromEmail}`.toLowerCase();
    if (!sender.includes(q.from)) return false;
  }

  if (q.to) {
    const recipients = [...email.to, ...email.cc].join(' ').toLowerCase();
    if (!recipients.includes(q.to)) return false;
  }

  if (q.subject && !email.subject.toLowerCase().includes(q.subject)) {
    return false;
  }

  if (q.after) {
    const afterMs = Date.parse(q.after);
    if (!Number.isNaN(afterMs) && email.internalDate < afterMs) return false;
  }

  if (q.before) {
    const beforeMs = Date.parse(q.before);
    if (!Number.isNaN(beforeMs) && email.internalDate > beforeMs) return false;
  }

  if (q.newerThan) {
    const dur = parseRelativeDurationMs(q.newerThan);
    if (dur !== null && email.internalDate < nowMs - dur) return false;
  }

  if (q.olderThan) {
    const dur = parseRelativeDurationMs(q.olderThan);
    if (dur !== null && email.internalDate > nowMs - dur) return false;
  }

  const msgBytes = email.sizeEstimate ?? email.bodyText.length + email.attachments.reduce((s, a) => s + a.sizeBytes, 0);
  if (q.larger) {
    const limit = parseByteSize(q.larger);
    if (limit !== null && msgBytes < limit) return false;
  }
  if (q.smaller) {
    const limit = parseByteSize(q.smaller);
    if (limit !== null && msgBytes > limit) return false;
  }

  if (q.freeText.length > 0) {
    const haystack = [
      email.fromName,
      email.fromEmail,
      email.to.join(' '),
      email.subject,
      email.snippet,
      email.bodyText,
      email.attachments.map((a) => a.filename).join(' ')
    ]
      .join(' ')
      .toLowerCase();

    for (const term of q.freeText) {
      if (!haystack.includes(term)) return false;
    }
  }

  return true;
}

export function isAllowedRemoteImageUrl(raw: string): boolean {
  try {
    const parsed = new URL(raw.trim());
    return (
      (parsed.protocol === 'https:' || parsed.protocol === 'http:') &&
      !parsed.username &&
      !parsed.password
    );
  } catch {
    return false;
  }
}

/**
 * Promotes `data-remote-src` attributes on already-sanitized `<img>` elements
 * into active `src` attributes ONLY after explicit user consent and strict URL scheme validation.
 */
export function restoreRemoteImagesInHtml(sanitizedHtml: string): string {
  return sanitizedHtml.replace(
    /(<img\b[^>]*?)\sdata-remote-src=(?:"([^"]*)"|'([^']*)')([^>]*?>)/gi,
    (_full, prefix: string, dbl: string | undefined, sgl: string | undefined, suffix: string) => {
      const rawUrl = (dbl ?? sgl ?? '').replace(/&amp;/g, '&').trim();
      if (!isAllowedRemoteImageUrl(rawUrl)) {
        return `${prefix}${suffix}`;
      }
      const escaped = rawUrl.replace(/"/g, '&quot;');
      return `${prefix} src="${escaped}" referrerpolicy="no-referrer"${suffix}`;
    }
  );
}
