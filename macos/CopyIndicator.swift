import AppKit
import QuartzCore

extension NSColor {
  static func hex(_ value: Int) -> NSColor {
    NSColor(srgbRed: CGFloat((value >> 16) & 255) / 255,
            green: CGFloat((value >> 8) & 255) / 255,
            blue: CGFloat(value & 255) / 255, alpha: 1)
  }
}

enum IndicatorPosition: Int {
  case right, left, above, below

  func origin(for mouse: NSPoint, size: NSSize, center: CGFloat, in area: NSRect) -> NSPoint {
    let gap: CGFloat = 20
    let right = mouse.x + gap
    let left = mouse.x - gap - size.width
    // AppKit screen coordinates increase upward.
    let above = mouse.y + gap
    let below = mouse.y - gap - size.height
    var x = mouse.x - center
    var y = mouse.y - size.height / 2
    switch self {
    case .right: x = right + size.width <= area.maxX ? right : left
    case .left: x = left >= area.minX ? left : right
    case .above: y = above + size.height <= area.maxY ? above : below
    case .below: y = below >= area.minY ? below : above
    }
    return NSPoint(x: max(area.minX, min(x.rounded(), area.maxX - size.width)),
                   y: max(area.minY, min(y.rounded(), area.maxY - size.height)))
  }
}

private final class IndicatorPanel: NSPanel {
  override var canBecomeKey: Bool { false }
  override var canBecomeMain: Bool { false }
}

enum IndicatorStyle: Int {
  case flat, glossy

  /// Both capsules keep a 9 pt margin, so the gap to the pointer is the same.
  var canvas: NSSize { NSSize(width: self == .flat ? 86 : 61, height: 44) }

  /// Where the eye finds the middle of the capsule. In "已复制 ✓" the word outweighs the thin
  /// check, so it sits just right of the word's center (37) and left of the capsule's (43).
  /// A lone check is centered.
  var visualCenter: CGFloat { self == .flat ? 40 : 30.5 }
}

/// Draws the capsule on a flipped canvas. Shared by the indicator and the settings sample.
struct CapsulePainter {
  /// The settled frame, fully open with the check drawn.
  static let settled: CGFloat = 200

  var elapsed = CapsulePainter.settled
  var dark: Bool
  var style: IndicatorStyle
  var scale: CGFloat

  private func progress(_ start: CGFloat, _ duration: CGFloat) -> CGFloat {
    let t = max(0, min(1, (elapsed - start) / duration))
    return t * t * (3 - 2 * t)
  }

  private func capsule(_ rect: NSRect) -> NSBezierPath {
    NSBezierPath(roundedRect: rect, xRadius: rect.height / 2, yRadius: rect.height / 2)
  }

  private func stroke(from start: NSPoint, size: CGFloat, width: CGFloat, color: NSColor) {
    let pen = 3 * progress(95, 105)
    guard pen > 0 else { return }
    let path = NSBezierPath()
    path.move(to: start)
    path.relativeLine(to: NSPoint(x: size * min(1, pen), y: size * min(1, pen)))
    if pen > 1 { path.relativeLine(to: NSPoint(x: size * 1.02 * (pen - 1), y: -size * 1.05 * (pen - 1))) }
    path.lineWidth = width
    path.lineCapStyle = .round
    path.lineJoinStyle = .round
    color.setStroke()
    path.stroke()
  }

