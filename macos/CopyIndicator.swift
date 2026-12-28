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
  case flat, glossy, linear, vercel, discord
}

enum IndicatorContent: Int {
  case textAndCheck, checkOnly, textOnly

  var canvas: NSSize {
    switch self {
    case .textAndCheck: return NSSize(width: 86, height: 44)
    case .checkOnly: return NSSize(width: 61, height: 44)
    case .textOnly: return NSSize(width: 74, height: 44)
    }
  }

  var visualCenter: CGFloat { self == .textAndCheck ? 40 : canvas.width / 2 }
}

/// Draws the capsule on a flipped canvas. Shared by the indicator and the settings sample.
struct CapsulePainter {
  /// The settled frame, fully open with the check drawn.
  static let settled: CGFloat = 200

  var elapsed = CapsulePainter.settled
  var dark: Bool
  var style: IndicatorStyle
  var content: IndicatorContent = .textAndCheck
  var size: CGFloat = 1
  var backingScale: CGFloat

  /// One device pixel in base coordinates, so hairlines stay crisp at every size and density.
  private var pixel: CGFloat { 1 / (backingScale * size) }

  private func progress(_ start: CGFloat, _ duration: CGFloat) -> CGFloat {
    let t = max(0, min(1, (elapsed - start) / duration))
    return t * t * (3 - 2 * t)
  }

  private func capsule(_ rect: NSRect) -> NSBezierPath {
    NSBezierPath(roundedRect: rect, xRadius: rect.height / 2, yRadius: rect.height / 2)
  }

