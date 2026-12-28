#!/usr/bin/env python3
"""Save every static prototype screen, en and ru, at each width.

Runs under xvfb-run in the prototype image: loads
/<platform>/prototype/index.html?lang=X#screen from a loopback HTTP server
rooted at /assets in a WebKitGTK view and writes
/shots/<screen>-<lang>-<width>.png. The platform is desktop (default) or
android; optional screen names select a subset. Android shots also come in the
dark theme as <screen>-dark-... It also measures the gaps between visible
neighbouring blocks and writes them to /shots/layout.json for
check-layout.py.
"""

from __future__ import annotations

from collections.abc import Callable
import faulthandler
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import sys
import threading

from prototype_progress import Progress
from prototype_screens import ANDROID, DESKTOP

from typing import TYPE_CHECKING, cast

import gi

PHASE_LIMIT_SECONDS = 120
# GTK can block before its event loop can dispatch a failure timer.
faulthandler.dump_traceback_later(PHASE_LIMIT_SECONDS, exit=True)
print("prototype: importing GTK/WebKit", file=sys.stderr, flush=True)

gi.require_version("Gtk", "3.0")
gi.require_version("WebKit2", "4.1")
gi.require_version("JavaScriptCore", "4.1")
from gi.repository import Gio, GLib, Gtk  # noqa: E402 -- versions set

if TYPE_CHECKING:
    import webkit2_contracts as WebKit2
else:
    from gi.repository import WebKit2


class WebProcessExits:
    """Track direct WebKit children using stable Linux process descriptors."""

    def __init__(self) -> None:
        self.observers: dict[int, threading.Thread] = {}

    def discover(self) -> None:
        for task in Path("/proc/self/task").iterdir():
            try:
                children = (task / "children").read_text().split()
            except OSError:
                continue
            for child in children:
                self.attach(int(child))

    def collect(self) -> None:
        # A terminated process is already waitable or has been reaped. Bound
        # the handoff so another still-running child cannot stall shutdown.
        for observer in self.observers.values():
            observer.join(timeout=0.25)

    def attach(self, pid: int) -> None:
        previous = self.observers.get(pid)
        if previous is not None and previous.is_alive():
            return
        try:
            # Linux comm truncates executable names to 15 bytes.
            process_name = "WebKitWebProcess"[:15]
            if Path(f"/proc/{pid}/comm").read_text().strip() != process_name:
                return
            descriptor = os.pidfd_open(pid)
        except OSError:
            return

        observer = threading.Thread(
            target=self.observe, args=(pid, descriptor), daemon=True
        )
        self.observers[pid] = observer
        report_webkit_exit(pid, event="observing")
        observer.start()

    @staticmethod
    def observe(pid: int, descriptor: int) -> None:
        try:
            status = os.waitid(os.P_PIDFD, descriptor, os.WEXITED | os.WNOWAIT)
            if status is not None:
                report_webkit_exit(
                    pid, code=status.si_code, status=status.si_status
                )
        except ChildProcessError:
            report_webkit_exit(pid, missing="already reaped or not a child")
        except OSError as error:
            report_webkit_exit(pid, missing=str(error))
        finally:
            os.close(descriptor)


def report_webkit_exit(pid: int, **fields: int | str) -> None:
    print(
        f"prototype WebKit child exit: {json.dumps({'pid': pid, **fields})}",
        file=sys.stderr,
        flush=True,
    )


