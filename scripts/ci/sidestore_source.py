"""Writes the SideStore (and AltStore) source of the iOS application: one app, whose only
version is the one just built. What it declares is read from the IPA itself, because the
store refuses an application that does not match its source.

usage: sidestore_source.py <ipa> <download-url> <icon-url> <out.json>
"""

import datetime
import json
import os
import plistlib
import re
import sys
import zipfile


def info_plist(ipa):
    with zipfile.ZipFile(ipa) as archive:
        name = next(n for n in archive.namelist() if re.fullmatch(r"Payload/[^/]+\.app/Info\.plist", n))
        return plistlib.loads(archive.read(name))


def source(info, size, download_url, icon_url, date):
    privacy = {key: value for key, value in info.items() if key.endswith("UsageDescription")}
    version = {
        "version": info["CFBundleShortVersionString"],
        "buildVersion": info["CFBundleVersion"],
        "date": date,
        "downloadURL": download_url,
        "size": size,
        "minOSVersion": info.get("MinimumOSVersion", "14.0"),
    }
    app = {
        "name": "Mixtape",
        "bundleIdentifier": info["CFBundleIdentifier"],
        "developerName": "iSweat",
        "localizedDescription": "Your music services in one player.",
        "iconURL": icon_url,
        "versions": [version],
        "appPermissions": {"entitlements": [], "privacy": privacy},
    }
    return {"name": "Mixtape", "identifier": "io.github.isweat.mixtape.source", "apps": [app], "news": []}


def main():
    ipa, download_url, icon_url, out = sys.argv[1:]
    today = datetime.date.today().isoformat()
    with open(out, "w", encoding="utf-8") as file:
        json.dump(source(info_plist(ipa), os.path.getsize(ipa), download_url, icon_url, today), file, indent=2)


if __name__ == "__main__":
    main()
