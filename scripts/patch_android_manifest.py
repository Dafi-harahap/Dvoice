#!/usr/bin/env python3
"""Injects RECORD_AUDIO, MODIFY_AUDIO_SETTINGS, and usesCleartextTraffic into Tauri's generated AndroidManifest.xml."""

from pathlib import Path
import re
import sys
import xml.etree.ElementTree as ET

MANIFEST = Path("src-tauri/gen/android/app/src/main/AndroidManifest.xml")


def main() -> None:
    if not MANIFEST.exists():
        print(f"Manifest not found at {MANIFEST}", file=sys.stderr)
        sys.exit(1)

    xml = MANIFEST.read_text(encoding="utf-8")

    perms = [
        ("android.permission.RECORD_AUDIO", '<uses-permission android:name="android.permission.RECORD_AUDIO" />'),
        ("android.permission.MODIFY_AUDIO_SETTINGS", '<uses-permission android:name="android.permission.MODIFY_AUDIO_SETTINGS" />'),
    ]
    for perm_name, tag in perms:
        if perm_name not in xml:
            xml = xml.replace("<application", f"    {tag}\n    <application", 1)

    if "android:usesCleartextTraffic=" in xml:
        xml = re.sub(
            r'android:usesCleartextTraffic="[^"]*"',
            'android:usesCleartextTraffic="true"',
            xml,
            count=1,
        )
    else:
        xml = xml.replace("<application", '<application\n        android:usesCleartextTraffic="true"', 1)

    ET.fromstring(xml)
    MANIFEST.write_text(xml, encoding="utf-8")
    print(f"Patched and validated {MANIFEST} successfully.")


if __name__ == "__main__":
    main()
