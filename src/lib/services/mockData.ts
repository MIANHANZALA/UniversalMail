import type { CustomLabel, EmailMessage, GmailAccount, NotificationItem } from '$lib/types/mail';

const NOW = Date.now();
const MIN = 60_000;
const HOUR = 3_600_000;
const DAY = 86_400_000;

export const INITIAL_MOCK_ACCOUNTS: GmailAccount[] = [
  {
    id: 'acc-business',
    email: 'founder@acme-studio.gmail.com',
    displayName: 'Alex Morgan',
    customLabel: 'Business Gmail',
    color: '#4c8bf5',
    tabOrder: 0,
    status: 'connected',
    unreadCount: 2,
    lastError: null,
    syncIntervalSecs: 60,
    lastSyncedAt: new Date(NOW - 2 * MIN).toISOString()
  },
  {
    id: 'acc-personal',
    email: 'alex.morgan.personal@gmail.com',
    displayName: 'Alex Morgan',
    customLabel: 'Personal Gmail',
    color: '#10b981',
    tabOrder: 1,
    status: 'connected',
    unreadCount: 1,
    lastError: null,
    syncIntervalSecs: 180,
    lastSyncedAt: new Date(NOW - 4 * MIN).toISOString()
  },
  {
    id: 'acc-support',
    email: 'support@acme-studio.gmail.com',
    displayName: 'Acme Support Desk',
    customLabel: 'Support Gmail',
    color: '#f59e0b',
    tabOrder: 2,
    status: 'syncing',
    unreadCount: 2,
    lastError: null,
    syncIntervalSecs: 60,
    lastSyncedAt: new Date(NOW - 1 * MIN).toISOString()
  },
  {
    id: 'acc-marketing',
    email: 'growth@acme-studio.gmail.com',
    displayName: 'Growth & Launches',
    customLabel: 'Marketing Gmail',
    color: '#a855f7',
    tabOrder: 3,
    status: 'connected',
    unreadCount: 1,
    lastError: null,
    syncIntervalSecs: 300,
    lastSyncedAt: new Date(NOW - 8 * MIN).toISOString()
  },
  {
    id: 'acc-projects',
    email: 'ops.projects@gmail.com',
    displayName: 'Ops & Projects',
    customLabel: 'Projects Gmail',
    color: '#ec4899',
    tabOrder: 4,
    status: 'needs_reconnect',
    unreadCount: 0,
    lastError: 'OAuth refresh token expired (7-day External Testing policy). Reconnect to resume sync.',
    syncIntervalSecs: 120,
    lastSyncedAt: new Date(NOW - 14 * HOUR).toISOString()
  }
];

export const INITIAL_MOCK_LABELS: CustomLabel[] = [
  { id: 'lbl-clients', accountId: 'acc-business', name: 'VIP Clients', color: '#4c8bf5', unreadCount: 1 },
  { id: 'lbl-finance', accountId: 'acc-business', name: 'Finance & Legal', color: '#22c55e', unreadCount: 1 },
  { id: 'lbl-travel', accountId: 'acc-personal', name: 'Travel', color: '#14b8a6', unreadCount: 0 },
  { id: 'lbl-urgent', accountId: 'acc-support', name: 'Escalations', color: '#ef4444', unreadCount: 2 },
  { id: 'lbl-campaigns', accountId: 'acc-marketing', name: 'Q1 Launch', color: '#a855f7', unreadCount: 1 }
];

