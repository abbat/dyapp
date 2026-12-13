"""Clicks the app's notification-area menu (Open, Quit) for the desktop smoke
on Windows, as fake-tray.py does through a StatusNotifierItem host on Linux.

quit: clicks Quit once the icon is there and the window has its small
icon; open: clicks Open once the app writes hidden to the config dir.
Each step goes to stderr, which the smoke log in the CI artifact keeps."""

import ctypes
import ctypes.wintypes as wintypes
from pathlib import Path
import sys
import time

user32 = ctypes.WinDLL("user32", use_last_error=True)
user32.FindWindowW.restype = wintypes.HWND
user32.FindWindowW.argtypes = [wintypes.LPCWSTR, wintypes.LPCWSTR]
user32.PostMessageW.argtypes = [
    wintypes.HWND,
    wintypes.UINT,
    wintypes.WPARAM,
    wintypes.LPARAM,
]
user32.IsWindowVisible.argtypes = [wintypes.HWND]
user32.ShowWindow.argtypes = [wintypes.HWND, ctypes.c_int]
user32.SendMessageW.restype = wintypes.LPARAM
user32.SendMessageW.argtypes = user32.PostMessageW.argtypes
user32.GetMenuItemCount.argtypes = [wintypes.HMENU]
user32.FindWindowExW.restype = wintypes.HWND
user32.FindWindowExW.argtypes = [
    wintypes.HWND,
    wintypes.HWND,
    wintypes.LPCWSTR,
    wintypes.LPCWSTR,
]
user32.GetClassNameW.argtypes = [wintypes.HWND, wintypes.LPWSTR, ctypes.c_int]
user32.GetClassLongPtrW.restype = ctypes.c_size_t
user32.GetClassLongPtrW.argtypes = [wintypes.HWND, ctypes.c_int]

# tray-icon's hidden window and its callback message; #32768 is a popup menu.
TRAY_CLASS, WM_USER_TRAYICON, MENU_CLASS = "tray_icon_app", 6002, "#32768"
WM_KEYDOWN, WM_RBUTTONUP, VK_RETURN = 0x100, 0x205, 0x0D
WM_GETICON, ICON_SMALL, GCLP_HICONSM = 0x7F, 0, -34
OVERFLOW_CLASS, SW_SHOWNA = "NotifyIconOverflowWindow", 8
# Undocumented but stable messages of the popup menu window.
MN_GETHMENU, MN_SELECTITEM = 0x1E1, 0x1E5


def log(message: "str") -> None:
    print(f"windows-tray: {message}", file=sys.stderr, flush=True)


class NotifyIconIdentifier(ctypes.Structure):
    _fields_ = [
        ("cbSize", wintypes.DWORD),
        ("hWnd", wintypes.HWND),
        ("uID", wintypes.UINT),
        ("guidItem", ctypes.c_byte * 16),
    ]


def log_menu_needs(tray: int) -> None:
    """tray-icon opens the menu only when it gets the cursor position and the
    icon's rectangle; logs both, trying the first icon ids."""
    point = wintypes.POINT()
    log(f"GetCursorPos {user32.GetCursorPos(ctypes.byref(point))}")
    shell32 = ctypes.WinDLL("shell32")
    for uid in range(1, 9):
        rect = wintypes.RECT()
        found = NotifyIconIdentifier(
            ctypes.sizeof(NotifyIconIdentifier), tray, uid
        )
        result = shell32.Shell_NotifyIconGetRect(
            ctypes.byref(found), ctypes.byref(rect)
        )
        log(
            f"icon {uid} rect: result {result & 0xFFFFFFFF:#x}, "
            f"{rect.left},{rect.top},{rect.right},{rect.bottom}"
        )


def shows_icons() -> "bool":
    """Whether a visible window titled DYApp has a small icon, set on the
    window or else on its class. Tauri sets no big one, so the taskbar takes
    the executable's, which check-windows-icon.py checks."""
    window = None
    while window := user32.FindWindowExW(None, window, None, "DYApp"):
        name = ctypes.create_unicode_buffer(256)
        user32.GetClassNameW(window, name, 256)
        icon = user32.SendMessageW(window, WM_GETICON, ICON_SMALL, 0)
        icon = icon or user32.GetClassLongPtrW(window, GCLP_HICONSM)
        visible = user32.IsWindowVisible(window)
        log(f"window {name.value}: visible {visible}, small icon {icon}")
        if visible and icon:
            return True
    return False


mode, trigger = sys.argv[1], Path(sys.argv[2]) / "hidden"
if mode not in {"open", "quit"}:
    raise ValueError(f"unsupported Windows tray mode: {mode}")
item = 0 if mode == "open" else 1  # the menu is Open, Quit
print("ready", flush=True)
state = None
while True:
    time.sleep(1)
    tray = user32.FindWindowW(TRAY_CLASS, None)
    if not tray or (mode != "quit" and not trigger.exists()):
        now = "waiting for the icon" if not tray else "waiting for hidden"
        if now != state:
            log(now)
            state = now
        continue
    if mode == "quit" and not shows_icons():
        # Without the window's icon, no Quit: the case times out with the
        # windows logged above.
        continue
    menu = user32.FindWindowW(MENU_CLASS, None)
    if not menu or not user32.IsWindowVisible(menu):
        # tray-icon opens no menu for an icon hidden in the overflow area, as
        # on the Windows Server 2022 runner, so the flyout is shown first.
        overflow = user32.FindWindowW(OVERFLOW_CLASS, None)
        if overflow and not user32.IsWindowVisible(overflow):
            log("showing the overflow area")
            user32.ShowWindow(overflow, SW_SHOWNA)
        # Clicks until stopped: a click before the menu is wired is lost.
        if state != "clicking":
            log_menu_needs(tray)
            state = "clicking"
        log("right click on the icon")
        user32.PostMessageW(tray, WM_USER_TRAYICON, 0, WM_RBUTTONUP)
        continue
    count = user32.GetMenuItemCount(
        user32.SendMessageW(menu, MN_GETHMENU, 0, 0)
    )
    log(f"menu of {count} items open, choosing item {item}")
    user32.SendMessageW(menu, MN_SELECTITEM, item, 0)
    user32.PostMessageW(menu, WM_KEYDOWN, VK_RETURN, 0)
