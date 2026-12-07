# UniversalMail — Gmail API & OAuth 2.0 Integration

## 1. API Scope & Endpoints

UniversalMail uses **Google's official Gmail API v1** exclusively (`https://gmail.googleapis.com/gmail/v1/users/me/...`).

### OAuth 2.0 Scope Analysis
- **Selected Primary Scope**: `https://www.googleapis.com/auth/gmail.modify`
  - **Capabilities**: Read messages/threads/labels/attachments, modify labels (archive, star, read/unread, trash), create/update/delete drafts, and send messages.
  - **Exclusions**: Does NOT grant permanent `messages.delete` bypass of Trash (safer for users) and does NOT request broad Google Drive/Calendar/Contacts scopes.
  - **Trade-off**: Narrower scopes like `gmail.readonly` + `gmail.send` cannot mark messages as read, archive, star, or move to trash. `gmail.modify` is the narrowest single scope that supports a full desktop email client.
  - **Additional Profile Scope**: None needed — `users.getProfile` is covered by `gmail.modify` (returns `emailAddress`, `messagesTotal`, `threadsTotal`, `historyId`).

---

## 2. Desktop OAuth 2.0 Flow (PKCE + Loopback)

1. Load `client_id`, `auth_uri`, and `token_uri` from local configuration (`credentials/google-oauth.json` or `%LOCALAPPDATA%\UniversalMail\config\google-oauth.json`). No `client_secret` is required or embedded.
2. Bind an ephemeral TCP listener on `127.0.0.1:0` (OS chooses an available port, e.g., `http://127.0.0.1:54321/callback`).
3. Generate:
   - `code_verifier`: 64-byte CSPRNG, base64url-encoded (no padding).
   - `code_challenge`: `BASE64URL(SHA256(code_verifier))`, `code_challenge_method=S256`.
   - `state`: 32-byte CSPRNG, base64url-encoded.
4. Open the user's **system default browser** to Google's authorization URL with `access_type=offline&prompt=consent%20select_account` (ensuring a refresh token is granted and users can select any Gmail account when adding multiple accounts).
5. Receive the single loopback HTTP callback, verify `state` in constant time, extract `code`, and return a clean local HTML confirmation page ("Return to UniversalMail"). Immediately shut down the listener.
6. Exchange `code` + `code_verifier` at `https://oauth2.googleapis.com/token`.
7. Store tokens in Windows Credential Manager under `UniversalMail:oauth:<account_id>`.
8. Call `GET /gmail/v1/users/me/profile` to obtain `emailAddress` and initial `historyId`.
9. Persist account record in encrypted SQLite and emit `account:added` to the frontend.

---

## 3. Core Gmail Endpoints Used

| Feature | Endpoint | Quota Units |
|---|---|---:|
| Profile | `GET /users/me/profile` | 1 |
| List Labels | `GET /users/me/labels` | 1 |
| List Messages | `GET /users/me/messages` | 5 |
| Get Message | `GET /users/me/messages/{id}?format=full` | 5 |
| Modify Labels | `POST /users/me/messages/{id}/modify` | 5 |
| Trash / Untrash | `POST /users/me/messages/{id}/trash` / `untrash` | 5 |
| Send Message | `POST /users/me/messages/send` | 100 |
| List / Get / Create / Update / Delete Drafts | `/users/me/drafts` | 5–10 |
| Get Attachment | `GET /users/me/messages/{id}/attachments/{attId}` | 5 |
| Incremental Sync | `GET /users/me/history?startHistoryId={id}` | 2 |

---

## 4. Synchronization & Quota Management (50–100+ Accounts)

Google's default Gmail API quota is **250 quota units/user/second** and **1,000,000,000 units/day** per project.
- **Initial Sync**: Fetches recent messages (configurable window, default 200 most recent messages per account) in bounded concurrent batches, storing `nextPageToken` so interrupted syncs resume seamlessly.
- **Incremental Sync**: Calls `users.history.list(startHistoryId)` (only 2 quota units!). Processes `messagesAdded`, `messagesDeleted`, `labelsAdded`, and `labelsRemoved`. If Google returns `404` (expired `historyId`), gracefully falls back to a targeted reconcile.
- **Rate Limiting & Backoff**: Per-account token bucket + global concurrency semaphore (default max 4 concurrent account sync workers). On HTTP `429` or `5xx`, applies exponential backoff with jitter (`2^n` seconds + random jitter, capped at 15 minutes).
- **No Mandatory Pub/Sub**: Local desktop polling + History API avoids requiring a public HTTPS webhook server.

---

## 5. MIME Parsing Strategy

Emails returned with `format=full` contain recursive `MessagePart` trees:
- Traverse `multipart/mixed`, `multipart/related`, and `multipart/alternative` recursively.
- Prefer `text/html` for rich display (always passed through `ammonia` HTML sanitizer) and `text/plain` for FTS5 indexing and fallback display.
- Decode base64url payloads (`URL_SAFE_NO_PAD`) and quoted-printable / RFC 2047 encoded headers cleanly.
- Extract inline `Content-ID` images and regular attachments into the `attachments` table.

---

## 6. Moving Out of Google OAuth "External Testing" Mode (Long-Term Refresh Tokens)

While a Google Cloud project is in **External → Testing** publishing status:
- Google enforces a **7-day expiration** on refresh tokens for sensitive/restricted scopes (`gmail.modify`), and limits access to up to 100 listed test users.
- UniversalMail detects `invalid_grant` cleanly, transitions only the affected account to `NeedsReconnect`, preserves all cached messages, and syncs immediately upon reconnection.

### Steps to Enable Long-Lived Refresh Tokens for Production / Long-Term Use
1. **Option A — Google Workspace Internal App** (if all users are in the same Google Workspace organization):
   - In Google Cloud Console → **APIs & Services → OAuth consent screen**, set **User Type** to **Internal**.
   - Internal apps do not require app verification and issue non-expiring refresh tokens immediately.
2. **Option B — External Production App** (for personal `@gmail.com` or multi-domain users):
   - Complete the **OAuth consent screen** (app name, support email, privacy policy URL, terms URL, and authorized domains).
   - Click **Publish App** to move from *Testing* to *In production*.
   - Because `https://www.googleapis.com/auth/gmail.modify` is a **Restricted Scope**, complete Google's **Restricted Scope Verification**:
     - Submit a scope justification explaining why UniversalMail requires `gmail.modify` (reading, sending, archiving, starring, and organizing Gmail locally on desktop).
     - Provide a short YouTube demonstration video showing the desktop OAuth consent flow and Gmail usage.
     - Complete the **CASA Tier 2** security assessment with a Google-approved assessor (required annually for restricted Gmail scopes in production).
   - Once approved, refresh tokens remain valid long-term unless explicitly revoked by the user or unused for 6+ months.