# Neighbouring visible blocks of one parent, stacked or side by side, closer
# than 12 px: the raw input of the layout criteria in check-layout.py.
MEASURE = """JSON.stringify((() => {
  const style = e => getComputedStyle(e);
  const box = e => {
    const s = style(e);
    if (s.display === 'none' || s.visibility === 'hidden'
        || s.position === 'absolute' || s.position === 'fixed') return null;
    const r = e.getBoundingClientRect();
    return r.width > 0 && r.height > 0 ? r : null;
  };
  const block = e => !/^(inline|contents|table-row|table-cell)/
      .test(style(e).display);
  const name = e => e.tagName.toLowerCase() + (e.id ? '#' + e.id
      : e.classList.length ? '.' + [...e.classList].join('.') : '');
  const scope = e => {
    for (let p = e.parentElement; p; p = p.parentElement)
      if (p.id) return '#' + p.id;
    return '';
  };
  const control = e => /^(BUTTON|INPUT|SELECT|TEXTAREA)$/.test(e.tagName);
  const framed = e => {
    const s = style(e);
    return control(e) || parseFloat(s.borderTopWidth) > 0
        || parseFloat(s.borderBottomWidth) > 0
        || !/^(transparent|rgba\\(0, 0, 0, 0\\))$/.test(s.backgroundColor);
  };
  const ident = e => e.classList.contains('full-id')
      || (e.tagName === 'CODE' && style(e).display === 'block');
  const found = [];
  if (location.pathname.includes('/android/')) {
    if (document.documentElement.dataset.screen
        !== (location.hash.slice(1) || 'profile'))
      throw new Error('Android prototype screen did not initialise');
    const viewport = document.documentElement;
    if (viewport.scrollWidth > viewport.clientWidth)
      throw new Error('Android horizontal page overflow: '
          + viewport.scrollWidth + ' > ' + viewport.clientWidth);
    for (const node of document.querySelectorAll('[hidden]')) {
      if (style(node).display !== 'none')
        throw new Error('Android hidden state overridden: ' + name(node));
    }
    for (const code of document.querySelectorAll('code')) {
      const labelled = code.getAttribute('aria-label')
          || code.getAttribute('aria-labelledby');
      if (!code.classList.contains('identifier') || !labelled
          || (code.textContent && !code.querySelector('.identifier-chunk')))
        throw new Error('Android identifier presentation missing: '
            + name(code));
    }
    for (const scrim of document.querySelectorAll('.scrim:not([hidden])')) {
      const cover = scrim.getBoundingClientRect();
      const dialog = scrim.querySelector('[role=dialog]')
          .getBoundingClientRect();
      if (cover.top > 0 || cover.left > 0
          || cover.right < innerWidth || cover.bottom < innerHeight)
        throw new Error('Android modal scrim does not cover viewport');
      if (dialog.bottom <= 0 || dialog.top >= innerHeight
          || (scrim.scrollTop === 0 && dialog.top < cover.top))
        throw new Error('Android modal starts outside reachable viewport');
    }
    for (const dialog of document.querySelectorAll('dialog[open]')) {
      const bounds = dialog.getBoundingClientRect();
      if (bounds.top < 0 || bounds.bottom > innerHeight
          || bounds.left < 0 || bounds.right > innerWidth)
        throw new Error('Android native dialog exceeds viewport');
    }
    const settings = document.getElementById('settings');
    if (!settings || settings.querySelector(
      'input, select, textarea, table, .list-item, [data-settings-open]'))
      throw new Error('Android Settings root contains preferences or rows');
    for (const pane of document.querySelectorAll('[data-collection-pane]')) {
      const list = pane.querySelector('tbody[role="rowgroup"]');
      const name = pane.dataset.collectionPane;
      if (!list || list.children.length > 32
          || ['search', 'status', 'previous', 'next', 'refresh'].some(
            key => !pane.querySelector('#settings-' + name + '-' + key)))
        throw new Error('Android collection presentation incomplete');
    }
    const language = document.getElementById('language');
    const choices = document.querySelectorAll(
      '#language-picker .choice-options .btn');
    if (!(language instanceof HTMLSelectElement)
        || !language.hidden || language.options[0]?.value !== ''
        || language.options.length < 2
        || language.options.length !== choices.length
        || [...language.options].some((option, index) =>
          !option.textContent.trim() || (index > 0 && !option.value)
          || option.textContent !== choices[index].textContent))
      throw new Error('Android language choice presentation incomplete');
    const year = document.getElementById('birth-year');
    if (year?.getBoundingClientRect().width && year.value) {
      const metrics = document.createElement('canvas').getContext('2d');
      const font = style(year);
      metrics.font = font.fontWeight + ' ' + font.fontSize
          + ' ' + font.fontFamily;
      // Native spinner space can only reduce this necessary width bound.
      const available = year.clientWidth - parseFloat(font.paddingLeft)
          - parseFloat(font.paddingRight);
      if (metrics.measureText(year.value).width > available + 1 / 64)
        throw new Error('Android birth year cannot fit its value');
    }
    const shellText = document.querySelectorAll(
      '.appbar .title, .backbar .title, .status, .nav-item > span:not(.pill), '
      + '.field-choice, .field-choice > span, '
      + '.choice-options .btn, .modal h2');
    for (const node of shellText) {
      const bounds = node.getBoundingClientRect();
      if (!bounds.width || !bounds.height) continue;
      const walker = document.createTreeWalker(node, NodeFilter.SHOW_TEXT);
      let text;
      while ((text = walker.nextNode())) {
        if (!text.textContent.trim() || text.parentElement.closest('[hidden]'))
          continue;
        const range = document.createRange();
        range.selectNodeContents(text);
        for (const ink of range.getClientRects()) {
          if (ink.width && (ink.left < bounds.left - 1 / 64
              || ink.right > bounds.right + 1 / 64
              || ink.top < bounds.top - 1 / 64
              || ink.bottom > bounds.bottom + 1 / 64))
            throw new Error('Android shell text exceeds its control: '
                + (node.id || node.className));
        }
      }
    }
  }
  for (const count of document.querySelectorAll('.settings-count')) {
    const bounds = box(count);
    if (!bounds) continue;
    const opener = count.closest('[data-settings-open]');
    const label = opener.querySelector('[data-t]').textContent;
    if (!count.classList.contains('badge')
        || opener.getAttribute('aria-label')
          !== `${label}: ${count.textContent}`
        || bounds.width < 20 || bounds.height < 20
        || (count.classList.contains('single')
          && Math.abs(bounds.width - bounds.height) > 0.5)
        || count.scrollWidth > count.clientWidth
        || count.scrollHeight > count.clientHeight)
      throw new Error('Settings collection badge is invalid');
  }
  for (const badge of document.querySelectorAll(
      '.meta .badge, .section-count')) {
    const bounds = box(badge);
    if (!bounds) continue;
    const single = badge.textContent.trim().length === 1;
    if (getComputedStyle(badge).display !== 'inline-flex'
        || badge.classList.contains('single') !== single
        || bounds.width < 20 || bounds.height < 20
        || (single && Math.abs(bounds.width - bounds.height) > 1)
        || (!single && bounds.width <= bounds.height)
        || badge.scrollWidth > badge.clientWidth
        || badge.scrollHeight > badge.clientHeight)
      throw new Error('Numeric chat badge geometry is invalid');
  }
  const s = document.querySelector('#chat-request-list .status-lozenge');
  if (s && box(s) && (s.classList.contains('badge')
      || !s.closest('.list-button .chat-secondary'))) throw Error('row');
  const more = document.getElementById('chat-more');
  const chatMenu = document.getElementById('chat-menu');
  if (more && box(more)) {
    const composer = box(document.querySelector('.chat .composer'));
    const status = box(document.getElementById('statusbar'));
    if (more.getAttribute('aria-controls') !== 'chat-menu'
        || more.getAttribute('aria-expanded') !== String(screen==='chat-menu')
        || chatMenu.hidden === (screen === 'chat-menu')
        || (document.querySelector('.shell[data-chat-open]')
          && (!status || status.bottom > innerHeight + 1
            || !composer || composer.bottom > status.top + 1)))
      throw new Error('Chat disclosure or viewport state is invalid');
  }
  const input = document.getElementById('chat-input');
  const stickers = document.getElementById('chat-stickers');
  if (stickers && box(input) && !input.closest('[inert]')) {
    const attach = document.getElementById('chat-attach');
    const send = document.getElementById('chat-send');
    for (const button of [attach, stickers, send]) {
      if (!button.getAttribute('aria-label') || !button.title)
        throw new Error('composer icon lacks translated name or tooltip');
    }
    const nonOpen = ['chat-first', 'chat-request', 'chat-closed']
      .includes(screen);
    if (attach.hidden !== nonOpen || stickers.hidden !== nonOpen
        || attach.disabled !== nonOpen || stickers.disabled !== nonOpen
        || (nonOpen && (box(attach) || box(stickers))))
      throw new Error('composer media visibility does not follow '
        + 'conversation state');
    if (input.disabled) {
      if (!attach.disabled || !stickers.disabled || !send.disabled)
        throw new Error('unwritable chat enables a composer action');
    } else {
      const previous = document.activeElement;
      const value = input.value;
      input.focus();
      const before = input.getBoundingClientRect();
      for (const draft of ['message', '']) {
        input.value = draft;
        input.dispatchEvent(new Event('input', {bubbles: true}));
        const after = input.getBoundingClientRect();
        if (send.hidden !== !draft || send.disabled !== !draft)
          throw new Error('Send visibility does not follow the draft');
        if (after.width !== before.width || after.left !== before.left
            || document.activeElement !== input)
          throw new Error('Send visibility shifts the input or its focus');
      }
      input.value = value;
      input.dispatchEvent(new Event('input', {bubbles: true}));
      input.blur();
      previous.focus();
    }
  }
  const picker = document.getElementById('sticker-picker');
  if (picker && box(picker)) {
    const bounds = picker.getBoundingClientRect();
    if (bounds.left < 0 || bounds.right > innerWidth)
      throw new Error('sticker picker exceeds viewport');
    for (const button of picker.querySelectorAll('.sticker-choices button')) {
      if (!button.textContent.trim()
          || button.scrollWidth > button.clientWidth)
        throw new Error('sticker pack choice clips its name');
    }
    const paging = picker.querySelector('.sticker-pagination');
    if (box(paging)) {
      const [previous, next] = paging.children;
      const a = previous.getBoundingClientRect();
      const b = next.getBoundingClientRect();
      if (a.top > b.top || (a.top === b.top && a.left >= b.left))
        throw new Error('sticker paging order reversed');
    }
    const grid = document.getElementById('sticker-picker-grid');
    if (box(grid)) {
      if (grid.children.length !== 8)
        throw new Error('sticker picker is not bounded');
      for (const button of grid.children)
        if (!button.getAttribute('aria-label')
            || !button.querySelector('canvas'))
          throw new Error('sticker choice lacks pixels or name');
    }
  }
  const sticker = document.getElementById('sticker-message');
  if (sticker && box(sticker)) {
    if (sticker.classList.contains('msg'))
      throw new Error('sticker has a bubble');
    const image = sticker.querySelector('canvas');
    if (box(image) && (!image.getAttribute('aria-label')
        || image.getBoundingClientRect().width
          > parseFloat(style(image).maxHeight)
        || image.getBoundingClientRect().height
          > parseFloat(style(image).maxHeight)))
      throw new Error('sticker image lacks name or exceeds its size limit');
  }
  // Menu and navigation items touch by platform convention; page regions
  // (landmarks) are separated by their own surfaces.
  const items = 'nav, [role=menu], [role=menubar], [role=tablist]';
  const region = /^(NAV|MAIN|HEADER|ASIDE|FOOTER)$/;
  for (const parent of document.querySelectorAll('body *')) {
    if (parent.matches(items)) continue;
    const kids = [...parent.children].map(e => [e, box(e)])
        .filter(([e, r]) => r && block(e) && !region.test(e.tagName));
    for (let i = 1; i < kids.length; i++) {
      const [a, ra] = kids[i - 1], [b, rb] = kids[i];
      const across = Math.min(ra.right, rb.right) - Math.max(ra.left, rb.left);
      const along = Math.min(ra.bottom, rb.bottom) - Math.max(ra.top, rb.top);
      // Either order: dialogs reverse their buttons on narrow screens.
      const gap = across > 0 ? Math.max(rb.top - ra.bottom, ra.top - rb.bottom)
          : along > 0 ? Math.max(rb.left - ra.right, ra.left - rb.right)
          : null;
      if (gap === null || gap >= 12) continue;
      found.push({scope: scope(a), a: name(a), b: name(b),
                  gap: Math.round(gap), framed: framed(a) || framed(b),
                  identifier: ident(a) || ident(b),
                  label: /^(LABEL|LEGEND)$/.test(a.tagName),
                  controlHint: across > 0 && rb.top >= ra.bottom
                    && b.matches('p.caption.control-hint[id]')
                    && control(a)
                    && (a.getAttribute('aria-describedby') || '')
                         .split(/\\s+/).includes(b.id)});
    }
  }
  const interestTags = document.getElementById('profile-interest-items');
  if (interestTags && box(interestTags)) {
    const checkInterestTags = () => {
      const tags = [...interestTags.children];
      for (const tag of tags) {
        const button = tag.querySelector('.tag-remove');
        const target = button.getBoundingClientRect();
        if (target.width + 0.5 < 24 || target.height + 0.5 < 24)
          throw new Error('prototype interest close target is below 24px');
      }
      for (let i = 1; i < tags.length; i++) {
        const a = tags[i - 1].getBoundingClientRect();
        const b = tags[i].getBoundingClientRect();
        const gap = b.top >= a.bottom - 0.5
          ? b.top - a.bottom : b.left - a.right;
        if (gap + 0.5 < 8)
          throw new Error('prototype interest tag gap is below 8px');
      }
    };
    checkInterestTags();
    const oldGap = interestTags.style.gap;
    interestTags.style.gap = '0px';
    let gapRejected = false;
    try { checkInterestTags(); } catch { gapRejected = true; }
    interestTags.style.gap = oldGap;
    if (!gapRejected)
      throw new Error('prototype zero tag gap passed its negative control');
    const close = interestTags.querySelector('.tag-remove');
    const oldWidth = close.style.width, oldHeight = close.style.height;
    close.style.width = close.style.height = '20px';
    let targetRejected = false;
    try { checkInterestTags(); } catch { targetRejected = true; }
    close.style.width = oldWidth;
    close.style.height = oldHeight;
    if (!targetRejected)
      throw new Error('prototype small target negative control passed');
    checkInterestTags();
  }
  return found;
})())"""


