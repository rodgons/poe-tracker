"""Checks the app's translations (ui/locales/<tag>.json) against English, the source of truth.

Fails (exit 1) on:
  - a key a translation has that English doesn't
  - a translation whose {placeholders} differ from English's
  - a plural missing a form its language needs
  - a key the code uses (data-i18n*, t('…'), tr("…")) that en.json doesn't have
Warns on keys a translation hasn't got yet (English stands in for them) and on English keys
nothing uses.

    python3 -I scripts/check_locales.py
"""
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LOCALES = ROOT / 'ui' / 'locales'
PLACEHOLDER = re.compile(r'\{(\w+)\}')
# the plural forms Intl.PluralRules gives for whole numbers (CLDR); unlisted languages need "other"
PLURALS = {
    'en': {'one', 'other'}, 'pt': {'one', 'other'}, 'es': {'one', 'other'}, 'de': {'one', 'other'},
    'it': {'one', 'other'}, 'fr': {'one', 'other'}, 'ru': {'one', 'few', 'many', 'other'},
    'uk': {'one', 'few', 'many', 'other'}, 'pl': {'one', 'few', 'many', 'other'},
    'ja': {'other'}, 'ko': {'other'}, 'zh': {'other'}, 'th': {'other'},
}

errors, warnings = [], []


def load(path):
    try:
        data = json.loads(path.read_text(encoding='utf-8'))
    except json.JSONDecodeError as e:
        errors.append(f'{path.name}: not valid JSON: {e}')
        return {}
    if not isinstance(data.get('_meta.name'), str):
        errors.append(f'{path.name}: needs "_meta.name", the language\'s name in itself')
    return {k: v for k, v in data.items() if not k.startswith('_meta.')}


def forms(value):
    return value.values() if isinstance(value, dict) else [value]


def placeholders(value):
    return set().union(*(set(PLACEHOLDER.findall(s)) for s in forms(value) if isinstance(s, str)))


def check_translation(tag, strings, english):
    needed = PLURALS.get(tag.split('-')[0].lower(), {'other'})
    for key, value in strings.items():
        if key not in english:
            errors.append(f'{tag}: "{key}" isn\'t an English key')
            continue
        ref = english[key]
        if isinstance(value, dict) != isinstance(ref, dict) and not isinstance(ref, dict):
            errors.append(f'{tag}: "{key}" is a plural, but English isn\'t')
            continue
        if isinstance(value, dict):
            missing = needed - set(value)
            if missing:
                errors.append(f'{tag}: plural "{key}" needs the forms {sorted(missing)}')
        if not all(isinstance(s, str) for s in forms(value)):
            errors.append(f'{tag}: "{key}" must be text, or an object of plural forms')
            continue
        if placeholders(value) != placeholders(ref):
            errors.append(f'{tag}: "{key}" has {sorted(placeholders(value))}, English has {sorted(placeholders(ref))}')
    missing = [k for k in english if k not in strings]
    if missing:
        warnings.append(f'{tag}: {len(missing)} key(s) not translated yet (English shows): ' + ', '.join(missing[:12]) + (' …' if len(missing) > 12 else ''))


# the keys the code asks for: exact keys, and prefixes of keys built in JS (t(`gemState.${st}`))
UI_KEY = re.compile(r'''data-i18n(?:-[a-z-]+)?="([^"$]+)"''')
# 'ns.key' or 'ns.key', and `ns.part.${…}` for a key built in JS
JS_QUOTED = re.compile(r"""['"`]([a-z][A-Za-z]*(?:\.[A-Za-z0-9]+)*)(\.\$\{|['"`])""")
RUST_KEY = re.compile(r'''\btr\(\s*"([^"]+)"''')


def used_keys(english):
    exact, prefixes = set(), set()
    namespaces = {k.split('.')[0] for k in english}
    for path in sorted((ROOT / 'ui').glob('*.html')) + sorted((ROOT / 'ui').glob('*.js')):
        text = path.read_text(encoding='utf-8')
        exact |= set(UI_KEY.findall(text))
        for key, end in JS_QUOTED.findall(text):
            dynamic = end == '.${'
            if key.split('.')[0] not in namespaces or (not dynamic and '.' not in key):
                continue  # some other string (a file name, a CSS class, a word)
            (prefixes if dynamic else exact).add(key + '.' if dynamic else key)
    for path in sorted((ROOT / 'src-tauri' / 'src').glob('*.rs')) + sorted((ROOT / 'core' / 'src').glob('*.rs')):
        exact |= set(RUST_KEY.findall(path.read_text(encoding='utf-8')))
    return exact, prefixes


def main():
    english = load(LOCALES / 'en.json')
    for path in sorted(LOCALES.glob('*.json')):
        if path.stem != 'en':
            check_translation(path.stem, load(path), english)
    exact, prefixes = used_keys(english)
    for key in sorted(exact):
        if key not in english:
            errors.append(f'code uses "{key}", which en.json doesn\'t have')
    for prefix in sorted(prefixes):
        if not any(k.startswith(prefix) for k in english):
            errors.append(f'code builds keys starting "{prefix}", but en.json has none')
    unused = [k for k in english if k not in exact and not any(k.startswith(p) for p in prefixes)]
    if unused:
        warnings.append(f'en: {len(unused)} key(s) nothing seems to use: ' + ', '.join(unused))
    for w in warnings:
        print(f'warning: {w}')
    for e in errors:
        print(f'error: {e}')
    print(f'{len(english)} English keys, {len(list(LOCALES.glob("*.json")))} languages: '
          f'{len(errors)} error(s), {len(warnings)} warning(s)')
    sys.exit(1 if errors else 0)


if __name__ == '__main__':
    main()
