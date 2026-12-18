#!/usr/bin/env python3
"""Injects RECORD_AUDIO, MODIFY_AUDIO_SETTINGS, and usesCleartextTraffic into Tauri's generated AndroidManifest.xml."""

from pathlib import Path
import sys

MANIFEST = Path("src-tauri/gen/android/app/src/main/AndroidManifest.xml")

def main() -> None:
    if not MANIFEST.exists():
        print(f"Manifest not found at {MANIFEST}", file=sys.stderr)
        sys.exit(1)

    xml = MANIFEST.read_text(encoding="utf-8")

    perms = [
        '<uses-permission android:name="android.permission.RECORD_AUDIO" />',
        '<uses-permission android:name="android.permission.MODIFY_AUDIO_SETTINGS" />',
    ]
    for p in perms:
        if p not in xml:
            xml = xml.replace("<application", f"    {p}\n    <application", 1)

    if 'android:usesCleartextTraffic="true"' not in xml:
        xml = xml.replace("<application", '<application\n        android:usesCleartextTraffic="true"', 1)

    MANIFEST.write_text(xml, encoding="utf-8")
    print(f"Patched {MANIFEST} successfully.")

if __name__ == "__main__":
    main()
