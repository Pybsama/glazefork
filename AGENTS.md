# GlazeFork (`zgndia/glazefork`)

- **Branch layout:** Work directly on `main` (tracks `origin/main` on `zgndia/glazefork`; upstream is `glzr-io/glazewm`).
- **Build toolchain:** Requires nightly Cargo (`+nightly-2026-12-24`) and `$env:VERSION_NUMBER = '<semver>'` at compile time:
  ```powershell
  $env:VERSION_NUMBER = '<semver>'
  cargo +nightly-2026-12-24 build --release -p wm -p wm-watcher -p wm-cli --bin glazefork --bin glazefork-watcher --bin glazefork-cli
  ```
- **CI checks (`.github/workflows/lint-check.yaml`, Windows-only matrix):**
  - `cargo +nightly-2026-12-24 fmt --check`
  - `cargo +nightly-2026-12-24 clippy --all-targets --all-features -- -D warnings`
  - `cargo +nightly-2026-12-24 test --workspace --lib --bins --tests`
- **Local rebuild, install & relaunch:** Stop running `glazefork` and `glazefork-watcher` (`glazefork-cli command wm-exit`) before updating. After every release build, deploy `glazefork.exe`, `glazefork-watcher.exe`, and `glazefork-cli.exe` (to both `cli\glazefork-cli.exe` and `cli\glazefork.exe`) into `C:\Program Files\GlazeFork` via elevated copy, verify SHA256 hashes match, and relaunch persistently from `C:\Program Files\GlazeFork\glazefork.exe` via `Invoke-CimMethod -ClassName Win32_Process -MethodName Create` — never leave `C:\Program Files\GlazeFork` stale while running from `target\release\`.
- **Win32 & layout invariants:**
  - **Never send `WM_GETMINMAXINFO` cross-process:** Its `LPARAM` pointer is not marshaled across processes and crashes target apps. Track observed clamped frames post-`SetWindowPos` instead (see `handle_window_moved_or_resized.rs` and `position_getters.rs::distribute_tile_lengths`).
  - **`WH_KEYBOARD_LL` modifier tracking:** Use `GetAsyncKeyState` (not stale thread-local `GetKeyState`) and preserve physical modifier holds across `LLKHF_INJECTED` key-ups (`ModifierTracker` in `keyboard_hook.rs`), because remappers like PowerToys Keyboard Manager synthetically release `LWin` while holding `LAlt` during chords such as `Win+Q` (`Alt+F4`) -> `Win+T`.
  - **Transient browser fullscreen overlays:** Gecko's `MozillaTransitionWindowClass` must be excluded consistently in `manage_window`, `handle_window_focused` (before `confirm_fullscreen_taskbar`/`MarkFullscreenWindow`), and `window_listener.rs::should_pre_hide`, or browsers exit fullscreen or flash pure black instead of alpha-fading.
  - **Cross-process WebView2 cloaking (`CrossProcessChildHWND`):** WinUI3 + WebView2 apps render in an unowned top-level `Chrome_WidgetWin_1` (`WS_EX_NOREDIRECTIONBITMAP`) that does not inherit DWM cloaking. Sync verified bidirectional top-level `CrossProcessChildHWND` popups inside `NativeWindow::set_cloaked()` using `SetWindowPos` with `SWP_HIDEWINDOW` / `SWP_SHOWWINDOW | SWP_NOZORDER | SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS` (skipping hidden containers). Never use `SW_SHOWNA`/`HWND_TOP` (covers `ReunionWindowingCaptionControls`), never add `WS_EX_LAYERED`/`LWA_ALPHA` (breaks DWM composition), and never override the host's `HideMethod::Cloak` or `DwmProxy` slide animations.
  - **Shutdown & uncloak ordering:** Always call `WmState::restore_managed_windows()` **before** emitting `WmEvent::ApplicationExiting`, and `drop(wm)` **before** `clear_cloak_journal()`, so windows are never stranded cloaked on clean exit or Windows `WM_ENDSESSION`.
  - **Post-tile reconciliation fullscreen guard:** Any redraw or reconciliation path in `handle_window_moved_or_resized.rs` (including `shadow_borders` updates) must skip windows failing `is_valid && has_window_style(WS_CAPTION) && is_resizable && !is_native_borderless_fullscreen`, or fullscreen video players (e.g. YouTube in Zen) get re-tiled.
- **Animation & tiling entry points:** `packages/wm/src/animations/`, `packages/wm/src/traits/position_getters.rs`, `packages/wm/src/commands/window/move_window_in_direction.rs`, and `packages/wm/src/commands/general/platform_sync.rs`.
- **Local notes:** If a local `docs/KNOWN_ISSUES.md` exists, read it before investigating window launch flash or startup tiling delays (gitignored — never commit or push it).
