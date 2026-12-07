import { describe, expect, it } from 'vitest';
import {
  formatFileSize,
  getInitials,
  matchesSearchQuery,
  parseGmailSearchQuery
} from '$lib/utils/format';
import { INITIAL_MOCK_EMAILS } from '$lib/services/mockData';

describe('Gmail Search Query Parser & Matcher', () => {
  it('parses Gmail-style operators accurately', () => {
    const parsed = parseGmailSearchQuery(
      'from:elena@northstarventures.io has:attachment is:unread is:starred renewal'
    );
    expect(parsed.from).toBe('elena@northstarventures.io');
    expect(parsed.hasAttachment).toBe(true);
    expect(parsed.isUnread).toBe(true);
    expect(parsed.isStarred).toBe(true);
    expect(parsed.freeText).toEqual(['renewal']);
  });

  it('filters emails by sender, attachment, and free text', () => {
    const matches = INITIAL_MOCK_EMAILS.filter((email) =>
      matchesSearchQuery(email, 'from:elena has:attachment renewal')
    );
    expect(matches).toHaveLength(1);
    expect(matches[0].id).toBe('msg-101');
  });

  it('formats file sizes and initials cleanly', () => {
    expect(formatFileSize(512)).toBe('512 B');
    expect(formatFileSize(2048)).toBe('2.0 KB');
    expect(formatFileSize(2 * 1024 * 1024)).toBe('2.0 MB');
    expect(getInitials('Elena Rostova')).toBe('ER');
  });

  it('supports extended Gmail operators (filename:, is:read, in:, newer_than:, larger:)', () => {
    const pdfUnread = INITIAL_MOCK_EMAILS.filter((email) =>
      matchesSearchQuery(email, 'filename:pdf is:unread in:inbox newer_than:7d')
    );
    expect(pdfUnread.length).toBeGreaterThanOrEqual(2);

    const large = INITIAL_MOCK_EMAILS.filter((email) =>
      matchesSearchQuery(email, 'larger:1M filename:pdf')
    );
    expect(large.some((m) => m.id === 'msg-101')).toBe(true);
    expect(large.some((m) => m.id === 'msg-105')).toBe(false);
  });
});
