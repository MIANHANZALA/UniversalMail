# UniversalMail v2.0 - Baby-Step Setup Guide

Follow these steps one by one to build and run UniversalMail locally on Windows with zero cloud tracking.

## Step 1: Install Node.js and Rust (One-Time)

1. Open **PowerShell**.
2. Paste and run these 3 commands:

```powershell
winget install --id OpenJS.NodeJS.LTS --scope user --accept-package-agreements --accept-source-agreements
winget install --id BrechtSanders.WinLibs.POSIX.UCRT --scope user --accept-package-agreements --accept-source-agreements
winget install --id Rustlang.Rustup --scope user --accept-package-agreements --accept-source-agreements
```

3. Close PowerShell and open a fresh PowerShell window.
4. Run:

```powershell
rustup default stable-x86_64-pc-windows-gnu
```

## Step 2: Download and Build UniversalMail

1. Clone this repository:

```powershell
git clone https://github.com/MIANHANZALA/UniversalMail.git
cd UniversalMail
```

2. Install frontend packages and build the UI:

```powershell
npm install
npm run build
```

3. Compile the native Rust desktop app:

```powershell
$env:CARGO_TARGET_DIR = "C:\universalmail-target"
cd src-tauri
cargo build --release
```

4. Launch `C:\universalmail-target\release\universalmail.exe`!

## Step 3: Connect Gmail (1-Click OAuth)

1. Open `https://console.cloud.google.com` and create a new project named `UniversalMail`.
2. Go to **APIs & Services** -> **Library** -> enable **Gmail API** and **Google Calendar API**.
3. Go to **Google Auth platform** (OAuth consent screen) -> **External** -> under **Test users**, add your Gmail addresses -> **Save**.
4. Go to **Clients / Credentials** -> **Create Client** -> **Desktop app** -> click **Download JSON**.
5. In UniversalMail, click **Gmail** -> **Upload client_secret.json** -> click **Sign in with Google (pick account)**.

## Step 4: Connect Zoho Mail (30 Seconds)

1. Open `https://accounts.zoho.com` -> **Security** -> **App Passwords** -> generate a password.
2. In UniversalMail, click **+ Add Account** -> **Zoho** -> pick your region (`.com`, `.eu`, `.in`, `.com.au`) -> enter email + App Password -> **Connect**.

## Step 5: Connect Outlook / Microsoft 365

1. Open `https://portal.azure.com/#view/Microsoft_AAD_RegisteredApps/ApplicationsListBlade` -> **New registration**.
2. Choose **Accounts in any organizational directory and personal Microsoft accounts**.
3. Redirect URI: **Public client/native (mobile & desktop)** -> `http://127.0.0.1` -> **Register**.
4. Copy the **Application (client) ID**, paste it in UniversalMail under **Outlook** -> **OAuth Client ID** -> click **Sign in with Microsoft**.

## Useful Keyboard Shortcuts

- `Ctrl + K`: Command Palette
- `Ctrl + +` / `Ctrl + -` / `Ctrl + 0`: Native UI Zoom
- `C`: Compose new message
- `U`: Unified Inbox
- `G`: Unified Calendar
- `J` / `K`: Next / Previous email
- `E`: Archive | `S`: Star | `#`: Trash
