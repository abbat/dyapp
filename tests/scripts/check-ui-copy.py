"""Enforce reviewed Desktop and prototype interface-copy rules."""

from __future__ import annotations

import json
from pathlib import Path
import re
import subprocess
import sys
import tomllib

ROOT = Path(__file__).resolve().parents[2]
BASELINES = ROOT / "tests/scripts/baselines.toml"
BUTTON_PARTS = {
    "action",
    "add",
    "approve",
    "back",
    "ban",
    "block",
    "cancel",
    "check",
    "choose",
    "clear",
    "close",
    "confirm",
    "copy",
    "create",
    "create-invite",
    "delete",
    "disconnect",
    "dismiss",
    "download",
    "edit",
    "finish",
    "forward",
    "hide",
    "import",
    "invite",
    "join",
    "later",
    "like",
    "link",
    "manage",
    "manual",
    "next",
    "open",
    "ok",
    "pass",
    "paste",
    "previous",
    "publish",
    "refresh",
    "remove",
    "report-problem",
    "retry",
    "save",
    "search",
    "select",
    "send",
    "share",
    "skip",
    "start",
    "stop",
    "submit",
    "unblock",
    "unlike",
    "unpass",
    "withdraw",
    "yes",
    "no",
}
VERBS = {
    "en": {
        "add",
        "back",
        "approve",
        "block",
        "cancel",
        "check",
        "choose",
        "clear",
        "close",
        "compare",
        "confirm",
        "continue",
        "copy",
        "create",
        "delete",
        "dismiss",
        "disconnect",
        "download",
        "edit",
        "finish",
        "forward",
        "go",
        "give",
        "hide",
        "import",
        "invite",
        "join",
        "keep",
        "later",
        "like",
        "link",
        "load",
        "manage",
        "mark",
        "next",
        "open",
        "pass",
        "paste",
        "previous",
        "publish",
        "read",
        "refresh",
        "remove",
        "reopen",
        "report",
        "restore",
        "return",
        "review",
        "preview",
        "retry",
        "save",
        "scan",
        "search",
        "select",
        "send",
        "share",
        "show",
        "skip",
        "start",
        "stop",
        "submit",
        "take",
        "unblock",
        "unlike",
        "unpass",
        "undo",
        "view",
        "withdraw",
        "write",
    },
    "ru": {
        "взять",
        "дать",
        "добавить",
        "включить",
        "вернуться",
        "выбрать",
        "заблокировать",
        "загрузить",
        "закрыть",
        "закрывать",
        "запретить",
        "изменить",
        "импортировать",
        "использовать",
        "назначить",
        "настроить",
        "начать",
        "обновить",
        "очистить",
        "опубликовать",
        "остановить",
        "открыть",
        "отменить",
        "отключить",
        "отправить",
        "отметить",
        "перейти",
        "переслать",
        "поделиться",
        "подключиться",
        "повторить",
        "показать",
        "прекратить",
        "присоединиться",
        "продолжить",
        "пропустить",
        "разблокировать",
        "разрешить",
        "создать",
        "сравнить",
        "скрыть",
        "сохранить",
        "убрать",
        "удалить",
        "управлять",
        "привязать",
        "проверить",
        "просмотреть",
        "прочитать",
        "сканировать",
        "скопировать",
        "сообщить",
        "подтвердить",
        "позже",
        "выберите",
        "копировать",
    },
}
PROPER = {
    "Android",
    "Chats",
    "Forced",
    "Colors",
    "Search",
    "Network",
    "Settings",
    "GitHub",
    "ID",
    "IDs",
    "JPEG",
    "Linux",
    "MLS",
    "Peer",
    "PNG",
    "QR",
    "SQLite",
    "TAR",
    "TLS",
    "UTC",
    "WebView",
    "Windows",
    "iOS",
    "macOS",
}
GLOSSARY = (
    re.compile(r"\bidentit(?:y|ies)\b", re.IGNORECASE),
    re.compile(r"\bid\b"),
    re.compile(r"\bидентичност\w*|\bличност\w*|выключ\w*", re.IGNORECASE),
)
WORD = re.compile(r"^[\w-]+", re.UNICODE)


def normalized(key: str) -> list[str]:
    return re.sub(r"([a-z])([A-Z])", r"\1-\2", key).lower().split(".")


def button_key(key: str) -> bool:
    if key.startswith("profile.value.") or key in {
        "linkReview.yes",
        "linkReview.no",
        "row.ok",
        "remove.confirm",
        "clear.later",
    }:
        return False
    parts = normalized(key)
    return "state" not in parts and parts[-1] in BUTTON_PARTS


def identifier(source: str, language: str, key: str, rule: str) -> str:
    return f"{source}:{language}:{key}:{rule}"


def sentence_error(language: str, text: str) -> bool:
    del language
    words = text.replace("{", " { ").replace("}", " } ").split()
    sentence_start = True
    for raw in words:
        word = raw.strip("….,:;!?()[]{}\"'“”")
        if word and any(character.isalpha() for character in word):
            if sentence_start:
                if word[0].islower() and word != "dyapp":
                    return True
                sentence_start = False
            elif (
                word not in PROPER and not word.isupper() and word[0].isupper()
            ):
                return True
        if raw.endswith((".", "!", "?", "…")):
            sentence_start = True
    return False


