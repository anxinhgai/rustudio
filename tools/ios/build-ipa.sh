#!/bin/sh
# Builds RusTudio.ipa for TrollStore / roothide — run on macOS with Xcode.
#
#   tools/ios/build-ipa.sh                 # aarch64 IPA, ad-hoc signed
#   tools/ios/build-ipa.sh --release       # release build (default)
#   tools/ios/build-ipa.sh --debug
#   tools/ios/build-ipa.sh --no-sign       # leave unsigned (TrollStore will fake-sign)
#
# Output: target/ios/RusTudio-<version>-ios.ipa and target/ios/Payload/rustudio.app
#
# TrollStore: open the IPA in TrollStore (or ` TrollStore install` via SSH).
# roothide: install the same IPA; the app container is under /var/jb/var/containers/Bundle/Application
#           so HOME is already the roothide path — no path hardcoding.
# Dopamine / palera1n: same IPA, no extra entitlements needed (JIT is off on iOS).
#
# Requires: Xcode 15+, Rust aarch64-apple-ios target, ldid (optional, for roothide).

set -eu
cd "$(dirname "$0")/../.."
ROOT=$(pwd)

MODE=release
SIGN=1
for a in "$@"; do
  case "$a" in
    --release) MODE=release ;;
    --debug) MODE=debug ;;
    --no-sign) SIGN=0 ;;
    *) echo "unknown option: $a" >&2; exit 2 ;;
  esac
done

VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
BUILD=$(git rev-parse --short HEAD 2>/dev/null || echo unknown)
export IPHONEOS_DEPLOYMENT_TARGET=13.0

TRIPLE=aarch64-apple-ios
rustup target add "$TRIPLE" >/dev/null 2>&1 || true

echo "==> cargo build -p rustudio-ios --target $TRIPLE --$MODE"
if [ "$MODE" = release ]; then
  cargo build -p rustudio-ios --target "$TRIPLE" --release --locked
  BIN="target/$TRIPLE/release/rustudio"
else
  cargo build -p rustudio-ios --target "$TRIPLE" --locked
  BIN="target/$TRIPLE/debug/rustudio"
fi

OUT="$ROOT/target/ios"
APP="$OUT/Payload/rustudio.app"
rm -rf "$APP"
mkdir -p "$APP"

cp "$BIN" "$APP/rustudio"
chmod +x "$APP/rustudio"

# iOS resources — api-dump.json is shipped inside the .app bundle (ios_dirs::resource_dir)
cp api-dump.json "$APP/api-dump.json"
if [ -d plugins ]; then
  cp -R plugins "$APP/plugins"
fi

# Legacy bundle icons work without an Xcode project / compiled asset catalog.
# The logical sizes are 60 pt (iPhone), 76 pt and 83.5 pt (iPad); the files
# below contain the actual pixels required at each Retina scale.
ICON_SRC="assets/icons/rustudio-1024.png"
for spec in \
  "120 AppIcon60x60@2x.png" \
  "180 AppIcon60x60@3x.png" \
  "76 AppIcon76x76.png" \
  "152 AppIcon76x76@2x.png" \
  "167 AppIcon83.5x83.5@2x.png"
do
  set -- $spec
  sips -z "$1" "$1" "$ICON_SRC" --out "$APP/$2" >/dev/null
done

# Info.plist
sed "s/@VERSION@/${VERSION}/g" tools/ios/Info.plist > "$APP/Info.plist"
plutil -lint "$APP/Info.plist" >/dev/null

# Compile the launch screen. UILaunchStoryboardName looks for a storyboardc,
# not the uncompiled Interface Builder source.
STORYBOARD="$OUT/LaunchScreen.storyboard"
cat > "$STORYBOARD" <<'XML'
<?xml version="1.0" encoding="UTF-8"?>
<document type="com.apple.InterfaceBuilder3.CocoaTouch.Storyboard.XIB" version="3.0" toolsVersion="22505" targetRuntime="iOS.CocoaTouch" propertyAccessControl="none" useAutolayout="YES" launchScreen="YES" useTraitCollections="YES" useSafeAreas="YES" colorMatched="YES" initialViewController="01J-lp-oVM">
    <device id="retina6_1" orientation="portrait" appearance="light"/>
    <dependencies>
        <deployment identifier="iOS"/>
        <plugIn identifier="com.apple.InterfaceBuilder.IBCocoaTouchPlugin" version="22504"/>
    </dependencies>
    <scenes>
        <scene sceneID="EHf-IW-A2E"><objects><viewController id="01J-lp-oVM" sceneMemberID="viewController"><view key="view" contentMode="scaleToFill" id="Ze5-6b-2t3"><rect key="frame" x="0.0" y="0.0" width="414" height="896"/><autoresizingMask key="autoresizingMask" widthSizable="YES" heightSizable="YES"/><color key="backgroundColor" white="1" alpha="1" colorSpace="custom" customColorSpace="genericGamma22GrayColorSpace"/></view></viewController><placeholder placeholderIdentifier="IBFirstResponder" id="iYj-Kq-Ea1" userLabel="First Responder" sceneMemberID="firstResponder"/></objects></scene>
    </scenes>
</document>
XML
xcrun ibtool --compile "$APP/LaunchScreen.storyboardc" "$STORYBOARD"

# Strip debug symbols for release
if [ "$MODE" = release ] && command -v xcrun >/dev/null 2>&1; then
  xcrun strip -u -r "$APP/rustudio" 2>/dev/null || true
fi

# Ad-hoc code sign (required for iOS to launch; TrollStore replaces it with fake CoreTrust)
if [ "$SIGN" = 1 ] && command -v codesign >/dev/null 2>&1; then
  # Entitlements: no JIT, no special privileges. TrollStore ignores them but keep minimal.
  ENT="$OUT/entitlements.plist"
  cat > "$ENT" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>application-identifier</key><string>dev.rustudio.studio</string>
  <key>get-task-allow</key><false/>
</dict></plist>
PLIST
  codesign --force --deep --sign - --entitlements "$ENT" "$APP" 2>/dev/null || codesign --force --sign - "$APP" || true
  # roothide: ldid -S for the jb app directory signature if ldid present
  if command -v ldid >/dev/null 2>&1; then
    ldid -S "$APP/rustudio" 2>/dev/null || true
  fi
fi

IPA="$OUT/RusTudio-${VERSION}-ios.ipa"
rm -f "$IPA"
(cd "$OUT" && zip -r -q "$IPA" Payload)
echo "IPA: $IPA"
echo "APP: $APP"
ls -lh "$IPA" "$APP/rustudio"
echo "Install: open $IPA in TrollStore, or trollstore install $IPA via SSH"