# Await actual font/layout readiness; the timer is a failure deadline.
READY_MEASURE = (
    """
let timer;
try {
  const recovery = document.documentElement.dataset.screen
    ?.startsWith('profile-recovery-');
  if (recovery && !window.searchRecoveryReady)
    throw new Error('search recovery fixture is not admitted');
  await Promise.race([
    Promise.all([document.fonts.ready, window.searchRecoveryReady])
      .then(() => new Promise(resolve =>
        requestAnimationFrame(() => requestAnimationFrame(resolve)))),
    new Promise((_, reject) => {
      timer = setTimeout(() => reject(new Error('layout readiness deadline')),
                         30000);
    })
  ]);
  return """
    + MEASURE
    + """;
} finally { clearTimeout(timer); }
"""
)

PLATFORM = sys.argv[1] if len(sys.argv) > 1 else "desktop"
ALL_SCREENS = {"desktop": DESKTOP, "android": ANDROID}[PLATFORM]
requested = sys.argv[2:]
if len(requested) != len(set(requested)) or any(
    s not in ALL_SCREENS for s in requested
):
    raise SystemExit(
        "screen names must be unique and available on this platform"
    )
SCREENS = requested or ALL_SCREENS
# Phone widths for Android: a small and a common one.
WIDTHS = [360, 412] if PLATFORM == "android" else [320, 440, 1280]
THEMES = ["light", "dark"]
TEXT_SCALES = [100, 200]
LANGS = ["en", "ru"]
HEIGHT = 800
SOURCE, OUT = f"/{PLATFORM}/prototype/index.html", "/shots"
CRITERIA = (
    Path(os.environ.get("DYAPP_AXE", "/opt/axe-core/axe.min.js")).read_text()
    + "\nconst smoke = {};\n"
    + Path("/assets/desktop/ui-tests/criteria.js").read_text()
    + Path("/assets/desktop/ui-tests/criteria-popup.js").read_text()
    + Path("/assets/desktop/ui-tests/criteria-axe.js").read_text()
    + Path("/assets/desktop/ui-tests/criteria-text.js").read_text()
    + Path("/assets/desktop/ui-tests/criteria-preferences.js").read_text()
    + "\nwindow.dyappPrototypeAudit = smoke;\n"
    if PLATFORM == "desktop"
    else ""
)
MOTION_CHECK = """
if (!matchMedia('(prefers-reduced-motion: reduce)').matches)
  throw new Error('Reduced motion is inactive');
if (smoke.prototypeInputAndMotion().length)
  throw new Error('Static fixture failed the preferences audit');
const animation = document.body.animate([{opacity: 1}, {opacity: 0.5}], {
  duration: 1000, iterations: Infinity,
});
await animation.ready;
const findings = smoke.prototypeInputAndMotion();
animation.cancel();
const expected = 'A5: animation runs in reduced motion';
if (findings.length !== 1 || findings[0] !== expected)
  throw new Error('Running animation did not trigger the preferences audit');
if (smoke.prototypeInputAndMotion().length)
  throw new Error('Stopped animation failed the preferences audit');
return true;
"""
SELF_CHECK = (
    "smoke.criteria.selfCheck(); smoke.textClippingSelfCheck(); "
    "await smoke.accessibilitySelfCheck(); "
)
AUDIT = (
    "return JSON.stringify([...smoke.criteria.dialogs({titles: "
    "innerWidth >= 440 && "
    "document.documentElement.dataset.textScale !== '200' "
    "&& document.documentElement.lang !== 'en-XA'}), "
    "...smoke.textClipping(), ...await smoke.accessibility(), "
    "...smoke.prototypeInputAndMotion()]);"
    if PLATFORM == "desktop"
    else ""
)


