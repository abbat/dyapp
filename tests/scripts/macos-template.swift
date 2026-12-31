import AppKit

func fail(_ message: String) -> Never {
    FileHandle.standardError.write(Data("macOS tray template: \(message)\n".utf8))
    exit(1)
}

guard CommandLine.arguments.count == 2 else {
    fail("expected tray-template.png path")
}
guard let encoded = try? Data(contentsOf: URL(fileURLWithPath: CommandLine.arguments[1])),
    let bytes = try? JSONDecoder().decode([UInt8].self, from: encoded),
    let image = NSImage(data: Data(bytes))
else {
    fail("cannot decode the template image")
}
_ = NSApplication.shared
image.isTemplate = true
let item = NSStatusBar.system.statusItem
item.isVisible = true
item.button?.image = image
defer {
    NSStatusBar.system.removeStatusItem(item)
}
guard let button = item.button else {
    fail("status item has no native button")
}
let size = NSSize(width: 64, height: 64)

func pixels(_ appearance: NSAppearance.Name) -> [UInt8] {
    NSApp.appearance = NSAppearance(named: appearance)
    button.needsDisplay = true
    button.displayIfNeeded()
    guard let bitmap = NSBitmapImageRep(
        bitmapDataPlanes: nil,
        pixelsWide: Int(size.width),
        pixelsHigh: Int(size.height),
        bitsPerSample: 8,
        samplesPerPixel: 4,
        hasAlpha: true,
        isPlanar: false,
        colorSpaceName: .deviceRGB,
        bytesPerRow: 0,
        bitsPerPixel: 0
    ) else {
        fail("cannot allocate the native menu-bar bitmap")
    }
    button.cacheDisplay(in: button.bounds, to: bitmap)
    guard let data = bitmap.bitmapData else {
        fail("native menu-bar bitmap has no pixels")
    }
    return Array(UnsafeBufferPointer(start: data, count: bitmap.bytesPerRow * Int(size.height)))
}

let light = pixels(.aqua)
let dark = pixels(.darkAqua)
if light == dark {
    fail("light and dark menu-bar renders are identical")
}
let rendered = light + dark
var visible = 0
for offset in stride(from: 0, to: rendered.count, by: 4) {
    let alpha = rendered[offset + 3]
    if alpha == 0 {
        continue
    }
    visible += 1
    if rendered[offset] != rendered[offset + 1] || rendered[offset] != rendered[offset + 2] {
        fail("template render contains non-monochrome pixels")
    }
}
if visible == 0 {
    fail("template render is empty")
}
print("macOS tray template adapts to light and dark menu-bar appearances")
