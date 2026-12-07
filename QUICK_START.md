# Quick Start Guide (Windows)

Welcome to **UniversalMail**! You do **not** need to know programming or use command-line tools to install and use UniversalMail.

---

### STEP 1: Open the UniversalMail GitHub Repository
Visit the official repository page:
`https://github.com/MIANHANZALA/UniversalMail`

### STEP 2: Click **Releases**
On the right side of the GitHub page, click **Releases** (or go directly to `https://github.com/MIANHANZALA/UniversalMail/releases/latest`).

### STEP 3: Download `UniversalMail-Setup.exe` (and Optional `SHA256SUMS.txt`)
Under **Assets**, click **`UniversalMail-Setup.exe`** to download the Windows installer to your `Downloads` folder. You can optionally download **`SHA256SUMS.txt`** and verify the file integrity in PowerShell with `Get-FileHash UniversalMail-Setup.exe -Algorithm SHA256`.

> *(Prefer a no-install folder? Download `UniversalMail-Portable.zip` instead and extract it — see [INSTALL.md](INSTALL.md) for details.)*

### STEP 4: Double-Click the Installer
Open your `Downloads` folder and double-click **`UniversalMail-Setup.exe`**.

#### About Windows SmartScreen Warnings
Because UniversalMail is a free, community open-source project and the installer is not signed with a paid commercial code-signing certificate, Windows Defender SmartScreen may display:
> *"Windows protected your PC — Microsoft Defender SmartScreen prevented an unrecognized app from starting."*

This warning appears on unsigned open-source software simply because it lacks a commercial Authenticode signature. Before continuing:
1. Verify you downloaded `UniversalMail-Setup.exe` directly from the official `MIANHANZALA/UniversalMail` GitHub Releases page.
2. You can also scan the file with Windows Security / VirusTotal or build it yourself from source ([CONTRIBUTING.md](CONTRIBUTING.md)).
3. If you trust the official release, click **More info** -> **Run anyway**.

### STEP 5: Follow the Installation Instructions
Click through the short installer wizard. It installs UniversalMail for your Windows user account (no administrator password required) and creates both a **Desktop shortcut** and a **Start Menu shortcut**.

### STEP 6: Open UniversalMail from the Desktop Shortcut
Double-click the **UniversalMail** icon on your Windows Desktop. UniversalMail opens immediately with no terminal or background server needed.

### STEP 7: Configure Google OAuth (One-Time Setup)
Because UniversalMail is a local, serverless desktop app, Google requires a free Desktop OAuth configuration file (`google-oauth.json`) from your own Google Cloud Console project:
1. Follow the simple Google Cloud setup steps in [**INSTALL.md — Google OAuth Setup**](INSTALL.md#2-google-oauth-configuration-one-time-setup).
2. Save your downloaded file as:
   `%LOCALAPPDATA%\UniversalMail\config\google-oauth.json`
3. Restart UniversalMail if it was already open.

### STEP 8: Connect a Gmail Account & Complete Google Authentication
1. Click the **`+`** button in the top account tab bar (or open **Settings -> Accounts -> Add Gmail Account**).
2. Click **Connect Gmail Account via Google**.
3. Your default web browser will open Google's official sign-in screen. Sign in to your Gmail account and approve access.
4. Once you see **"Authentication successful — you may close this tab"**, return to UniversalMail.

### STEP 9: Start Using UniversalMail
Your Gmail inbox will sync automatically!
- Click **`+`** again anytime to add more Gmail accounts as separate tabs.
- Drag and drop tabs left or right to arrange them in your preferred order.
- Click **Unified Inbox** in the sidebar to view all accounts together.