def job_name(job: tuple[str, str, int, str, int]) -> str:
    screen, lang, width, theme, scale = job
    dark = (
        ("-dark" if PLATFORM == "android" else "--dark")
        if theme == "dark"
        else ""
    )
    text = "--text200" if scale == 200 else ""
    return f"{screen}{dark}{text}-{lang}-{width}"


all_jobs = [
    (s, lang, w, theme, scale)
    for scale in TEXT_SCALES
    for theme in THEMES
    for w in WIDTHS
    for lang in LANGS
    for s in ALL_SCREENS
]
if PLATFORM == "desktop":
    all_jobs.extend(
        (screen, "en-XA", 440, "light", 100) for screen in ALL_SCREENS
    )
selectors = {
    "DYAPP_PROTOTYPE_THEME": ["light", "dark"],
    "DYAPP_PROTOTYPE_TEXT_SCALE": ["100", "200"],
    "DYAPP_PROTOTYPE_LANGUAGE": ["en", "ru"],
    "DYAPP_PROTOTYPE_WIDTH": [str(width) for width in WIDTHS],
}
selected = {key: os.environ.get(key, "all") for key in selectors}
for key, choices in selectors.items():
    if selected[key] not in ["all", *choices]:
        raise SystemExit(f"{key} must be all or one of {choices}")
