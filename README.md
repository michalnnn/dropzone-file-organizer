# DROPZONE

DROPZONE is a local desktop file organizer built with Tauri 2, React, TypeScript and Rust.

[![CI](https://github.com/michalnnn/dropzone-file-organizer/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/michalnnn/dropzone-file-organizer/actions/workflows/ci.yml)
[GitHub Releases](https://github.com/michalnnn/dropzone-file-organizer/releases)

## What works today

- Choose a folder with the native desktop dialog and scan its files locally.
- View file counts, sizes, categories, modification times in the scan data, and storage breakdowns.
- Stop a scan, browse its results and filter by category or name.
- Switch between dark and light themes.

Scanning reads metadata only. It never moves or deletes files. Links inside the selected folder are skipped, and inaccessible entries are counted as skipped. Smart Cleanup, duplicate detection and automation are planned features. Scan history currently lasts for the session.

## Platforms and downloads

The build matrix targets Windows, Ubuntu Linux and macOS on Apple Silicon and Intel. CI results determine which builds have been verified.

Download installers from [Releases](https://github.com/michalnnn/dropzone-file-organizer/releases) when a release has been published.

| Platform | Release files |
| --- | --- |
| Windows | MSI or NSIS installer |
| Linux | Debian package or AppImage |
| macOS | DMG for Apple Silicon or Intel |

On Windows, run the matching installer. On Debian or Ubuntu, install the downloaded `.deb` with `sudo apt install ./DROPZONE_*.deb` from its directory. An AppImage can be marked executable and launched from the file manager. On macOS, open the matching DMG and drag DROPZONE to Applications.

Release automation creates a draft for review. macOS builds are not configured for Developer ID signing or notarization. Review the build provenance and platform guidance before opening a downloaded app.

## Build from source

Install Node.js 24, pnpm 11.25.0, Rust stable and the [Tauri 2 platform prerequisites](https://v2.tauri.app/start/prerequisites/). Windows needs MSVC C++ Build Tools, a Windows SDK and WebView2. Ubuntu needs the WebKitGTK and related development packages listed in the [CI workflow](.github/workflows/ci.yml). macOS needs Xcode Command Line Tools.

```sh
pnpm install --frozen-lockfile
pnpm check:version
pnpm check:icons
pnpm build
cargo test --locked --manifest-path src-tauri/Cargo.toml
pnpm tauri dev
pnpm tauri build -- --locked
```

The icon set is generated from the existing DROPZONE artwork with `node make-icons.mjs` after installing dependencies. The source artwork is saved in `src-tauri/icons/source.png`.

## Releases

CI builds and tests each platform on pushes and pull requests to `main`, including installer builds for both macOS architectures. Rust tests run on the runner's native architecture. A pushed `v*` tag matching the versions in `package.json`, `src-tauri/Cargo.toml` and `src-tauri/tauri.conf.json` starts the release workflow. The platform jobs upload installers to one draft release. Initial 0.1.x releases are marked as prereleases.

After CI passes and the version is ready, create and push the matching tag from the intended commit. For the first release:

```sh
git tag -a v0.1.0 -m "DROPZONE v0.1.0"
git push origin v0.1.0
```

Review all platform jobs and the draft assets before publishing the release on GitHub.

## License

[MIT](LICENSE)
