// Draws the background of the installer window (crema ground, espresso ink, as the
// website's drawing sheet): assets/dmg/background.png and background@2x.png.
// Usage: swift scripts/dmg-background.swift <output-directory>
import AppKit

let width = 660.0, height = 400.0
// Window coordinates (y down) of the two icons, as set in scripts/dmg-settings.py.
let appX = 165.0, applicationsX = 495.0, iconY = 190.0

let ground = NSColor(srgbRed: 0xf6 / 255, green: 0xea / 255, blue: 0xd2 / 255, alpha: 1)
let ink = NSColor(srgbRed: 0x2b / 255, green: 0x1a / 255, blue: 0x12 / 255, alpha: 1)
let inkSoft = NSColor(srgbRed: 0x4a / 255, green: 0x2f / 255, blue: 0x22 / 255, alpha: 1)
let crema = NSColor(srgbRed: 0xe3 / 255, green: 0x9b / 255, blue: 0x45 / 255, alpha: 1)

func font(_ names: [String], _ size: CGFloat, _ weight: NSFont.Weight) -> NSFont {
    for name in names { if let f = NSFont(name: name, size: size) { return f } }
    return NSFont.systemFont(ofSize: size, weight: weight)
}

func draw(scale: Int) -> Data {
    let w = Int(width) * scale, h = Int(height) * scale
    let rep = NSBitmapImageRep(
        bitmapDataPlanes: nil, pixelsWide: w, pixelsHigh: h, bitsPerSample: 8,
        samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
        bytesPerRow: 0, bitsPerPixel: 0)!
    rep.size = NSSize(width: width, height: height)
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
    // Flip to window coordinates: origin top-left, y down.
    let flip = NSAffineTransform()
    flip.translateX(by: 0, yBy: height)
    flip.scaleX(by: 1, yBy: -1)
    flip.concat()

    ground.setFill()
    NSRect(x: 0, y: 0, width: width, height: height).fill()

    // The sheet's frame: one heavy rule, inset.
    ink.setStroke()
    let frame = NSBezierPath(rect: NSRect(x: 14, y: 14, width: width - 28, height: height - 28))
    frame.lineWidth = 2
    frame.stroke()

    func text(_ string: String, _ f: NSFont, _ color: NSColor, x: CGFloat, y: CGFloat,
              kern: CGFloat = 0, centered: Bool = false) {
        let style = NSMutableParagraphStyle()
        style.alignment = centered ? .center : .left
        let attributed = NSAttributedString(string: string, attributes: [
            .font: f, .foregroundColor: color, .kern: kern, .paragraphStyle: style,
        ])
        let size = attributed.size()
        // Text is drawn upright: undo the flip around its box.
        NSGraphicsContext.saveGraphicsState()
        let t = NSAffineTransform()
        t.translateX(by: centered ? x - size.width / 2 : x, yBy: y + size.height)
        t.scaleX(by: 1, yBy: -1)
        t.concat()
        attributed.draw(at: .zero)
        NSGraphicsContext.restoreGraphicsState()
    }

    let heading = font(["Archivo-ExtraBold", "Archivo Black", "HelveticaNeue-CondensedBold"], 26, .heavy)
    text("Drag MokkaTerm to Applications", heading, ink, x: width / 2, y: 40, kern: -0.6, centered: true)

    // The arrow between the icons: heavy shaft and a solid head, in ink with a crema core.
    let from = appX + 86, to = applicationsX - 86
    let shaft = NSBezierPath()
    shaft.move(to: NSPoint(x: from, y: iconY))
    shaft.line(to: NSPoint(x: to - 12, y: iconY))
    shaft.lineWidth = 5
    shaft.lineCapStyle = .butt
    ink.setStroke()
    shaft.stroke()
    let head = NSBezierPath()
    head.move(to: NSPoint(x: to, y: iconY))
    head.line(to: NSPoint(x: to - 26, y: iconY - 15))
    head.line(to: NSPoint(x: to - 26, y: iconY + 15))
    head.close()
    crema.setFill()
    head.fill()
    ink.setStroke()
    head.lineWidth = 2.5
    head.lineJoinStyle = .miter
    head.stroke()

    let body = font(["Archivo-Medium", "HelveticaNeue"], 13, .medium)
    text("Then open it from Launchpad or Spotlight.", body, inkSoft, x: width / 2, y: 292,
         centered: true)

    // Honest about the build: it is not signed or notarized.
    let mono = font(["JetBrainsMono-Regular", "Menlo-Regular"], 10.5, .regular)
    text("macOS blocks the first launch? Run:", body, inkSoft, x: width / 2, y: 332, centered: true)
    text("xattr -d com.apple.quarantine /Applications/MokkaTerm.app", mono, ink, x: width / 2,
         y: 352, centered: true)

    NSGraphicsContext.restoreGraphicsState()
    return rep.representation(using: .png, properties: [:])!
}

let output = URL(fileURLWithPath: CommandLine.arguments.count > 1 ? CommandLine.arguments[1] : ".")
try FileManager.default.createDirectory(at: output, withIntermediateDirectories: true)
try draw(scale: 1).write(to: output.appendingPathComponent("background.png"))
try draw(scale: 2).write(to: output.appendingPathComponent("background@2x.png"))
print("wrote background.png and background@2x.png in \(output.path)")
