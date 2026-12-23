# OPAssistant — Pure Rust Native OpenWrt Assistant

OPAssistant is a native Android app for managing OpenWrt routers. This fork ships a **pure Rust** implementation: the entire app is compiled to a native shared library and rendered with `egui` / `eframe` on `wgpu` (`android-native-activity`). There is **no WebView, no HTML/JavaScript/uni-app, no Tauri, and no Capacitor** in the released app.

> Legacy `uni-app` / Tauri / Capacitor files remain in the repository only as historical reference. The Android release artifact and CI are built solely from [`rust-app/`](rust-app/).

<p align="center">
  <img src="docs/screenshots/home.png" width="190" alt="Home" />
  <img src="docs/screenshots/statistics.png" width="190" alt="Statistics" />
  <img src="docs/screenshots/clients.png" width="190" alt="Clients" />
</p>
<p align="center">
  <img src="docs/screenshots/network-wireless.png" width="190" alt="Network" />
  <img src="docs/screenshots/apps.png" width="190" alt="App Center" />
  <img src="docs/screenshots/device-list.png" width="190" alt="Device List" />
  <img src="docs/screenshots/system-keyboard.png" width="190" alt="System keyboard for form input" />
</p>

## Features

- **Native Android UI** written in Rust with `egui` / `eframe` (wgpu renderer, `android-activity` NativeActivity). Single arm64 APK, ~7–8 MB, no JavaScript runtime.
- **OpenWrt ubus JSON-RPC** client over HTTP/HTTPS (`reqwest` + rustls). Supports IPv4, IPv6 literals, link-local IPv6 zone IDs (`fe80::1%wlan0` → `fe80::1%25wlan0`), bracket formatting for URLs, and custom ports.
- **Device list**: add / edit / delete routers, save multiple devices locally, connect with login and timeout handling; enabling HTTPS switches the standard port from 80 to 443 (and back when disabled; custom ports are preserved).
- **Home dashboard**: device info, firmware/kernel/architecture/target/uptime, live traffic chart, CPU/memory/temperature/connections/disk/online users, WAN/LAN/gateway/DNS, network ports with port-detail modal.
- **Statistics**: per-interface bandwidth and system load (1/5/15 min) charts with averages/peaks.
- **Clients**: user list with speed/status/usage, user detail modal, wireless clients.
- **Network**: interfaces (IPv4/IPv6/DHCP/static/traffic/uptime), devices (bridge/ethernet/carrier/speed/MTU/traffic), wireless radios and associated clients.
- **App Center**: Parental Control status summary, Routing Table, Processes, Startup Items, Reboot and Factory Reset confirmations.
- **Android safe-area / notch adaptation**: JNI queries `WindowInsets` (`systemBars | displayCutout | ime` on API 30+, legacy system window insets + cutout safe insets on API 24–29). Status bar, navigation bar, display cutouts and the system keyboard are respected by the header, page content, bottom tab bar, modals, and toast. Content never sits under the bottom interaction bar, notch or keyboard.
- **System font support**: loads `/system/fonts/NotoSansCJK-Regular.ttc` (and fallbacks) at startup so Chinese/Japanese/Korean labels render without bundling large font files.
- **Device system keyboard (IME)**: the app draws no keyboard of its own. Tapping an add/edit device field focuses a tiny transparent native `EditText` bridge on the Android UI thread (`ImeBridge.java`), opens the phone's own system keyboard, and syncs its text back into the Rust form state. Input types follow the field (numeric keypad for Port, password layout for Password, URI/no-suggestion text for Host).
- **Persistence**: devices, active device and password/HTTPS flags are stored in the app's internal data directory.

## Repository layout

