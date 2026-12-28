import AppKit
import QuartzCore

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
    let mist = dark ? NSColor(srgbRed: 0.19, green: 0.23, blue: 0.25, alpha: 1)
                    : NSColor(srgbRed: 0.91, green: 0.95, blue: 0.95, alpha: 1)
    let lilac = dark ? NSColor(srgbRed: 0.22, green: 0.22, blue: 0.25, alpha: 1)
                     : NSColor(srgbRed: 0.95, green: 0.94, blue: 0.96, alpha: 1)
    let ink = NSColor(white: dark ? 0.94 : 0.29, alpha: 1)
    NSGradient(starting: mist, ending: lilac)?.draw(in: shape, angle: 10)
    NSColor(white: dark ? 0.34 : 0.86, alpha: 1).setStroke()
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
      let check = dark ? NSColor(srgbRed: 0.71, green: 0.81, blue: 0.8, alpha: 1)
                       : NSColor(srgbRed: 0.32, green: 0.45, blue: 0.47, alpha: 1)
      check.setStroke()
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
    guard let area = NSScreen.screens.first(where: { $0.frame.contains(mouse) })?.frame else { return }
    let size = panel.frame.size
    let x = mouse.x + size.width + 4 <= area.maxX ? mouse.x + 4 : mouse.x - 4 - size.width
    let y = mouse.y + size.height + 4 <= area.maxY ? mouse.y + 4 : mouse.y - 4 - size.height
    panel.setFrameOrigin(NSPoint(x: x.rounded(), y: y.rounded()))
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
