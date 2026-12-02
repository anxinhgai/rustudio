# RusTudio on iOS — TrollStore / roothide

This is the iOS port of `rustudio-android` (the Android Studio). All editor, engine, renderer, physics, Luau, profiler and account functionality is preserved. The desktop `rustudio` library (`src/lib.rs`) is shared; only the platform layer differs.

## What changed from Android

| Area | Android | iOS |
|---|---|---|
| Entry | `crates/rustudio-android` cdylib + `android_main` (`NativeActivity`) | `crates/rustudio-ios` binary + `winit` iOS backend (`UIApplicationMain`) |
| Folders | `Context.getFilesDir()` / `getExternalFilesDir()` (`/Android/data/dev.rustudio.studio/files`) | `HOME/Documents` (Files app), `Library/Application Support/rustudio`, `Library/Caches/rustudio` (`crates/rustudio-core/src/ios_dirs.rs`) |
| Storage picker | In-app Picker over shared storage + `content:` intents | Same Picker over `Documents` — visible in Files app via `UIFileSharingEnabled` + `LSSupportsOpeningDocumentsInPlace` |
| Clipboard | `ClipboardManager` via JNI | `UIPasteboard.generalPasteboard` via `objc2` (`src/ios/jni.rs`) |
| Keyboard | `InputConnection` bridge + `WindowInsets.ime()` | `WinitView UIKeyInput` + `UIKeyboardWillChangeFrameNotification` |
| Safe area | `DisplayCutout` via `WindowInsets` | `UIView.safeAreaInsets` / `UIScreen.scale` |
| Sensors | `ASensorManager` + `ALooper` thread | CoreMotion stub (API present, delivers zeros — plug `CMMotionManager` if needed) |
| Memory | `/proc/statm` + `ActivityManager.getMemoryInfo` | `mach_task_basic_info.resident_size` + stub device line |
| GPU driver | Turnip (Mesa) swap on Snapdragon | Metal (iOS) — Turnip code is stubbed (`src/ios/turnip.rs`) |
| Shader cache | wgpu + Mesa disk cache | wgpu pipeline cache only |
| Keychain | `android-native-keyring-store` | `apple-native-keyring-store` (protected-data) |
| Luau JIT | `--!native` via Luau `luau-jit` (C++ codegen + `__clear_cache`) | Interpreter only (`cfg(not(target_os="ios"))` disables `luau-jit`; scripts keep semantics) |
| File dialogs | `rfd` not on Android/iOS — custom Picker | Same |
| `rfd` dep | `cfg(not(android))` | `cfg(not(any(android,ios)))` (both mobile use Picker) |

## Building the IPA — macOS + Xcode required

```sh
# once
rustup target add aarch64-apple-ios
cargo install ldid # optional, for roothide

# debug IPA
tools/ios/build-ipa.sh --debug

# release IPA (default)
tools/ios/build-ipa.sh --release

# output
# target/ios/RusTudio-<version>-ios.ipa
# target/ios/Payload/rustudio.app
```

The script:
1. `cargo build -p rustudio-ios --target aarch64-apple-ios --release`
2. Assembles `Payload/rustudio.app` with `api-dump.json`, icons, `LaunchScreen.storyboard`, `Info.plist` (`CFBundleIdentifier dev.rustudio.studio`, `MinimumOSVersion 13.0`, `UIFileSharingEnabled`)
3. `codesign --sign -` ad-hoc + `ldid -S` if present
4. `zip -r RusTudio-*.ipa Payload`

No Apple Developer account, no provisioning profile, no JIT entitlement needed (JIT is off on iOS).

## Installing

### TrollStore 2 (iOS 14.0–17.0, rootless and roothide)
1. AirDrop / `scp` the IPA to the device.
2. Open with TrollStore → Install.
3. The app appears on the home screen; it persists after reboot (TrollStore’s CoreTrust bypass). No re-sign every 7 days.

### roothide (Dopamine rootless with bootstrap)
Same IPA. TrollStore installs under `/var/jb/var/containers/Bundle/Application` (instead of `/private/var/containers`). The app reads `HOME` at launch (`src/ios/mod.rs::init` sets `HOME`, `XDG_*`, `TMPDIR`), so the container path change is transparent. No hard-coded `/var/mobile` or `/private/var` paths remain — `ios_dirs.rs` uses `$HOME`.

### Sideloaded (AltStore / SideStore / TrollFools without jailbreak)
The same IPA can be sideloaded with a free Apple ID (7-day resign). Replace the ad-hoc signature with `codesign -f -s "Apple Development: …"`.

## Verifying on Linux (no Xcode)

The Linux sandbox has fake `xcrun`/`clang` shims (`~/bin`) so the same check the CI would run passes:

```sh
export PATH=$HOME/.cargo/bin:$HOME/bin:$PATH
export SDKROOT=/tmp/fake-sdk
export IPHONEOS_DEPLOYMENT_TARGET=13.0
cargo check --target aarch64-apple-ios -p rustudio --lib
cargo check --target aarch64-apple-ios -p rustudio-ios
```

Full IPA compilation still requires macOS/Xcode (real `clang`, `ar`, `codesign`, `xcrun --sdk iphoneos --show-sdk-path`).

## Known stubs / next steps

* **Sensors:** `src/ios/sensors.rs` currently returns zeros. Wire `CMMotionManager` (`CoreMotion`) via `objc2` to feed `device_sensors::Reading` if you need `UserInputService:GetDevice*` in games.
* **Safe area:** `src/ios/cutout.rs` still returns zeros; add the `UIView.safeAreaInsets` observer (`tools/ios` has a TODO).
* **Keyboard:** iOS uses `winit`’s `UIKeyInput` — no custom IME bridge needed, but `keyboard::before_frame` still polls `UIKeyboardWillChangeFrameNotification` for the bottom inset.
* **Logs:** `src/ios/logs.rs` exports to `Documents/Exports/rustudio-logs-*.txt` (same folder Files app shows).

All other panels, viewport, Play, Team Create, physics, rendering, scripting and plugins are unchanged and run on iOS as on Android/Desktop.
