import { describe, expect, it } from 'vitest';
import {
  formatFileSize,
  getInitials,
  matchesSearchQuery,
  parseGmailSearchQuery,
  restoreRemoteImagesInHtml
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

  it('restores safe HTTP/HTTPS remote images and rejects unsafe schemes', () => {
    const html =
      '<p>Hi</p><img data-remote-src="https://cdn.example.com/a.png?x=1&amp;y=2" alt="A" />' +
      '<img data-remote-src="http://legacy.example.com/b.jpg" />' +
      '<img data-remote-src="javascript:alert(1)" />' +
      '<img data-remote-src="file:///C:/Windows/win.ini" />' +
      '<img data-remote-src="not a url" />';

    const restored = restoreRemoteImagesInHtml(html);
    expect(restored).toContain('src="https://cdn.example.com/a.png?x=1&y=2" referrerpolicy="no-referrer"');
    expect(restored).toContain('src="http://legacy.example.com/b.jpg" referrerpolicy="no-referrer"');
    expect(restored).not.toContain('javascript:');
    expect(restored).not.toContain('file:');
    expect(restored).not.toContain('not a url');
    expect(restored).not.toContain('data-remote-src');
  });
});
