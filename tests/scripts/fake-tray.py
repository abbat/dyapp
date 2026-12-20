"""A StatusNotifierItem host for the desktop smoke: owns the watcher name on
the session bus, takes the app's tray item and clicks its menu (Open, Quit).

quit: clicks Quit once the item is there; open: clicks Open once the app
writes hidden to the config dir; vanish: exits once the app writes it."""

from __future__ import annotations

from pathlib import Path
import sys

from gi.repository import Gio, GLib

WATCHER = "org.kde.StatusNotifierWatcher"
NODE = Gio.DBusNodeInfo.new_for_xml(f"""<node><interface name="{WATCHER}">
<method name="RegisterStatusNotifierItem"><arg type="s"/></method>
<method name="RegisterStatusNotifierHost"><arg type="s"/></method>
<signal name="StatusNotifierItemRegistered"><arg type="s"/></signal>
<property name="RegisteredStatusNotifierItems" type="as" access="read"/>
<property name="IsStatusNotifierHostRegistered" type="b" access="read"/>
<property name="ProtocolVersion" type="i" access="read"/>
</interface></node>""")

mode, trigger = sys.argv[1], Path(sys.argv[2]) / "hidden"
bus = Gio.bus_get_sync(Gio.BusType.SESSION)
loop = GLib.MainLoop()
items: list[tuple[str, str]] = []


def call(
    name: str,
    path: str,
    interface: str,
    method: str,
    args: GLib.Variant,
    reply: str | None = None,
) -> GLib.Variant:
    return bus.call_sync(
        name,
        path,
        interface,
        method,
        args,
        None if reply is None else GLib.VariantType(reply),
        Gio.DBusCallFlags.NONE,
        5000,
        None,
    )


def click(position: "int") -> None:
    """Sends "clicked" to the menu entry at `position` of the newest item."""
    name, path = items[-1]
    menu = call(
        name,
        path,
        "org.freedesktop.DBus.Properties",
        "Get",
        GLib.Variant("(ss)", ("org.kde.StatusNotifierItem", "Menu")),
        "(v)",
    ).unpack()[0]
    _, (_, _, children) = call(
        name,
        menu,
        "com.canonical.dbusmenu",
        "GetLayout",
        GLib.Variant("(iias)", (0, -1, [])),
        "(u(ia{sv}av))",
    ).unpack()
    entries = [c[0] for c in children if c[1].get("type") != "separator"]
    call(
        name,
        menu,
        "com.canonical.dbusmenu",
        "Event",
        GLib.Variant(
            "(isvu)", (entries[position], "clicked", GLib.Variant("s", ""), 0)
        ),
    )


def tick() -> "bool":
    if mode == "vanish":
        # Host loss only waits for the window to be hidden.
        if not trigger.exists():
            return True
        loop.quit()
        return False
    if not items or (mode == "open" and not trigger.exists()):
        return True
    # Clicks again until stopped: a click before the menu is wired up is lost.
    try:
        click(0 if mode == "open" else 1)
    except (GLib.Error, IndexError) as error:
        print(f"fake tray: {error}", file=sys.stderr, flush=True)
    return True


def method(
    _bus: Gio.DBusConnection,
    sender: str,
    _path: str,
    _interface: str,
    name: str,
    params: GLib.Variant,
    invocation: Gio.DBusMethodInvocation,
) -> None:
    # The vanish case exercises host loss with an empty registry.
    if name == "RegisterStatusNotifierItem" and mode != "vanish":
        service = params.unpack()[0]
        # appindicator registers an object path on its own connection.
        item = (
            (sender, service)
            if service.startswith("/")
            else (service, "/StatusNotifierItem")
        )
        items.append(item)
        bus.emit_signal(
            None,
            "/StatusNotifierWatcher",
            WATCHER,
            "StatusNotifierItemRegistered",
            GLib.Variant("(s)", ("".join(item),)),
        )
    invocation.return_value(None)


def get(
    _bus: Gio.DBusConnection,
    _sender: str,
    _path: str,
    _interface: str,
    name: str,
) -> GLib.Variant:
    return {
        "RegisteredStatusNotifierItems": GLib.Variant(
            "as", [name + path for name, path in items]
        ),
        "IsStatusNotifierHostRegistered": GLib.Variant("b", True),
        "ProtocolVersion": GLib.Variant("i", 0),
    }[name]


bus.register_object(
    "/StatusNotifierWatcher", NODE.interfaces[0], method, get, None
)
Gio.bus_own_name_on_connection(
    bus,
    WATCHER,
    Gio.BusNameOwnerFlags.NONE,
    lambda *_: print("ready", flush=True),
    lambda *_: loop.quit(),
)
GLib.timeout_add(1000, tick)
loop.run()