jobs = [
    job
    for job in all_jobs
    if job[0] in SCREENS
    and (
        PLATFORM != "desktop"
        or (
            selected["DYAPP_PROTOTYPE_THEME"] in ("all", job[3])
            and selected["DYAPP_PROTOTYPE_TEXT_SCALE"] in ("all", str(job[4]))
            and selected["DYAPP_PROTOTYPE_WIDTH"] in ("all", str(job[2]))
            and selected["DYAPP_PROTOTYPE_LANGUAGE"]
            in ("all", "en" if job[1] == "en-XA" else job[1])
        )
    )
]
if not jobs:
    raise SystemExit("No prototype states selected")
expected_shots = [job_name(job) for job in jobs]
if len(all_jobs) != len({job_name(job) for job in all_jobs}):
    raise SystemExit("Prototype screenshot names collide")
total = len(jobs)
failed: list[str] = []
saved_count = 0
load_aborted = False
self_checked = False
keyboard_checked = False
layout: dict[str, object] = {}
criteria: dict[str, object] = {}
# A loopback origin lets the shared identifier ES module load normally.
print("prototype: starting loopback server", file=sys.stderr, flush=True)
server = ThreadingHTTPServer(
    ("127.0.0.1", 0), partial(SimpleHTTPRequestHandler, directory="/assets")
)
threading.Thread(target=server.serve_forever, daemon=True).start()
origin = f"http://127.0.0.1:{server.server_port}"