  private func drawFlat(_ rect: NSRect, exit: CGFloat) {
    let shape = capsule(rect)
    NSColor.hex(dark ? 0x0a0a0a : 0xffffff).setFill()
    shape.fill()
    NSColor.hex(dark ? 0x444444 : 0xd4d4d4).setStroke()
    shape.lineWidth = 1 / scale
    shape.stroke()

    shape.addClip()
    let ink = NSColor.hex(dark ? 0xededed : 0x171717)
    let font = NSFont.systemFont(ofSize: 11.5)
    let offset = -5 * (1 - progress(18, 130)) + 5 * progress(610, 125)
    for (i, glyph) in ["已", "复", "制"].enumerated() {
      let enter = progress(18 + CGFloat(i) * 23, 86)
      let leave = progress(610 + CGFloat(i) * 20, 67)
      let color = ink.withAlphaComponent(enter * (1 - leave))
      let position = NSPoint(x: 20 + CGFloat(i) * 11.5 + offset, y: 14)
      (glyph as NSString).draw(at: position, withAttributes: [.font: font, .foregroundColor: color])
    }
    stroke(from: NSPoint(x: 59 + 9 * exit, y: 22), size: 2.5, width: 1.45, color: .hex(dark ? 0x00dc82 : 0x008a4e))
  }

  /// The green glass capsule from the app icon, holding only a check.
  private func drawGlossy(_ rect: NSRect) {
    // Scales with the height, so the shadow stays on the canvas while moving.
    let k = rect.height / 24
    NSGraphicsContext.saveGraphicsState()
    let shadow = NSShadow()
    shadow.shadowColor = NSColor.hex(dark ? 0x000000 : 0x1f5c43).withAlphaComponent(dark ? 0.55 : 0.34)
    shadow.shadowBlurRadius = 5 * k
    shadow.shadowOffset = NSSize(width: 0, height: -2 * k) // Shadows ignore the flipped canvas.
    shadow.set()
    NSColor.hex(0x4c9a77).setFill()
    capsule(rect).fill()
    NSGraphicsContext.restoreGraphicsState()

    let inside = rect.insetBy(dx: 1 / scale, dy: 1 / scale)
    capsule(inside).addClip()
    let glass = NSGradient(colors: [NSColor.hex(0x8bcca4), NSColor.hex(0x70bd8e), NSColor.hex(0x55aa88)])
    glass?.draw(from: NSPoint(x: inside.minX, y: inside.midY - inside.width * 0.23),
                to: NSPoint(x: inside.maxX, y: inside.midY + inside.width * 0.23),
                options: [.drawsBeforeStartingLocation, .drawsAfterEndingLocation])
    let shine = NSGradient(starting: NSColor.white.withAlphaComponent(0.24), ending: NSColor.white.withAlphaComponent(0))
    shine?.draw(from: NSPoint(x: 0, y: inside.minY), to: NSPoint(x: 0, y: inside.minY + inside.height * 0.6), options: [])
    let rim = capsule(inside.insetBy(dx: 0.5, dy: 0.5))
    rim.lineWidth = 0.8
    NSColor.white.withAlphaComponent(0.3).setStroke()
    rim.stroke()

    // A soft lip lifts the check off the glass.
    let lip = NSColor.hex(0x1f6347)
    let layers: [(CGFloat, NSColor)] = [
      (1.3, lip.withAlphaComponent(0.16)), (0.7, lip.withAlphaComponent(0.3)), (0, NSColor.hex(0xf6fcf8))
    ]
    for (drop, color) in layers {
      stroke(from: NSPoint(x: rect.midX - 6.4 * k, y: rect.midY + (0.2 + drop) * k),
             size: 4.2 * k, width: 3 * k, color: color)
    }
  }

  func draw() {
    let u = 1 - min(elapsed / 165, 1)
    let open = 1 - u * u * u
    let exit = progress(610, 170)
    let travel = style.canvas.width - 30
    let left = 5 + 4 * open + travel * exit
    let right = 21 + travel * open + 4 * exit
    let h = 12 + 12 * (open - exit)
    let rect = NSRect(x: left, y: 22 - h / 2, width: right - left, height: h)
    NSGraphicsContext.saveGraphicsState()
    if style == .glossy { drawGlossy(rect) } else { drawFlat(rect, exit: exit) }
    NSGraphicsContext.restoreGraphicsState()
  }
}

private final class ConfirmationView: NSView {
  override var isFlipped: Bool { true }
  var elapsed: CGFloat = 0
  var dark = false
  var style = IndicatorStyle.flat

