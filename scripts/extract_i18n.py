#!/usr/bin/env python3
"""
SpaceBrowser & SpaceIDE i18n String Extractor
--------------------------------------------
Scans `src/*.rs` for `i18n::tr("...")` keys (and optionally discovers unwrapped
egui UI strings with `--discover-ui`), updates `languages/en.json`, and reports
translation coverage across all `languages/*.json` language packs.

Usage:
    python3 scripts/extract_i18n.py                 # Sync en.json & check coverage
    python3 scripts/extract_i18n.py --discover-ui   # Also list unwrapped UI strings
"""

import argparse
import glob
import json
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SRC_DIR = os.path.join(ROOT, "src")
LANG_DIR = os.path.join(ROOT, "languages")

TR_PATTERN = re.compile(r'\bi18n::tr\(\s*"((?:[^"\\]|\\.)*)"\s*\)')
UI_PATTERN = re.compile(
    r'\.(?:menu_button|button|checkbox|selectable_label|on_hover_text)\s*\([^"\n]*?"((?:[^"\\]|\\.)*)"'
)


def unescape_rust_str(s: str) -> str:
    return (
        s.replace('\\"', '"')
        .replace("\\n", "\n")
        .replace("\\t", "\t")
        .replace("\\\\", "\\")
    )


def extract_tr_keys() -> list[str]:
    keys: set[str] = set()
    for rs_path in sorted(glob.glob(os.path.join(SRC_DIR, "**", "*.rs"), recursive=True)):
        with open(rs_path, "r", encoding="utf-8") as f:
            content = f.read()
        for m in TR_PATTERN.finditer(content):
            keys.add(unescape_rust_str(m.group(1)))
    return sorted(keys)


def discover_ui_strings() -> list[str]:
    found: set[str] = set()
    for rs_path in sorted(glob.glob(os.path.join(SRC_DIR, "**", "*.rs"), recursive=True)):
        with open(rs_path, "r", encoding="utf-8") as f:
            content = f.read()
        for m in UI_PATTERN.finditer(content):
            val = unescape_rust_str(m.group(1)).strip()
            if len(val) >= 2 and any(c.isalpha() for c in val):
                found.add(val)
    return sorted(found)


def main() -> int:
    parser = argparse.ArgumentParser(description="Extract i18n keys for SpaceBrowser & SpaceIDE")
    parser.add_argument("--discover-ui", action="store_true", help="Print unwrapped UI string candidates")
    parser.add_argument("--write-en", action="store_true", help="Merge extracted tr() keys into languages/en.json")
    args = parser.parse_args()

    tr_keys = extract_tr_keys()
    print(f"Found {len(tr_keys)} i18n::tr(...) keys in src/")

    en_path = os.path.join(LANG_DIR, "en.json")
    if os.path.isfile(en_path):
        with open(en_path, "r", encoding="utf-8") as f:
            en_data = json.load(f)
    else:
        en_data = {
            "code": "en",
            "name": "English",
            "native_name": "English",
            "flag": "🇬🇧",
            "local_home": "home.space",
            "local_directory": "space://directory",
            "local_sites": [],
            "strings": {},
        }

    if args.write_en:
        strings = en_data.setdefault("strings", {})
        added = 0
        for k in tr_keys:
            if k not in strings:
                strings[k] = k
                added += 1
        en_data["strings"] = dict(sorted(strings.items()))
        os.makedirs(LANG_DIR, exist_ok=True)
        with open(en_path, "w", encoding="utf-8") as f:
            json.dump(en_data, f, ensure_ascii=False, indent=2)
            f.write("\n")
        print(f"Updated {en_path} (+{added} new keys, total {len(en_data['strings'])})")

    # Report coverage for all language packs
    master_keys = set(en_data.get("strings", {}).keys()) | set(tr_keys)
    if os.path.isdir(LANG_DIR):
        print("\nLanguage pack coverage:")
        for pack_path in sorted(glob.glob(os.path.join(LANG_DIR, "*.json"))):
            with open(pack_path, "r", encoding="utf-8") as f:
                pack = json.load(f)
            p_strings = pack.get("strings", {})
            covered = sum(1 for k in master_keys if k in p_strings and p_strings[k].strip())
            pct = (100.0 * covered / len(master_keys)) if master_keys else 100.0
            print(
                f"  {os.path.basename(pack_path):12s} "
                f"{pack.get('native_name', '?'):16s} "
                f"{covered:3d}/{len(master_keys):3d} ({pct:5.1f}%)  "
                f"local_sites={len(pack.get('local_sites', []))}"
            )

    if args.discover_ui:
        candidates = [s for s in discover_ui_strings() if s not in master_keys]
        print(f"\nUnwrapped UI string candidates ({len(candidates)}):")
        for s in candidates[:120]:
            print(f"  - {s}")

    return 0


if __name__ == "__main__":
    sys.exit(main())