def report_webkit_resources(event: str) -> None:
    report: dict[str, object] = {
        "event": event,
        "saved": saved_count,
        "webkit": [
            WebKit2.get_major_version(),
            WebKit2.get_minor_version(),
            WebKit2.get_micro_version(),
        ],
    }
    try:
        shm = os.statvfs("/dev/shm")
        report["shm_free_bytes"] = shm.f_bavail * shm.f_frsize
        report["shm_total_bytes"] = shm.f_blocks * shm.f_frsize
    except OSError as error:
        report["shm_error"] = str(error)
    counters = ("memory.current", "memory.peak", "memory.max", "memory.events")
    for name in counters:
        try:
            report[name] = (Path("/sys/fs/cgroup") / name).read_text().strip()
        except OSError as error:
            report[name] = str(error)
    print(
        f"prototype resources: {json.dumps(report)}",
        file=sys.stderr,
        flush=True,
    )


def stalled(phase: str) -> None:
    report_webkit_resources("deadline")
    failed.append(f"{phase}: completion deadline")
    Gtk.main_quit()


def schedule(callback: Callable[[], bool]) -> int:
    faulthandler.dump_traceback_later(PHASE_LIMIT_SECONDS, exit=True)
    return GLib.timeout_add_seconds(PHASE_LIMIT_SECONDS, callback)


progress = Progress(
    schedule,
    GLib.source_remove,
    stalled,
)


def phase(name: str) -> None:
    label = f"{shot_name()}: {name}"
    print(label, file=sys.stderr, flush=True)
    progress.begin(label)


print("prototype: constructing GTK window", file=sys.stderr, flush=True)
window = Gtk.Window()
print("prototype: constructing WebKit view", file=sys.stderr, flush=True)
view = WebKit2.WebView()
web_process_exits = WebProcessExits()
window.add(view)
window.show_all()


def next_job() -> None:
    if not jobs:
        Gtk.main_quit()
        return
    screen, lang, width, theme, scale = jobs[0]
    phase("load")
    window.resize(width, HEIGHT)
    view.set_size_request(width, HEIGHT)
    if PLATFORM == "android":
        # WebKit overrides GTK with a different settings type.
        cast("WebKit2.Settings", view.get_settings()).set_zoom_text_only(True)
        view.set_zoom_level(scale / 100)
    # A changed hash alone is a same-page jump with no load event,
    # so the query differs too.
    view.load_uri(
        f"{origin}{SOURCE}?lang={lang}&theme={theme}&textScale={scale}"
        f"&shot={len(jobs)}#{screen}"
    )


def shot_name() -> "str":
    return job_name(jobs[0])


def snapshot() -> None:
    phase("snapshot selection")
    view.call_async_javascript_function(
        "return JSON.stringify([...document.querySelectorAll("
        "'dialog:modal, [role=dialog][aria-modal=true]')].some("
        "node => node.getClientRects().length > 0 && "
        "getComputedStyle(node).visibility === 'visible'));",
        -1,
        None,
        None,
        None,
        None,
        snapshot_ready,
    )


