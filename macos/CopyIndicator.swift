import AppKit
import QuartzCore

private final class IndicatorPanel: NSPanel {
  override var canBecomeKey: Bool { false }
  override var canBecomeMain: Bool { false }
}

@MainActor
final class CopyIndicator: NSObject {
  private let duration = 0.52
  private var tracking: Timer?
  private let panel: NSPanel
  private let badge = CALayer()
  private let checkmark = CAShapeLayer()
  private var dismissal: Timer?

  override init() {
    let bounds = NSRect(x: 0, y: 0, width: 14, height: 14)
    panel = IndicatorPanel(contentRect: bounds, styleMask: [.borderless, .nonactivatingPanel],
                           backing: .buffered, defer: false)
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

    let view = NSView(frame: bounds)
    view.wantsLayer = true
    panel.contentView = view
    badge.frame = bounds
    badge.cornerRadius = 7
    badge.borderWidth = 0.8
    view.layer?.addSublayer(badge)

    let path = CGMutablePath()
    path.move(to: CGPoint(x: 3.75, y: 7))
    path.addLine(to: CGPoint(x: 6, y: 4.75))
    path.addLine(to: CGPoint(x: 10.25, y: 9))
    checkmark.frame = bounds
    checkmark.path = path
    checkmark.fillColor = nil
    checkmark.lineWidth = 1.75
    checkmark.lineCap = .round
    checkmark.lineJoin = .round
    badge.addSublayer(checkmark)
  }

  @objc private func track(_ timer: Timer) {
    guard timer === tracking else { return }
    placeAtPointer()
  }

  private func placeAtPointer() {
    let mouse = NSEvent.mouseLocation
    guard let screen = NSScreen.screens.first(where: { $0.frame.contains(mouse) }) ?? NSScreen.main else { return }
    let area = screen.frame
    let size = panel.frame.size
    let x = mouse.x + 12 + size.width <= area.maxX ? mouse.x + 12 : mouse.x - 12 - size.width
    let y = mouse.y - 16 - size.height >= area.minY ? mouse.y - 16 - size.height : mouse.y + 16
    let point = NSPoint(x: x, y: y)
    if panel.frame.origin != point { panel.setFrameOrigin(point) }
    checkmark.contentsScale = screen.backingScaleFactor
  }

  func show() {
    placeAtPointer()
    let entering = tracking == nil
    if entering {
      let timer = Timer(timeInterval: 0.01, target: self, selector: #selector(track(_:)),
                        userInfo: nil, repeats: true)
      RunLoop.main.add(timer, forMode: .common)
      tracking = timer
    }
    dismissal?.invalidate()
    CATransaction.begin()
    CATransaction.setDisableActions(true)
    badge.removeAllAnimations()
    checkmark.removeAllAnimations()
    let dark = panel.effectiveAppearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua
    func color(_ rgb: Int) -> CGColor {
      NSColor(srgbRed: CGFloat(rgb >> 16) / 255, green: CGFloat((rgb >> 8) & 255) / 255,
              blue: CGFloat(rgb & 255) / 255, alpha: 1).cgColor
    }
    badge.backgroundColor = color(dark ? 0x202429 : 0xfafcfc)
    badge.borderColor = color(dark ? 0x5c646a : 0xb1bfc0)
    checkmark.strokeColor = color(dark ? 0x70edbf : 0x007855)
    if !NSWorkspace.shared.accessibilityDisplayShouldReduceMotion {
      if entering {
        for (layer, key, start) in [(badge, "transform.scale", 0.92), (checkmark as CALayer, "strokeEnd", 0.0)] {
          let animation = CABasicAnimation(keyPath: key)
          animation.fromValue = start
          animation.toValue = 1
          animation.duration = 0.14
          animation.timingFunction = CAMediaTimingFunction(name: .easeOut)
          layer.add(animation, forKey: key)
        }
      }
      let fade = CAKeyframeAnimation(keyPath: "opacity")
      fade.values = [1, 1, 0]
      fade.keyTimes = [0, 0.78846, 1]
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
    tracking?.invalidate()
    tracking = nil
    dismissal?.invalidate()
    dismissal = nil
    panel.orderOut(nil)
  }
}
