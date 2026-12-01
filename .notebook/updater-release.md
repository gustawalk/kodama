# Signed desktop updates

- `src/useUpdater.ts` checks Tauri's configured updater endpoint on packaged startup and from Settings > General. The update prompt shows `Update.body` and installation only starts after confirmation.
- `src-tauri/tauri.conf.json` embeds Kodama's updater public key and the GitHub Release `updater.json` endpoint. The corresponding private key is kept outside Git and supplied to CI through `KODAMA_TAURI_SIGNING_PRIVATE_KEY` and `KODAMA_TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.
- `.github/workflows/build-desktop.yml` builds signed NSIS, macOS app archive, AppImage, and Debian artifacts. `scripts/generate-updater-manifest.mjs` uses `linux-x86_64-deb` for Debian installs and keeps AppImage at `linux-x86_64` for existing clients. Tauri checks the installer-specific key first.
- Keep frontend and Rust plugin minor versions aligned. The Tauri bundler rejects mismatched `@tauri-apps/plugin-*` and `tauri-plugin-*` versions.
- `src/App.css` has theme-level `html[data-kodama-theme] [data-slot="alert-dialog-content"]` rules after component styles. Keep update dialog overrides below those rules so its width and interior padding are not replaced by the shared alert dialog styling.
- Release preparation aligns `package.json`, `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, and `src-tauri/tauri.conf.json`; the tag's `docs/releases/vX.Y.Z.md` is the update prompt body. `docs/releases/README.md` keeps newest notes open in `<details>` and older notes closed; the main README links to the release history without embedding patch notes.
- `src/releaseNotes.ts` bundles versioned Markdown notes as raw text for the Settings > General history dialog. Add the next release file to its import list when preparing a version.