def snapshot_ready(_view: WebKit2.WebView, result: Gio.AsyncResult) -> None:
    try:
        modal = json.loads(
            view.call_async_javascript_function_finish(result).to_string()
        )
        if not isinstance(modal, bool):
            raise ValueError("Snapshot selection must return a boolean")
    except (GLib.Error, ValueError) as error:
        failed.append(f"{shot_name()} snapshot selection: {error}")
        finish_job()
        return
    phase("snapshot")
    view.get_snapshot(
        WebKit2.SnapshotRegion.VISIBLE
        if modal
        else WebKit2.SnapshotRegion.FULL_DOCUMENT,
        WebKit2.SnapshotOptions.NONE,
        None,
        saved,
    )


def measured(_view: WebKit2.WebView, result: Gio.AsyncResult) -> None:
    try:
        measured_layout = json.loads(
            view.call_async_javascript_function_finish(result).to_string()
        )
        _, lang, width, theme, scale = jobs[0]
        if PLATFORM == "android" or (
            lang in LANGS
            and width in (440, 1280)
            and theme == "light"
            and scale == 100
        ):
            layout[shot_name()] = measured_layout
    except GLib.Error as error:
        failed.append(f"{shot_name()} layout: {error.message}")
    if CRITERIA:
        phase("criteria")
        view.call_async_javascript_function(
            CRITERIA + (SELF_CHECK if not self_checked else "") + AUDIT,
            -1,
            None,
            None,
            None,
            None,
            audited,
        )
    else:
        snapshot()


def audited(_view: WebKit2.WebView, result: Gio.AsyncResult) -> None:
    global self_checked
    try:
        findings = json.loads(
            view.call_async_javascript_function_finish(result).to_string()
        )
        self_checked = True
        criteria[shot_name()] = findings
        for finding in findings:
            if finding["rule"].startswith(("axe", "T1:")):
                continue
            failed.append(
                f"{shot_name()} {finding['rule']} {finding['element']}: "
                f"{finding['detail']}"
            )
    except GLib.Error as error:
        failed.append(f"{shot_name()} criteria: {error.message}")
    snapshot()


def android_fixture(screen: str) -> tuple[str, str] | None:
    for prefix, module, function in (
        (
            "update-notice-permission-",
            "update-permission",
            "checkUpdatePermissionFixture",
        ),
        ("update-notice-", "update", "checkUpdateFixture"),
        ("search-recovery-", "search-recovery", "checkSearchRecoveryFixture"),
        ("profile-safety-", "safety", "checkSafetyFixture"),
        ("owner-", "owner", "checkOwnerFixture"),
        ("devices-", "devices", "checkDevicesFixture"),
        ("settings-views", "views", "checkViewsFixture"),
        ("link-review-", "review", "checkReviewFixture"),
    ):
        if screen.startswith(prefix):
            return module, function
    if screen.startswith(("link-receive-", "link-setup-", "receive-network")):
        return "receive", "checkReceiveFixture"
    if screen == "remove-offline":
        return "remove", "checkRemoveFixture"
    if screen == "identity-durability-dialog":
        return "identity-notice", "checkIdentityNotice"
    if screen.startswith("chat-forward-"):
        return "forward", "checkForwardFixture"
    return None


def saved(_view: WebKit2.WebView, result: Gio.AsyncResult) -> None:
    global saved_count
    name = f"{OUT}/{shot_name()}.png"
    try:
        view.get_snapshot_finish(result).write_to_png(name)
        saved_count += 1
    except GLib.Error as error:
        failed.append(f"{name}: {error.message}")
    _, lang, width, theme, scale = jobs[0]
    if (
        PLATFORM == "desktop"
        and lang in LANGS
        and width in (440, 1280)
        and theme == "light"
        and scale == 100
    ):
        phase("keyboard")
        from prototype_keyboard_fixtures import KeyboardFixtures

        if keyboard_checked:
            audit_keyboard()
        else:
            KeyboardFixtures(
                view, keyboard_calibrated, keyboard_progress
            ).start()
    elif (
        PLATFORM == "android"
        and (fixture := android_fixture(jobs[0][0])) is not None
    ):
        module, method = fixture
        phase(f"{module} fixture")
        view.call_async_javascript_function(
            "await (await import("
            f"'/android/prototype/{module}-fixture-tests.js'"
            f")).{method}()",
            -1,
            None,
            None,
            None,
            None,
            android_fixture_checked,
        )
    else:
        finish_job()


