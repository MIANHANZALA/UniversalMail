# Third-Party Notices and Licenses

UniversalMail is licensed under the MIT License (`LICENSE`). It incorporates or links against the following open-source components, each of which retains its own copyright and license terms:

| Component | License | Notes |
|---|---|---|
| **Tauri** (`tauri`, `tauri-build`, plugins) | Apache-2.0 OR MIT | Desktop application shell and Windows WebView2 integration |
| **Svelte** & **Vite** & **Tailwind CSS** | MIT | Frontend UI framework and build tooling |
| **Lucide** (`lucide-svelte`) | ISC | Vector icon set |
| **SQLCipher** (via `libsqlite3-sys` `bundled-sqlcipher`) | BSD-3-Clause | AES-256 encrypted SQLite database engine |
| **OpenSSL** (`libcrypto-*.dll`) | Apache-2.0 | Cryptographic provider used by SQLCipher on Windows; distributed unmodified alongside `UniversalMail.exe` |
| **SQLx** (`sqlx`) | Apache-2.0 OR MIT | Async SQLite driver and migrations |
| **Tokio** & **Reqwest** | MIT / Apache-2.0 OR MIT | Async runtime and HTTP client (`rustls-tls`) |
| **ammonia** | MIT OR Apache-2.0 | HTML sanitization for email bodies |
| **keyring** | MIT OR Apache-2.0 | Windows Credential Manager (DPAPI) integration |

For full license texts of Rust dependencies, run `cargo metadata` or inspect the upstream crates. For OpenSSL 3.x / 4.x, see the [Apache License 2.0](https://www.apache.org/licenses/LICENSE-2.0).
