# Releasing LangGraph Builder

The application ID is `com.builder.langgraph`. The macOS build script uses it for `CFBundleIdentifier`, GPUI uses it for Linux windows, and the Windows process uses it as its AppUserModelID. Use the same ID for future installer or desktop metadata. Windows MSIX package identity and its certificate publisher have their own requirements.

## Before a release

- Keep the MIT license and the Inter font notice with the source. Verify redistribution terms when changing shipped assets or dependencies.
- Review tracked files and keep local SQLite files, API keys, logs, exported user workflows, and signing credentials outside the repository. Commit both dependency lockfiles.
- Update the quick start and screenshots when the interface changes. Use the committed sample for screenshots and release tests.
- Document changes to workflow trust boundaries, model and MCP traffic, and approved Python execution.
- Run the locked Rust and Python tests and the workflow smoke test. Test first launch, import of an edited export, model setup, approval and resume, and a run on a clean machine. Record verified platforms in the release notes.

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
uv run --project runtime --locked python -m unittest discover -s runtime
cargo run --locked -- --smoke-test
```

## macOS signing and notarization

Install full Xcode, enroll in the Apple Developer Program, and obtain a **Developer ID Application** signing identity in your Keychain. Check available identities with `security find-identity -v -p codesigning`. Use a Mac and SDK that match the architectures you intend to ship.

Build with a Developer ID identity and a monotonically increasing build number. The script enables Hardened Runtime and timestamps a Developer ID build. A build without `SIGN_IDENTITY` uses ad hoc signing for local testing.

```sh
SIGN_IDENTITY='Developer ID Application: Your Name (TEAMID)' \
  BUILD_NUMBER=1 ./scripts/build-macos-app.sh --release
```

Store notarization credentials interactively in a Keychain profile called `langgraph-notary`, using your Apple Developer credentials or App Store Connect API key.

```sh
xcrun notarytool store-credentials langgraph-notary
ditto -c -k --keepParent "dist/LangGraph Builder.app" dist/langgraph-notary-upload.zip
xcrun notarytool submit dist/langgraph-notary-upload.zip --keychain-profile langgraph-notary --wait
```

After Apple reports **Accepted**, review the submission log, staple the ticket to the app, and create a fresh ZIP for distribution.

```sh
xcrun stapler staple "dist/LangGraph Builder.app"
xcrun stapler validate "dist/LangGraph Builder.app"
spctl --assess --type execute --verbose "dist/LangGraph Builder.app"
ditto -c -k --keepParent "dist/LangGraph Builder.app" dist/langgraph-builder-macos.zip
shasum -a 256 dist/langgraph-builder-macos.zip
```

Launch a downloaded copy as a regular user on a clean Mac and exercise the Python worker and one approved workflow. Upload the stapled archive, SHA-256 checksum, and release notes to a versioned GitHub Release. [Apple notarization documentation](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution)

## Linux and Windows packages

Before adding binaries to a release, build and test natively on each operating system. On Linux, package a matching `com.builder.langgraph.desktop` entry and test on the advertised Wayland or X11 configurations. On Windows, use an installer or shortcut that carries the app's AppUserModelID, and verify the installer and Portable Python worker on a clean Windows machine.

The current worker and command-preset coverage has been verified on macOS. Confirm uv and Python discovery, the available terminal presets, workspace permissions, and process cancellation on each additional platform.