  /// A small check beside the word, drawn with the original two strokes.
  private func textCheck(from start: NSPoint, size: CGFloat, width: CGFloat, color: NSColor) {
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

  /// A centered check whose drawn bounds are `width` × `height` before the round pen.
  private func centeredCheck(center: NSPoint, color: NSColor, drop: CGFloat = 0) {
    let pen = 3 * progress(95, 105)
    guard pen > 0 else { return }
    let width: CGFloat = 10
    let height: CGFloat = 7
    let start = NSPoint(x: center.x - width / 2, y: center.y + drop)
    let bend = NSPoint(x: start.x + width * 0.35, y: start.y + height / 2)
    let end = NSPoint(x: start.x + width, y: start.y - height / 2)
    let path = NSBezierPath()
    path.move(to: start)
    if pen <= 1 {
      let t = min(1, pen)
      path.line(to: NSPoint(x: start.x + (bend.x - start.x) * t,
                            y: start.y + (bend.y - start.y) * t))
    } else {
      path.line(to: bend)
      let t = min(1, (pen - 1) / 2)
      path.line(to: NSPoint(x: bend.x + (end.x - bend.x) * t,
                            y: bend.y + (end.y - bend.y) * t))
    }
    path.lineWidth = 2
    path.lineCapStyle = .round
    path.lineJoinStyle = .round
    color.setStroke()
    path.stroke()
  }

  private func drawWord(_ ink: NSColor) {
    let font = NSFont.systemFont(ofSize: 11.5)
    let offset = -5 * (1 - progress(18, 130)) + 5 * progress(610, 125)
    for (i, glyph) in ["已", "复", "制"].enumerated() {
      let enter = progress(18 + CGFloat(i) * 23, 86)
      let leave = progress(610 + CGFloat(i) * 20, 67)
      let color = ink.withAlphaComponent(enter * (1 - leave))
      let position = NSPoint(x: 20 + CGFloat(i) * 11.5 + offset, y: 14)
      (glyph as NSString).draw(at: position, withAttributes: [.font: font, .foregroundColor: color])
    }
  }

  private func drawStyled(_ rect: NSRect, exit: CGFloat) {
    let ink: NSColor
    let check: NSColor
    switch style {
    case .flat:
      let shape = capsule(rect)
      NSColor.hex(dark ? 0x0a0a0a : 0xffffff).setFill()
      shape.fill()
      NSColor.hex(dark ? 0x444444 : 0xd4d4d4).setStroke()
      shape.lineWidth = pixel
      shape.stroke()
      shape.addClip()
      ink = .hex(dark ? 0xededed : 0x171717)
      check = .hex(dark ? 0x00dc82 : 0x008a4e)
    case .linear:
      let radius = rect.height / 3
      func gradient(_ bounds: NSRect, _ r: CGFloat, _ start: Int, _ end: Int) {
        let path = NSBezierPath(roundedRect: bounds, xRadius: r, yRadius: r)
        path.addClip()
        NSGradient(starting: .hex(start), ending: .hex(end))?.draw(in: path, angle: 20)
      }
      gradient(rect, radius, 0x8dc8c4, 0x424c53)
      gradient(rect.insetBy(dx: pixel, dy: pixel), radius - pixel, 0x303e43, 0x13171a)
      ink = .hex(0xf2fafa)
      check = .hex(0x79eedb)
    case .vercel:
      let radius = rect.height / 5
      let shape = NSBezierPath(roundedRect: rect, xRadius: radius, yRadius: radius)
      NSColor.hex(dark ? 0xffffff : 0x080808).setFill()
      shape.fill()
      shape.addClip()
      ink = .hex(dark ? 0x101010 : 0xffffff)
      check = ink
    case .discord:
      NSColor.hex(0x005d85).setFill()
      capsule(rect).fill()
      var face = rect
      face.size.height *= 0.92
      NSColor.hex(0x0084b8).setFill()
      capsule(face).fill()
      capsule(rect).addClip()
      ink = .white
      check = .white
    case .glossy:
      drawGlossy(rect, exit: exit)
      return
    }
    switch content {
    case .textAndCheck, .textOnly:
      drawWord(ink)
      guard content == .textAndCheck else { return }
      textCheck(from: NSPoint(x: 59 + 9 * exit, y: 22), size: 2.5, width: 1.45, color: check)
    case .checkOnly:
      centeredCheck(center: NSPoint(x: rect.midX, y: rect.midY), color: check)
    }
  }

  /// The green glass capsule from the app icon, with optional dark forest text.
  private func drawGlossy(_ rect: NSRect, exit: CGFloat) {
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

    let inside = rect.insetBy(dx: pixel, dy: pixel)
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

    let lip = NSColor.hex(0x1f6347)
    switch content {
    case .textAndCheck, .textOnly:
      drawWord(.hex(0x1b4332))
      guard content == .textAndCheck else { return }
      // A soft lip lifts the check off the glass.
      let layers: [(CGFloat, NSColor)] = [
        (0.8, lip.withAlphaComponent(0.16)), (0.4, lip.withAlphaComponent(0.3)),
        (0, NSColor.hex(0xf6fcf8))
      ]
      for (drop, color) in layers {
        textCheck(from: NSPoint(x: 59 + 9 * exit, y: 22 + drop), size: 2.5, width: 1.45, color: color)
      }
    case .checkOnly:
      let center = NSPoint(x: rect.midX, y: rect.midY)
      let layers: [(CGFloat, NSColor)] = [
        (1.1, lip.withAlphaComponent(0.16)), (0.55, lip.withAlphaComponent(0.3)),
        (0, NSColor.hex(0xf6fcf8))
      ]
      for (drop, color) in layers {
        centeredCheck(center: center, color: color, drop: drop)
      }
    }
  }

  func draw() {
    let u = 1 - min(elapsed / 165, 1)
    let open = 1 - u * u * u
    let exit = progress(610, 170)
    let travel = content.canvas.width - 30
    let left = 5 + 4 * open + travel * exit
    let right = 21 + travel * open + 4 * exit
    let h = 12 + 12 * (open - exit)
    let rect = NSRect(x: left, y: 22 - h / 2, width: right - left, height: h)
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current?.cgContext.scaleBy(x: size, y: size)
    drawStyled(rect, exit: exit)
    NSGraphicsContext.restoreGraphicsState()
  }
}

private final class ConfirmationView: NSView {
  override var isFlipped: Bool { true }
  var elapsed: CGFloat = 0
  var dark = false
  var style = IndicatorStyle.flat
  var content = IndicatorContent.textAndCheck
  var size: CGFloat = 1