  override func draw(_ dirtyRect: NSRect) {
    NSGraphicsContext.current?.cgContext.clear(bounds)
    CapsulePainter(elapsed: elapsed, dark: dark, style: style, scale: window?.backingScaleFactor ?? 1).draw()
  }
}

@MainActor
final class CopyIndicator: NSObject {
  private let view = ConfirmationView(frame: NSRect(x: 0, y: 0, width: 86, height: 44))
  private let panel: NSPanel
  private var timer: Timer?
  private var start: CFTimeInterval = 0
  private var reduced = false

  override init() {
    panel = IndicatorPanel(contentRect: NSRect(x: 0, y: 0, width: 86, height: 44),
                           styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
    super.init()
    panel.isOpaque = false
    panel.backgroundColor = .clear
    panel.hasShadow = false
    panel.animationBehavior = .none
    panel.hidesOnDeactivate = false
    panel.ignoresMouseEvents = true
    panel.level = .statusBar
    panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .stationary, .ignoresCycle]
    panel.isExcludedFromWindowsMenu = true
    panel.contentView = view
  }

  func show() {
    dismiss()
    let mouse = NSEvent.mouseLocation
    guard let area = NSScreen.screens.first(where: { NSMouseInRect(mouse, $0.frame, false) })?.frame else { return }
    let position = Preferences.position
    let offset = cursorCenterOffset()
    var anchor = mouse
    // Align across the chosen direction only, so the gap still starts at the hotspot.
    switch position {
    case .left, .right: anchor.y -= offset.y // Screen Y increases upward; cursor rows run downward.
    case .above, .below: anchor.x += offset.x
    }
    let style = Preferences.style
    let origin = position.origin(for: anchor, size: style.canvas, center: style.visualCenter, in: area)
    panel.setFrame(NSRect(origin: origin, size: style.canvas), display: false)
    view.style = style
    view.dark = panel.effectiveAppearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua
    reduced = NSWorkspace.shared.accessibilityDisplayShouldReduceMotion
    start = CACurrentMediaTime()
    update(0)
    panel.orderFrontRegardless()
    let timer = Timer(timeInterval: reduced ? 0.78 : 1.0 / 60, target: self, selector: #selector(tick(_:)),
                      userInfo: nil, repeats: !reduced)
    RunLoop.main.add(timer, forMode: .common)
    self.timer = timer
  }

  /// Center of mass of the cursor relative to its hotspot, ignoring padding and faint shadows.
  private func cursorCenterOffset() -> NSPoint {
    guard let cursor = NSCursor.currentSystem else { return .zero }
    let image = cursor.image
    guard let cg = image.cgImage(forProposedRect: nil, context: nil, hints: nil) else { return .zero }
    let bitmap = NSBitmapImageRep(cgImage: cg)
    var x: CGFloat = 0, y: CGFloat = 0, count: CGFloat = 0
    for row in 0..<cg.height {
      for column in 0..<cg.width where (bitmap.colorAt(x: column, y: row)?.alphaComponent ?? 0) >= 0.5 {
        x += CGFloat(column) + 0.5
        y += CGFloat(row) + 0.5
        count += 1
      }
    }
    guard count > 0 else { return .zero }
    return NSPoint(x: x / count * image.size.width / CGFloat(cg.width) - cursor.hotSpot.x,
                   y: y / count * image.size.height / CGFloat(cg.height) - cursor.hotSpot.y)
  }

  @objc private func tick(_ sender: Timer) {
    guard timer === sender else { return }
    let ms = CGFloat((CACurrentMediaTime() - start) * 1000)
    if reduced || ms >= 780 { dismiss() } else { update(ms) }
  }

  private func update(_ ms: CGFloat) {
    view.elapsed = reduced ? 200 : ms
    panel.alphaValue = reduced ? 1 : min(1, min(ms / 68, (780 - ms) / 102))
    view.needsDisplay = true
  }

  func dismiss() {
    timer?.invalidate()
    timer = nil
    panel.orderOut(nil)
  }
}