export const INITIAL_MOCK_EMAILS: EmailMessage[] = [
  {
    id: 'msg-101',
    accountId: 'acc-business',
    threadId: 'thr-101',
    fromName: 'Elena Rostova',
    fromEmail: 'elena@northstarventures.io',
    to: ['founder@acme-studio.gmail.com'],
    cc: ['finance@northstarventures.io'],
    subject: 'Enterprise Renewal Agreement — Final Redlines Ready',
    snippet: 'Attached is the signed MSA redline with updated SLA terms and seat allocation for Q1...',
    bodyText:
      'Hi Alex,\n\nAttached is the signed MSA redline with updated SLA terms and seat allocation for Q1. Legal signed off on Section 8.2 this morning.\n\nIf everything looks good on your end, we can countersign by Thursday afternoon.\n\nBest,\nElena',
    bodyHtmlSanitized:
      '<p>Hi Alex,</p><p>Attached is the signed MSA redline with updated SLA terms and seat allocation for Q1. Legal signed off on Section 8.2 this morning.</p><p>If everything looks good on your end, we can countersign by Thursday afternoon.</p><p>Best,<br/>Elena</p>',
    hasRemoteImages: false,
    isUnread: true,
    isStarred: true,
    folder: 'inbox',
    labelIds: ['lbl-clients', 'lbl-finance'],
    attachments: [
      {
        id: 'att-1',
        filename: 'Northstar_Enterprise_MSA_v4.pdf',
        mimeType: 'application/pdf',
        sizeBytes: 1_842_910,
        isInline: false
      },
      {
        id: 'att-2',
        filename: 'Seat_Allocation_Q1.xlsx',
        mimeType: 'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet',
        sizeBytes: 94_200,
        isInline: false
      }
    ],
    internalDate: NOW - 12 * MIN
  },
  {
    id: 'msg-102',
    accountId: 'acc-support',
    threadId: 'thr-102',
    fromName: 'Marcus Chen',
    fromEmail: 'm.chen@helixcloud.dev',
    to: ['support@acme-studio.gmail.com'],
    cc: [],
    subject: '[Ticket #8841] SSO SAML certificate rotation question',
    snippet: 'We are rotating our IdP signing certificate next Monday at 02:00 UTC and want to confirm...',
    bodyText:
      'Hello Support Team,\n\nWe are rotating our IdP signing certificate next Monday at 02:00 UTC and want to confirm whether dual-certificate validation is enabled on our workspace.\n\nThanks,\nMarcus',
    bodyHtmlSanitized:
      '<p>Hello Support Team,</p><p>We are rotating our IdP signing certificate next Monday at 02:00 UTC and want to confirm whether dual-certificate validation is enabled on our workspace.</p><p>Thanks,<br/>Marcus</p>',
    hasRemoteImages: false,
    isUnread: true,
    isStarred: false,
    folder: 'inbox',
    labelIds: ['lbl-urgent'],
    attachments: [],
    internalDate: NOW - 28 * MIN
  },
  {
    id: 'msg-103',
    accountId: 'acc-personal',
    threadId: 'thr-103',
    fromName: 'Swiss International Air Lines',
    fromEmail: 'booking@notifications.swiss.com',
    to: ['alex.morgan.personal@gmail.com'],
    cc: [],
    subject: 'Flight LX 188 Confirmation — Check-in opens in 24 hours',
    snippet: 'Your itinerary for Zurich (ZRH) is confirmed. Remote tracking pixels in this email were blocked...',
    bodyText:
      'Dear Alex Morgan,\n\nYour itinerary for Flight LX 188 to Zurich (ZRH) is confirmed. Online check-in opens 24 hours prior to departure.\n\nBooking reference: ZRH94K',
    bodyHtmlSanitized:
      '<p>Dear Alex Morgan,</p><p>Your itinerary for <strong>Flight LX 188</strong> to Zurich (ZRH) is confirmed. Online check-in opens 24 hours prior to departure.</p><p>Booking reference: <code>ZRH94K</code></p>',
    hasRemoteImages: true,
    isUnread: true,
    isStarred: true,
    folder: 'inbox',
    labelIds: ['lbl-travel'],
    attachments: [
      {
        id: 'att-3',
        filename: 'Itinerary_LX188.pdf',
        mimeType: 'application/pdf',
        sizeBytes: 312_400,
        isInline: false
      }
    ],
    internalDate: NOW - 2 * HOUR
  },
  {
    id: 'msg-104',
    accountId: 'acc-marketing',
    threadId: 'thr-104',
    fromName: 'Priya Nair',
    fromEmail: 'priya@launchcraft.co',
    to: ['growth@acme-studio.gmail.com'],
    cc: ['founder@acme-studio.gmail.com'],
    subject: 'Desktop Release Press Kit & Product Hunt Assets',
    snippet: 'Here are the finalized dark-mode hero screenshots and copy variants for next week’s launch...',
    bodyText:
      'Team,\n\nHere are the finalized dark-mode hero screenshots and copy variants for next week’s launch. Please review the headline hierarchy before Friday.\n\nCheers,\nPriya',
    bodyHtmlSanitized:
      '<p>Team,</p><p>Here are the finalized dark-mode hero screenshots and copy variants for next week’s launch. Please review the headline hierarchy before Friday.</p><ul><li>Hero banner (2560x1440)</li><li>Interactive Unified Inbox demo clip</li><li>Press release draft</li></ul><p>Cheers,<br/>Priya</p>',
    hasRemoteImages: true,
    isUnread: true,
    isStarred: false,
    folder: 'inbox',
    labelIds: ['lbl-campaigns'],
    attachments: [
      {
        id: 'att-4',
        filename: 'PressKit_Deck_v2.pdf',
        mimeType: 'application/pdf',
        sizeBytes: 4_520_000,
        isInline: false
      }
    ],
    internalDate: NOW - 4 * HOUR
  },
  {
    id: 'msg-105',
    accountId: 'acc-business',
    threadId: 'thr-105',
    fromName: 'Stripe Billing',
    fromEmail: 'receipts@stripe.com',
    to: ['founder@acme-studio.gmail.com'],
    cc: [],
    subject: 'Monthly Payout Summary — Settlement Completed',
    snippet: 'Your scheduled payout has been deposited. View the breakdown and tax summary attached...',
    bodyText:
      'Your scheduled monthly payout has settled. No action is required. Full CSV breakdown is attached for your accounting software.',
    bodyHtmlSanitized:
      '<p>Your scheduled monthly payout has settled. No action is required.</p><p>Full CSV breakdown is attached for your accounting software.</p>',
    hasRemoteImages: false,
    isUnread: true,
    isStarred: false,
    folder: 'inbox',
    labelIds: ['lbl-finance'],
    attachments: [
      {
        id: 'att-5',
        filename: 'payout_summary.csv',
        mimeType: 'text/csv',
        sizeBytes: 18_420,
        isInline: false
      }
    ],
    internalDate: NOW - 6 * HOUR
  },
  {
    id: 'msg-106',
    accountId: 'acc-support',
    threadId: 'thr-106',
    fromName: 'Hannah Brooks',
    fromEmail: 'hannah@veridianlabs.org',
    to: ['support@acme-studio.gmail.com'],
    cc: [],
    subject: '[Ticket #8839] Audit log export format for SOC 2 Type II',
    snippet: 'Could you confirm whether JSONL export includes IP addresses and OAuth scope changes?',
    bodyText:
      'Hi team,\n\nCould you confirm whether JSONL export includes IP addresses and OAuth scope changes? Our auditors requested samples by Wednesday.\n\nBest,\nHannah',
    bodyHtmlSanitized:
      '<p>Hi team,</p><p>Could you confirm whether JSONL export includes IP addresses and OAuth scope changes? Our auditors requested samples by Wednesday.</p><p>Best,<br/>Hannah</p>',
    hasRemoteImages: false,
    isUnread: true,
    isStarred: false,
    folder: 'inbox',
    labelIds: ['lbl-urgent'],
    attachments: [],
    internalDate: NOW - 1 * DAY
  },
  {
    id: 'msg-107',
    accountId: 'acc-business',
    threadId: 'thr-107',
    fromName: 'Alex Morgan',
    fromEmail: 'founder@acme-studio.gmail.com',
    to: ['engineering@acme-studio.gmail.com'],
    cc: [],
    subject: 'UniversalMail v0.1 Architecture Sign-Off',
    snippet: 'Confirming Rust-first Tauri 2 + SQLCipher + FTS5 architecture for all 100+ account sync...',
    bodyText:
      'Team,\n\nConfirming our Rust-first Tauri 2 + SQLCipher + FTS5 architecture. Zero tokens ever touch the frontend WebView, and every account syncs independently via Gmail History API.\n\nLet’s ship Phase 1 cleanly.\nAlex',
    bodyHtmlSanitized:
      '<p>Team,</p><p>Confirming our Rust-first Tauri 2 + SQLCipher + FTS5 architecture. Zero tokens ever touch the frontend WebView, and every account syncs independently via Gmail History API.</p><p>Let’s ship Phase 1 cleanly.<br/>Alex</p>',
    hasRemoteImages: false,
    isUnread: false,
    isStarred: true,
    folder: 'sent',
    labelIds: [],
    attachments: [],
    internalDate: NOW - 2 * DAY
  },
  {
    id: 'msg-108',
    accountId: 'acc-projects',
    threadId: 'thr-108',
    fromName: 'GitHub Actions',
    fromEmail: 'notifications@github.com',
    to: ['ops.projects@gmail.com'],
    cc: [],
    subject: 'Release Pipeline: Windows NSIS Installer Artifact Ready',
    snippet: 'Workflow run #412 succeeded in 3m 41s. Cached offline message from last sync...',
    bodyText:
      'Workflow run #412 succeeded in 3m 41s. This message is available offline from encrypted local SQLite cache even while the account awaits OAuth reconnection.',
    bodyHtmlSanitized:
      '<p>Workflow run <code>#412</code> succeeded in 3m 41s.</p><p>This message is available offline from encrypted local SQLite cache even while the account awaits OAuth reconnection.</p>',
    hasRemoteImages: false,
    isUnread: false,
    isStarred: false,
    folder: 'inbox',
    labelIds: [],
    attachments: [],
    internalDate: NOW - 3 * DAY
  }
];

export const INITIAL_NOTIFICATIONS: NotificationItem[] = [
  {
    id: 'notif-1',
    accountId: 'acc-business',
    accountLabel: 'Business Gmail',
    title: 'Elena Rostova',
    body: 'Enterprise Renewal Agreement — Final Redlines Ready',
    timestamp: '12m ago',
    read: false
  },
  {
    id: 'notif-2',
    accountId: 'acc-projects',
    accountLabel: 'Projects Gmail',
    title: 'Reconnect Required',
    body: 'OAuth refresh token expired (7-day External Testing policy).',
    timestamp: '14h ago',
    read: false
  }
];
