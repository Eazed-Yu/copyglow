import AppKit
import QuartzCore

private final class IndicatorPanel: NSPanel {
  override var canBecomeKey: Bool { false }
  override var canBecomeMain: Bool { false }
}

@MainActor
final class CopyIndicator: NSObject {
  private let duration = 0.65
  private let panel: NSPanel
  private let badge = CALayer()
  private let checkmark = CAShapeLayer()
  private var dismissal: Timer?

  override init() {
    let bounds = NSRect(x: 0, y: 0, width: 22, height: 22)
    panel = IndicatorPanel(contentRect: bounds, styleMask: [.borderless, .nonactivatingPanel],
                           backing: .buffered, defer: false)
    super.init()
    panel.isOpaque = false
    panel.backgroundColor = .clear
    panel.hasShadow = true
    panel.hidesOnDeactivate = false
    panel.ignoresMouseEvents = true
    panel.level = .statusBar
    panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .stationary, .ignoresCycle]
    panel.isExcludedFromWindowsMenu = true

    let view = NSView(frame: bounds)
    view.wantsLayer = true
    panel.contentView = view
    badge.frame = bounds
    badge.cornerRadius = 7
    badge.cornerCurve = .continuous
    view.layer?.addSublayer(badge)

    let path = CGMutablePath()
    path.move(to: CGPoint(x: 5.5, y: 11))
    path.addLine(to: CGPoint(x: 9.5, y: 7))
    path.addLine(to: CGPoint(x: 16.5, y: 15))
    checkmark.frame = bounds
    checkmark.path = path
    checkmark.fillColor = nil
    checkmark.lineWidth = 2.3
    checkmark.lineCap = .round
    checkmark.lineJoin = .round
    badge.addSublayer(checkmark)
  }

  func show() {
    let mouse = NSEvent.mouseLocation
    guard let screen = NSScreen.screens.first(where: { $0.frame.contains(mouse) }) ?? NSScreen.main else { return }
    let area = screen.visibleFrame
    let size = panel.frame.size
    let x = min(max(mouse.x - size.width / 2, area.minX), area.maxX - size.width)
    let below = mouse.y - size.height - 16
    let targetY = below < area.minY ? mouse.y + 12 : below
    let y = min(max(targetY, area.minY), area.maxY - size.height)
    panel.setFrameOrigin(NSPoint(x: x, y: y))

    dismissal?.invalidate()
    CATransaction.begin()
    CATransaction.setDisableActions(true)
    badge.removeAllAnimations()
    checkmark.removeAllAnimations()
    panel.effectiveAppearance.performAsCurrentDrawingAppearance {
      let accent = NSColor.controlAccentColor.usingColorSpace(.sRGB) ?? NSColor.systemBlue
      badge.backgroundColor = accent.cgColor
      let brightness = 0.299 * accent.redComponent + 0.587 * accent.greenComponent + 0.114 * accent.blueComponent
      checkmark.strokeColor = (brightness > 0.55 ? NSColor.black : NSColor.white).cgColor
    }
    if !NSWorkspace.shared.accessibilityDisplayShouldReduceMotion {
      let draw = CABasicAnimation(keyPath: "strokeEnd")
      draw.fromValue = 0
      draw.toValue = 1
      draw.duration = 0.18
      draw.timingFunction = CAMediaTimingFunction(name: .easeOut)
      checkmark.add(draw, forKey: "draw")

      let fade = CAKeyframeAnimation(keyPath: "opacity")
      fade.values = [1, 1, 0]
      fade.keyTimes = [0, 0.75, 1]
      fade.duration = duration
      fade.fillMode = .forwards
      fade.isRemovedOnCompletion = false
      badge.add(fade, forKey: "fade")
    }
    CATransaction.commit()
    panel.orderFrontRegardless()

    let timer = Timer(timeInterval: duration, target: self, selector: #selector(finishDisplay(_:)),
                      userInfo: nil, repeats: false)
    RunLoop.main.add(timer, forMode: .common)
    dismissal = timer
  }

  @objc private func finishDisplay(_ timer: Timer) {
    guard timer === dismissal else { return }
    dismiss()
  }

  func dismiss() {
    dismissal?.invalidate()
    dismissal = nil
    panel.orderOut(nil)
  }
}
