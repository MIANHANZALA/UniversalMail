# Detailed Installation & Google OAuth Setup Guide

This guide covers installing UniversalMail on Windows 10/11, setting up your own Google Desktop OAuth credentials, connecting multiple Gmail accounts, troubleshooting, updating, and uninstalling.

---

## 1. Windows Installation

### Option A: Windows Installer (Recommended)
1. Download **`UniversalMail-Setup.exe`** and **`SHA256SUMS.txt`** from the [Latest Release](https://github.com/MIANHANZALA/UniversalMail/releases/latest).
2. *(Recommended)* Verify the SHA-256 checksum in PowerShell before running:
   ```powershell
   Get-FileHash "$env:USERPROFILE\Downloads\UniversalMail-Setup.exe" -Algorithm SHA256
   ```
   Confirm the hash matches `SHA256SUMS.txt`.
3. Double-click `UniversalMail-Setup.exe`.
   - If Windows SmartScreen appears (common for unsigned open-source apps), verify the file came from the official GitHub Releases page, then click **More info -> Run anyway**.
3. Complete the installer wizard. UniversalMail installs to `%LOCALAPPDATA%\UniversalMail\` and creates:
   - Desktop shortcut: **UniversalMail**
   - Start Menu shortcut: **UniversalMail**

### Option B: Portable Version (`UniversalMail-Portable.zip`)
1. Download **`UniversalMail-Portable.zip`** from the [Latest Release](https://github.com/MIANHANZALA/UniversalMail/releases/latest).
2. Extract all files into a folder of your choice (keep `UniversalMail.exe` and `libcrypto-4-x64.dll` together in the same folder).
3. Double-click `UniversalMail.exe` to launch.

> **Important Note on Portable Data Storage**: Even when running the portable executable, UniversalMail stores your encrypted SQLite database (`universalmail.db`), attachments, and OAuth config under `%LOCALAPPDATA%\UniversalMail\`, and stores OAuth tokens + database encryption keys in **Windows Credential Manager**. This ensures DPAPI encryption and prevents plaintext secrets from sitting on removable drives.

---

## 2. Google OAuth Configuration (One-Time Setup)

### Why You Configure Your Own OAuth File
UniversalMail runs **100% locally** with no backend server. Google requires an OAuth 2.0 Client ID to access the Gmail API.

**Public Desktop Client vs. Confidential Server Client:**
- In a web app with a backend server, a `client_secret` is kept private on that server.
- In an open-source desktop app distributed to users' PCs, any secret embedded inside the `.exe` can be extracted by anyone inspecting the binary — it cannot be treated as confidential.
- Therefore, UniversalMail **never embeds developer OAuth credentials**. Instead, each user creates their own free Google Cloud Desktop OAuth client (takes ~3 minutes, zero billing required).

### Step-by-Step Google Cloud Setup

1. **Create a Google Cloud Project**:
   - Open [Google Cloud Console](https://console.cloud.google.com/).
   - Click **Select a project -> New Project**, name it `UniversalMail` (or any name), and click **Create**.
2. **Enable the Gmail API**:
   - In the left menu, go to **APIs & Services -> Library**.
   - Search for **Gmail API**, select it, and click **Enable**.
3. **Configure the OAuth Consent Screen**:
   - Go to **APIs & Services -> OAuth consent screen** (or **Google Auth Platform -> Audience**).
   - Choose **External** (unless you use Google Workspace and want Internal-only) and click **Create**.
   - Fill in App Name (`UniversalMail`), User Support Email (your email), and Developer Contact Email.
   - Under **Scopes**, add:
     `https://www.googleapis.com/auth/gmail.modify`
   - Under **Test users**, add every Gmail address you plan to connect to UniversalMail.
     *(Note: While an app is in "Testing" mode, Google expires refresh tokens after 7 days. UniversalMail preserves all cached emails and lets you reconnect in one click whenever a token expires.)*
4. **Create a Desktop OAuth Client ID**:
   - Go to **APIs & Services -> Credentials -> Create Credentials -> OAuth client ID**.
   - Set **Application type** to **Desktop app**.
   - Name it `UniversalMail Desktop` and click **Create**.
   - Click **Download JSON**.
   - *(Note on Redirect URIs: Google automatically authorizes `http://localhost` loopback redirects for Desktop App clients, which matches UniversalMail's ephemeral `127.0.0.1:0` PKCE callback listener.)*

### Where to Place `google-oauth.json`

Save the downloaded JSON file as:

```text
%LOCALAPPDATA%\UniversalMail\config\google-oauth.json
```

To open that folder quickly:
1. Press `Win + R` on your keyboard.
2. Type `%LOCALAPPDATA%\UniversalMail` and press **Enter**.
3. Create a folder named `config` (if it doesn't exist) and paste your file inside as `google-oauth.json`.

See [`credentials/google-oauth.example.json`](credentials/google-oauth.example.json) for the expected JSON structure. UniversalMail also checks the `UNIVERSALMAIL_OAUTH_CONFIG` environment variable if set.

---

## 3. Connecting Multiple Gmail Accounts

1. Launch **UniversalMail** and click **`+`** in the top tab bar.
2. Click **Connect Gmail Account via Google**.
3. Sign in with your desired Gmail account in your browser and grant permission.
4. Repeat for as many Gmail accounts as you want — each account gets its own tab, isolated sync state, and independent Windows Credential Manager tokens.

---

## 4. Troubleshooting Authentication Failures

- **"Google OAuth configuration not found"**:
  Verify the file is named `google-oauth.json` (not `google-oauth.json.json` or `client_secret_...json`) inside `%LOCALAPPDATA%\UniversalMail\config\`.
- **"HTTP 400: client_secret is missing"**:
  Re-download the JSON from Google Cloud Console **Credentials** page for your **Desktop app** client. Google's token endpoint requires the `client_secret` field from the downloaded Desktop JSON alongside PKCE.
- **"Access blocked: UniversalMail has not completed the Google verification process"**:
  Make sure the Gmail address you are signing in with is listed under **Test users** on your Google Cloud OAuth consent screen.
- **"Account Reconnection Needed" after 7 days**:
  This is Google's policy for apps in External Testing mode. Click **Reconnect via Google OAuth**; your cached encrypted emails are preserved and sync resumes immediately.

---

## 5. Updating UniversalMail

1. Download the new **`UniversalMail-Setup.exe`** from [Releases](https://github.com/MIANHANZALA/UniversalMail/releases).
2. Run the installer. It updates the application executable while **preserving** your encrypted database (`%LOCALAPPDATA%\UniversalMail\data\`), `config\google-oauth.json`, and Windows Credential Manager tokens.

---

## 7. Windows Desktop Notifications

UniversalMail uses native Windows desktop notifications for newly arrived emails (sender and subject only; message bodies are never shown in notifications). To receive notifications:
1. Ensure **Native Windows notifications** is enabled in **Settings -> Interface & Notifications**.
2. In **Windows Settings -> System -> Notifications**, ensure notifications are allowed for **UniversalMail** and **Do Not Disturb / Focus Assist** is not suppressing them.

## 6. Uninstalling UniversalMail

1. Open **Windows Settings -> Apps -> Installed apps**.
2. Search for **UniversalMail** and click **Uninstall** (or run `uninstall.exe` in `%LOCALAPPDATA%\UniversalMail\`).
3. *(Optional)* To also remove all local encrypted emails, attachments, and config, delete `%LOCALAPPDATA%\UniversalMail\`. To remove stored OAuth tokens, open **Windows Credential Manager -> Windows Credentials** and remove entries prefixed with `UniversalMail`.

## 7. Windows Desktop Notifications
