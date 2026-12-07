# Contributing to UniversalMail

Thank you for considering contributing to UniversalMail!

## Prerequisites (Windows 10/11 x64)

- **Node.js** 20+ (LTS or newer) and `npm`
- **Rust** 1.80+ (via [rustup](https://rustup.rs/))
- **Visual Studio C++ Build Tools** (MSVC v143+ & Windows 10/11 SDK)
- **OpenSSL 3.x / 4.x (Win64)** (e.g., via `choco install openssl` or Shining Light OpenSSL Win64) for `libsqlite3-sys` `bundled-sqlcipher`
- **Microsoft Edge WebView2 Runtime** (pre-installed on Windows 11)

---

## Local Development Setup

1. **Clone the repository**:
   ```powershell
   git clone https://github.com/MIANHANZALA/UniversalMail.git
   cd UniversalMail
   ```

2. **Install frontend dependencies**:
   ```powershell
   npm ci
   ```

3. **Configure local Google OAuth (optional for UI work, required for live Gmail sync)**:
   - Copy `credentials/google-oauth.example.json` to `credentials/google-oauth.json` and fill in your own Google Cloud Desktop OAuth credentials (see [INSTALL.md](INSTALL.md)).
   - Never commit `credentials/google-oauth.json`.

4. **Stage OpenSSL DLL and set build environment**:
   ```powershell
   New-Item -ItemType Directory -Force -Path "src-tauri\runtime-dlls" | Out-Null
   Copy-Item "C:\Program Files\OpenSSL-Win64\bin\libcrypto-*.dll" "src-tauri\runtime-dlls\" -Force

   $env:OPENSSL_DIR = "C:\Program Files\OpenSSL-Win64"
   $env:OPENSSL_LIB_DIR = "C:\Program Files\OpenSSL-Win64\lib\VC\x64\MD"
   $env:LIB = "C:\Program Files\OpenSSL-Win64\lib\VC\x64\MD;" + $env:LIB
   ```

5. **Run in development mode**:
   ```powershell
   npm run tauri dev
   ```

---

## Running Tests & Checks

```powershell
# Frontend type checking & Svelte diagnostics
npm run check

# Frontend unit & component tests (Vitest)
npm test

# Rust formatting & unit/integration tests (includes SQLCipher + FTS5 + OAuth mocks)
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo test --manifest-path src-tauri/Cargo.toml
```

---

## Building the Production Windows Installer

```powershell
npm run build
npm run tauri build -- --bundles nsis
```

The NSIS installer is generated at `src-tauri\target\release\bundle\nsis\UniversalMail_<version>_x64-setup.exe`.

---

## Coding Standards & Pull Request Process

- **Gmail-Only Scope**: Do not add IMAP, SMTP, Outlook, or generic multi-provider abstractions.
- **Security Boundary**: Keep all OAuth, tokens, SQLCipher queries, HTML sanitization (`ammonia`), and attachment validation in Rust (`src-tauri/src/`). Never expose tokens or keys to Svelte or logs.
- **No Secrets**: Never commit `.env`, `credentials/google-oauth.json`, `.db` files, or personal data.
- **PR Checklist**:
  1. Keep changes focused and modular.
  2. Run `npm run check`, `npm test`, `cargo fmt --check`, and `cargo test`.
  3. Update documentation if user-facing behavior or configuration changes.
  4. Fill out the Pull Request template cleanly.