  override func draw(_ dirtyRect: NSRect) {
    NSGraphicsContext.current?.cgContext.clear(bounds)
    CapsulePainter(elapsed: elapsed, dark: dark, style: style, content: content, size: size,
                   backingScale: window?.backingScaleFactor ?? 1).draw()
  }
}

@MainActor
final class CopyIndicator: NSObject {
  private let view = ConfirmationView(frame: NSRect(x: 0, y: 0, width: 86, height: 44))
  private let panel: NSPanel
  private var frameTimer: Timer?
  private var wakeTimer: Timer?
  private var start: CFTimeInterval = 0
  private var refreshRate = 60
  private var opacity: CGFloat = 0.9
  private var reduced = false

  private enum Wake { case dismiss, resume }
  private var pendingWake = Wake.dismiss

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
    guard let screen = NSScreen.screens.first(where: { NSMouseInRect(mouse, $0.frame, false) }) else { return }
    let area = screen.frame
    let content = Preferences.content
    let magnification = CGFloat(Preferences.size) / 100
    let canvas = NSSize(width: content.canvas.width * magnification,
                        height: content.canvas.height * magnification)
    let position = Preferences.position
    let offset = cursorCenterOffset()
    var anchor = mouse
    // Align across the chosen direction only, so the gap still starts at the hotspot.
    switch position {
    case .left, .right: anchor.y -= offset.y // Screen Y increases upward; cursor rows run downward.
    case .above, .below: anchor.x += offset.x
    }
    let origin = position.origin(for: anchor, size: canvas,
                                 center: content.visualCenter * magnification, in: area)
    panel.setFrame(NSRect(origin: origin, size: canvas), display: false)
    view.style = Preferences.style
    view.content = content
    view.size = magnification
    opacity = CGFloat(Preferences.opacity) / 100
    view.dark = panel.effectiveAppearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua
    reduced = NSWorkspace.shared.accessibilityDisplayShouldReduceMotion
    let fps = screen.maximumFramesPerSecond
    refreshRate = min(144, max(30, fps > 0 ? fps : 60))
    start = CACurrentMediaTime()
    update(0)
    panel.orderFrontRegardless()
    if reduced {
      scheduleWake(after: 0.78, for: .dismiss)
    } else {
      startFrameTimer()
    }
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

  private func startFrameTimer() {
    frameTimer?.invalidate()
    let timer = Timer(timeInterval: 1.0 / Double(refreshRate), target: self,
                      selector: #selector(frameTick(_:)), userInfo: nil, repeats: true)
    timer.tolerance = 0
    RunLoop.main.add(timer, forMode: .common)
    frameTimer = timer
  }

  private func scheduleWake(after delay: TimeInterval, for wake: Wake) {
    wakeTimer?.invalidate()
    pendingWake = wake
    let timer = Timer(timeInterval: max(0, delay), target: self,
                      selector: #selector(wakeFired(_:)), userInfo: nil, repeats: false)
    timer.tolerance = 0
    RunLoop.main.add(timer, forMode: .common)
    wakeTimer = timer
  }

  @objc private func wakeFired(_ sender: Timer) {
    guard wakeTimer === sender else { return }
    wakeTimer = nil
    switch pendingWake {
    case .dismiss: dismiss()
    case .resume: resumeAfterHold()
    }
  }

  @objc private func frameTick(_ sender: Timer) {
    guard frameTimer === sender else { return }
    let ms = CGFloat((CACurrentMediaTime() - start) * 1000)
    if ms >= 780 {
      dismiss()
      return
    }
    update(ms)
    if ms >= 200 && ms < 610 {
      // The capsule is held still; sleep until the exit starts.
      frameTimer?.invalidate()
      frameTimer = nil
      scheduleWake(after: Double(610 - ms) / 1000, for: .resume)
    }
  }

  private func resumeAfterHold() {
    let ms = CGFloat((CACurrentMediaTime() - start) * 1000)
    if ms >= 780 {
      dismiss()
      return
    }
    update(max(610, ms))
    startFrameTimer()
  }

  private func update(_ ms: CGFloat) {
    view.elapsed = reduced ? 200 : ms
    let fade = reduced ? 1 : min(1, min(ms / 68, (780 - ms) / 102))
    panel.alphaValue = fade * opacity
    view.needsDisplay = true
  }

  func dismiss() {
    frameTimer?.invalidate()
    frameTimer = nil
    wakeTimer?.invalidate()
    wakeTimer = nil
    panel.orderOut(nil)
  }
}
