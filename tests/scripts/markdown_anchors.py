"""Shared Markdown anchor parsing for repository checks."""

from collections.abc import Iterator
import re

HEADING = re.compile(r"#{1,6}\s+(.*?)\s*#*\s*$")
HTML_ANCHOR = re.compile(r"""<a\s+(?:id|name)=["']([^"']+)["']""")


def prose(text: str, code: bool = False) -> Iterator[tuple[int, str]]:
    """Lines outside fenced code blocks; inline code dropped unless code."""
    fence = None
    for number, line in enumerate(text.splitlines(), 1):
        marker = re.match(r"\s{0,3}(`{3,}|~{3,})", line)
        if marker:
            if fence is None:
                fence = marker.group(1)
            elif marker.group(1).startswith(fence):
                fence = None
            continue
        if fence is None:
            yield number, line if code else re.sub(r"(`+).*?\1", "", line)


def anchors(text: str) -> set[str]:
    """GitHub heading slugs (duplicates get -1, -2, ...) and HTML ids."""
    found: set[str] = set()
    seen: dict[str, int] = {}
    for _, line in prose(text, code=True):
        found.update(HTML_ANCHOR.findall(line))
        heading = HEADING.match(line)
        if not heading:
            continue
        title = re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", heading.group(1))
        slug = re.sub(r"[^\w\- ]", "", title.lower()).replace(" ", "-")
        count = seen.get(slug, 0)
        seen[slug] = count + 1
        found.add(f"{slug}-{count}" if count else slug)
    return found