def wording_violations(entry: dict[str, str]) -> dict[str, str]:
    source, language, key, text = (
        entry["source"],
        entry["language"],
        entry["key"],
        entry["text"],
    )
    base = f"{source}:{language}:{key}"
    result = {}
    if any(pattern.search(text) for pattern in GLOSSARY):
        result[identifier(source, language, key, "glossary")] = (
            f"{base}: use the EN/RU client glossary: {text}"
        )
    if "!" in text or "！" in text:
        result[identifier(source, language, key, "punctuation")] = (
            f"{base}: do not use exclamation marks: {text}"
        )
    if button_key(key) and re.fullmatch(
        r"(?i:ok|okay|yes|no|да|нет)", text.strip()
    ):
        result[identifier(source, language, key, "button-word")] = (
            f"{base}: name the action instead of OK/Yes/No: {text}"
        )
    return result


def button_violations(entry: dict[str, str]) -> dict[str, str]:
    source, language, key, text = (
        entry["source"],
        entry["language"],
        entry["key"],
        entry["text"],
    )
    if not button_key(key):
        return {}
    result = {}
    base = f"{source}:{language}:{key}"
    first = WORD.match(text.strip())
    if first and first.group(0).lower() not in VERBS[language]:
        result[identifier(source, language, key, "button-verb")] = (
            f"{base}: button must start with a verb: {text}"
        )
    if len(text) > 48:
        result[identifier(source, language, key, "length")] = (
            f"{base}: button exceeds 48 characters: {len(text)}"
        )
    return result


def presentation_violations(entry: dict[str, str]) -> dict[str, str]:
    source, language, key, text = (
        entry["source"],
        entry["language"],
        entry["key"],
        entry["text"],
    )
    base = f"{source}:{language}:{key}"
    result = {}
    kind = (
        "title" if normalized(key)[-1] in {"title", "heading"} else "message"
    )
    if (button_key(key) or kind == "title") and sentence_error(language, text):
        result[identifier(source, language, key, "sentence-case")] = (
            f"{base}: use sentence case: {text}"
        )
    limit = 80 if kind == "title" else 320
    if not button_key(key) and len(text) > limit:
        result[identifier(source, language, key, "length")] = (
            f"{base}: {kind} exceeds {limit} characters: {len(text)}"
        )
    return result


def fixture_message(entry: dict[str, str]) -> bool:
    return entry["source"] == "prototype" and entry["key"].startswith(
        ("chat.m", "chat.first.m", "chat.request.m", "chats.c")
    )


def violations(entries: list[dict[str, str]]) -> dict[str, str]:
    result = {}
    for entry in entries:
        if fixture_message(entry):
            continue
        result.update(wording_violations(entry))
        result.update(button_violations(entry))
        result.update(presentation_violations(entry))
    return result


def copy_errors(
    entries: list[dict[str, str]], exceptions: set[str] | None = None
) -> list[str]:
    allowed = exceptions or set()
    found = violations(entries)
    errors = [message for key, message in found.items() if key not in allowed]
    errors.extend(
        f"stale UI copy exception; remove it from the "
        f"shrink-only budget: {key}"
        for key in sorted(allowed - found.keys())
    )
    return sorted(errors)


def catalogue_entries(
    source: str, values: dict[str, object]
) -> list[dict[str, str]]:
    entries = []
    for language in ("en", "ru"):
        catalogue = values[language]
        if not isinstance(catalogue, dict):
            raise ValueError(f"Missing {language} catalogue for {source}")
        for key, value in catalogue.items():
            texts = value.values() if isinstance(value, dict) else (value,)
            for text in texts:
                if not isinstance(text, str):
                    raise ValueError(
                        f"Invalid string {source}:{language}:{key}"
                    )
                entries.append(
                    {
                        "source": source,
                        "language": language,
                        "key": key,
                        "text": text,
                    }
                )
    return entries


def load_entries(root: Path) -> list[dict[str, str]]:
    desktop = {
        language: json.loads(
            (root / f"clients/desktop/ui/i18n/{language}.json").read_text()
        )
        for language in ("en", "ru")
    }
    prototype_path = root / "clients/desktop/prototype/strings.js"
    run = subprocess.run(
        [
            "node",
            str(root / "tools/web-lint/prototype-strings.mjs"),
            str(prototype_path),
        ],
        check=True,
        capture_output=True,
        text=True,
    )
    return catalogue_entries("desktop", desktop) + catalogue_entries(
        "prototype", json.loads(run.stdout)
    )


def main() -> int:
    baselines = tomllib.loads(BASELINES.read_text())
    exceptions = set(baselines.get("ui_copy", {}).get("exceptions", []))
    errors = copy_errors(load_entries(ROOT), exceptions)
    print(
        "\n".join(errors)
        or "UI copy follows the reviewed terminology and wording rules"
    )
    return bool(errors)


if __name__ == "__main__":
    sys.exit(main())