def android_fixture_checked(
    _view: WebKit2.WebView, result: Gio.AsyncResult
) -> None:
    try:
        view.call_async_javascript_function_finish(result)
    except GLib.Error as error:
        failed.append(f"{shot_name()} Android fixture: {error.message}")
    finish_job()


def finish_job() -> None:
    progress.close()
    jobs.pop(0)
    next_job()


def keyboard_progress(detail: str) -> None:
    progress.begin(f"{shot_name()}: keyboard {detail}")


def keyboard_calibrated(errors: list[str]) -> None:
    global keyboard_checked
    if errors:
        keyboard_done(errors)
        return
    keyboard_checked = True
    audit_keyboard()


def audit_keyboard() -> None:
    from prototype_keyboard import KeyboardAudit

    KeyboardAudit(
        view,
        keyboard_done,
        keyboard_progress,
        focus_evidence=Path(OUT) / f"keyboard-focus-{shot_name()}",
    ).start()


def keyboard_done(errors: list[str]) -> None:
    failed.extend(f"{shot_name()} keyboard: {error}" for error in errors)
    finish_job()


def loaded(_view: WebKit2.WebView, event: WebKit2.LoadEvent) -> None:
    # WebKit emits FINISHED even after load-failed has aborted the run.
    if event == WebKit2.LoadEvent.FINISHED and not load_aborted:
        if CRITERIA:
            web_process_exits.discover()
        phase("layout")
        window.present()
        view.grab_focus()
        view.call_async_javascript_function(
            READY_MEASURE, -1, None, None, None, None, measured
        )


def advance() -> bool:
    next_job()
    return False


def load_failed(
    _view: WebKit2.WebView,
    _event: WebKit2.LoadEvent,
    uri: str,
    error: GLib.Error,
) -> bool:
    global load_aborted
    load_aborted = True
    failed.append(f"{shot_name()} load {uri}: {error.message}")
    progress.close()
    Gtk.main_quit()
    return True


def terminated(_view: WebKit2.WebView, reason: object) -> None:
    progress.close()
    web_process_exits.collect()
    report_webkit_resources("web-process-terminated")
    failed.append(f"{shot_name()}: web process terminated: {reason}")
    Gtk.main_quit()


def start_captures() -> bool:
    if CRITERIA:
        web_process_exits.discover()
    view.connect("load-changed", loaded)
    view.connect("load-failed", load_failed)
    return advance()


def calibrate_motion() -> bool:
    settings = Gtk.Settings.get_default()
    if settings is None:
        failed.append("Reduced-motion calibration: GTK settings unavailable")
        Gtk.main_quit()
        return False
    original = settings.get_property("gtk-enable-animations")
    settings.set_property("gtk-enable-animations", False)

    def done(webview: WebKit2.WebView, result: Gio.AsyncResult) -> None:
        settings.set_property("gtk-enable-animations", original)
        try:
            webview.call_async_javascript_function_finish(result)
        except GLib.Error as error:
            failed.append(f"Reduced-motion calibration: {error.message}")
            Gtk.main_quit()
            return
        print("prototype: reduced-motion calibration passed", file=sys.stderr)
        start_captures()

    def fixture_loaded(
        webview: WebKit2.WebView, event: WebKit2.LoadEvent
    ) -> None:
        if event == WebKit2.LoadEvent.FINISHED:
            webview.disconnect(handler)
            progress.begin("reduced-motion fixture audit")
            webview.call_async_javascript_function(
                CRITERIA + MOTION_CHECK, -1, None, None, None, None, done
            )

    handler = view.connect("load-changed", fixture_loaded)
    progress.begin("reduced-motion fixture load")
    view.load_uri("data:text/html,%3Cbody%3EReduced-motion%20fixture")
    return False


view.connect("web-process-terminated", terminated)
report_webkit_resources("startup")
GLib.idle_add(calibrate_motion if CRITERIA else start_captures)
Gtk.main()
progress.close()
server.shutdown()
server.server_close()
with open(f"{OUT}/layout.json", "w", encoding="utf-8") as out:
    json.dump(layout, out, indent=1, sort_keys=True)
if CRITERIA:
    with open(f"{OUT}/criteria.json", "w", encoding="utf-8") as out:
        json.dump(
            {
                "shots": criteria,
                "expected": expected_shots,
                "all_shots": [job_name(job) for job in all_jobs],
            },
            out,
            indent=1,
            sort_keys=True,
        )
if saved_count != total:
    failed.append(
        f"Incomplete screenshot inventory: saved {saved_count} of {total}"
    )
for line in failed:
    print(line, file=sys.stderr)
print(f"{saved_count}/{total} screenshots in {OUT}")
faulthandler.cancel_dump_traceback_later()
sys.exit(1 if failed else 0)
