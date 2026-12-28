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

  func origin(for mouse: NSPoint, size: NSSize, in area: NSRect) -> NSPoint {
    let gap: CGFloat = 20
    let right = mouse.x + gap
    let left = mouse.x - gap - size.width
    // AppKit screen coordinates increase upward.
    let above = mouse.y + gap
    let below = mouse.y - gap - size.height
    var x = mouse.x - size.width / 2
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

private final class ConfirmationView: NSView {
  override var isFlipped: Bool { true }
  var elapsed: CGFloat = 0
  var dark = false

  private func progress(_ start: CGFloat, _ duration: CGFloat) -> CGFloat {
    let t = max(0, min(1, (elapsed - start) / duration))
    return t * t * (3 - 2 * t)
  }

  override func draw(_ dirtyRect: NSRect) {
    guard let ctx = NSGraphicsContext.current?.cgContext else { return }
    ctx.clear(bounds)
    let u = 1 - min(elapsed / 165, 1)
    let open = 1 - u * u * u
    let exit = progress(610, 170)
    let x = 5 + 4 * open + 56 * exit
    let w = 16 + 52 * (open - exit)
    let h = 12 + 12 * (open - exit)
    let rect = NSRect(x: x, y: 22 - h / 2, width: w, height: h)
    let shape = NSBezierPath(roundedRect: rect, xRadius: h / 2, yRadius: h / 2)
    let ink = NSColor.hex(dark ? 0xededed : 0x171717)
    NSColor.hex(dark ? 0x0a0a0a : 0xffffff).setFill()
    shape.fill()
    NSColor.hex(dark ? 0x444444 : 0xd4d4d4).setStroke()
    shape.lineWidth = 1 / (window?.backingScaleFactor ?? 1)
    shape.stroke()
    NSGraphicsContext.saveGraphicsState()
    shape.addClip()
    let font = NSFont.systemFont(ofSize: 11.5)
    let offset = -5 * (1 - progress(18, 130)) + 5 * progress(610, 125)
    for (i, glyph) in ["已", "复", "制"].enumerated() {
      let enter = progress(18 + CGFloat(i) * 23, 86)
      let leave = progress(610 + CGFloat(i) * 20, 67)
      let color = ink.withAlphaComponent(enter * (1 - leave))
      let position = NSPoint(x: 20 + CGFloat(i) * 11.5 + offset, y: 14)
      (glyph as NSString).draw(at: position, withAttributes: [.font: font, .foregroundColor: color])
    }
    let pen = 3 * progress(95, 105)
    if pen > 0 {
      let path = NSBezierPath()
      path.move(to: NSPoint(x: 59 + 9 * exit, y: 22))
      path.relativeLine(to: NSPoint(x: 2.5 * min(1, pen), y: 2.5 * min(1, pen)))
      if pen > 1 { path.relativeLine(to: NSPoint(x: 2.5 * (pen - 1), y: -2.75 * (pen - 1))) }
      path.lineWidth = 1.45
      path.lineCapStyle = .round
      path.lineJoinStyle = .round
      NSColor.hex(dark ? 0x00dc82 : 0x008a4e).setStroke()
      path.stroke()
    }
    NSGraphicsContext.restoreGraphicsState()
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
    panel.setFrameOrigin(Preferences.position.origin(for: mouse, size: panel.frame.size, in: area))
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