```
rust-app/
  Cargo.toml             # eframe/egui 0.38, reqwest, jni; cargo-apk2 metadata
  Cargo.lock
  android/res/           # App theme, launcher icons
  android/java/com/bailangvvkruner/opassistant/ImeBridge.java # System IME bridge
  src/
    lib.rs               # Android entry point, insets loop, CJK font loading
    android_insets.rs    # JNI WindowInsets / DisplayCutout / IME query
    android_ime.rs       # JNI poll/focus bridge for the system keyboard
    app.rs               # App state machine, jobs, ubus actions, device CRUD
    api.rs               # ubus JSON-RPC + LuCI parsing, IPv4/IPv6 URL formatting
    store.rs             # Device persistence and URL selection
    ui.rs                # egui pages, widgets, charts, safe-area layout
    ui/modals.rs         # Modals, confirmation dialogs, keyboard-aware form layout
.github/workflows/ci.yml # Pure Rust Android build + release
docs/screenshots/        # Emulator screenshots (Android 14 x86_64, 390x844)
```

## Build locally

Requirements:

- Rust stable with the `aarch64-linux-android` target (eframe/egui 0.38 requires Rust ≥ 1.95)
- Android SDK platform 34, build-tools 34.0.0, platform-tools
- Android NDK r27b (`27.1.12297006`)
- JDK 17
- `cargo-apk2` 1.7.0

```bash
rustup target add aarch64-linux-android
cargo install cargo-apk2 --version 1.7.0 --locked

cd rust-app

# cargo-apk2 requires a release signing keystore. A debug keystore is fine for local builds.
keytool -genkeypair -v \
  -keystore debug.keystore -storepass android -alias androiddebugkey -keypass android \
  -keyalg RSA -keysize 2048 -validity 10000 \
  -dname "CN=OPAssistant,O=bailangvvkruner,C=CN"

export ANDROID_HOME=/path/to/android-sdk
export ANDROID_NDK_HOME=/path/to/android-ndk-r27b
export CARGO_APK_RELEASE_KEYSTORE="$PWD/debug.keystore"
export CARGO_APK_RELEASE_KEYSTORE_PASSWORD=android

cargo apk2 build --release --target aarch64-linux-android
# Output: target/release/apk/OPAssistant.apk
```

For an x86_64 emulator, install the `x86_64-linux-android` target and build with `--target x86_64-linux-android`.

## Verification

The Rust UI was exercised on an Android 14 (API 34) x86_64 emulator at a 390×844 phone viewport against a mock ubus JSON-RPC server:

- Device list, add/edit/delete flows, validation and persistence
- System keyboard on Host / Port / Password fields: AOSP keyboard opens automatically, switches between text, numeric and password layouts, accepts typed IPv4/IPv6/host/port/password values, hides on Done/Back, reopens when the field is tapped again, and cleans up when the modal closes
- Login with a password entered through the system keyboard and live polling against the mock OpenWrt ubus endpoints
- Home, Statistics (bandwidth + load), Clients (user list + detail modal), Network (interfaces/devices/wireless), App Center, Processes, Startup Items, Routing Table
- Port detail, device menu, app menu, About, Parental Control, Reboot / Factory Reset / Delete confirmations
- Android 14 insets reported as `top=28px, bottom=48px` at 1.0 density (390×844) and `ime=330px/290px` when the system keyboard is visible; on a 1080×2400 @2.625 profile the same logic reports `top=136px, bottom=126px`. Header, tab bar, modals and system keyboard do not overlap the system bars.

The same code builds for arm64 with `cargo apk2`; CI publishes `OPAssistant-<tag>-android.apk` plus its SHA-256 on tagged releases.

## IPv6 / connectivity notes

- `ipv6.zipimg.cn` resolves to AAAA records only; an IPv4-only network cannot reach it. OPAssistant's device connection now normalizes bracketed IPv6 hosts, URL-encodes `%` zone identifiers, and disables forced IPv4-only resolvers.
- OPAssistant does not have an SSH client feature. Strings such as `ssh cnb-...@cnb.space` or `cnb-...@cnb.space` are not valid OPAssistant connection formats; use a dedicated SSH client for those endpoints.
