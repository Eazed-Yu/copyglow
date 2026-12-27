import AppKit
import QuartzCore

private final class IndicatorPanel: NSPanel {
  override var canBecomeKey: Bool { false }
  override var canBecomeMain: Bool { false }
}

@MainActor
final class CopyIndicator: NSObject {
  private let canvasSize: CGFloat = 28
  private let duration: CFTimeInterval = 0.58
  private let fadeDuration: CFTimeInterval = 0.13
  private var tracking: Timer?
  private let panel: NSPanel
  private let rootLayer = CALayer()
  private let pulseRing = CAShapeLayer()
  private let rearPlate = CALayer()
  private let badge = CALayer()
  private let checkmark = CAShapeLayer()
  private var dismissal: Timer?

  override init() {
    let bounds = NSRect(x: 0, y: 0, width: canvasSize, height: canvasSize)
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
    rootLayer.frame = bounds
    view.layer?.addSublayer(rootLayer)

    let center = CGPoint(x: canvasSize / 2, y: canvasSize / 2)
    let ringBounds = CGRect(x: 0, y: 0, width: 14, height: 14)
    pulseRing.bounds = ringBounds
    pulseRing.position = center
    pulseRing.path = CGPath(ellipseIn: ringBounds, transform: nil)
    pulseRing.fillColor = nil
    pulseRing.lineWidth = 1.4
    pulseRing.opacity = 0
    rootLayer.addSublayer(pulseRing)

    rearPlate.bounds = CGRect(x: 0, y: 0, width: 11.4, height: 11.4)
    rearPlate.position = center
    rearPlate.cornerRadius = 3.1
    rearPlate.borderWidth = 0.85
    rearPlate.opacity = 0
    rootLayer.addSublayer(rearPlate)

    badge.bounds = CGRect(x: 0, y: 0, width: 14.4, height: 14.4)
    badge.position = center
    badge.cornerRadius = 7.2
    badge.borderWidth = 0.95
    rootLayer.addSublayer(badge)

    checkmark.fillColor = nil
    checkmark.lineCap = .round
    checkmark.lineJoin = .round
    badge.addSublayer(checkmark)
  }

  private func configureCheckmark(for size: CGFloat, scale: CGFloat) {
    let cx = size / 2
    let cy = size / 2
    let path = CGMutablePath()
    // AppKit uses bottom-left origin (y-up)
    path.move(to: CGPoint(x: cx - 3.2 * scale, y: cy - 0.1 * scale))
    path.addLine(to: CGPoint(x: cx - 1.0 * scale, y: cy - 2.3 * scale))
    path.addLine(to: CGPoint(x: cx + 3.3 * scale, y: cy + 2.0 * scale))
    checkmark.frame = CGRect(x: 0, y: 0, width: size, height: size)
    checkmark.path = path
    checkmark.lineWidth = 1.7 * scale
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
    let x = mouse.x + 6 + size.width <= area.maxX ? mouse.x + 6 : mouse.x - 6 - size.width
    let y = mouse.y - 10 - size.height >= area.minY ? mouse.y - 10 - size.height : mouse.y + 10
    let point = NSPoint(x: x, y: y)
    if panel.frame.origin != point { panel.setFrameOrigin(point) }
    let scale = screen.backingScaleFactor
    checkmark.contentsScale = scale
    pulseRing.contentsScale = scale
    badge.contentsScale = scale
    rearPlate.contentsScale = scale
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

    let style = Preferences.animation
    let reduceMotion = NSWorkspace.shared.accessibilityDisplayShouldReduceMotion
    let dark = panel.effectiveAppearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua
    func color(_ rgb: Int, alpha: CGFloat = 1) -> CGColor {
      NSColor(srgbRed: CGFloat(rgb >> 16) / 255, green: CGFloat((rgb >> 8) & 255) / 255,
              blue: CGFloat(rgb & 255) / 255, alpha: alpha).cgColor
    }

    let surface = color(dark ? 0x181a20 : 0xfefeff)
    let rim = color(dark ? 0x383e4a : 0xc9d4e1)
    let ink = color(dark ? 0x38bdf8 : 0x0f172a)
    let accent = color(dark ? 0x38bdf8 : 0x0284c7)
    let center = CGPoint(x: canvasSize / 2, y: canvasSize / 2)
    let expoOut = CAMediaTimingFunction(controlPoints: 0.16, 1, 0.3, 1)
    let cubicIn = CAMediaTimingFunction(controlPoints: 0.55, 0.06, 0.68, 0.19)
    let fadeStart = (duration - fadeDuration) / duration

    CATransaction.begin()
    CATransaction.setDisableActions(true)
    for layer in [rootLayer, pulseRing, rearPlate, badge, checkmark] {
      layer.removeAllAnimations()
      layer.transform = CATransform3DIdentity
    }

    rootLayer.opacity = 1
    pulseRing.opacity = 0
    pulseRing.strokeColor = accent
    rearPlate.backgroundColor = color(dark ? 0x181a20 : 0xfefeff, alpha: 0.7)
    rearPlate.borderColor = color(dark ? 0x383e4a : 0xc9d4e1, alpha: 0.75)
    rearPlate.opacity = style == .dupe ? 0.62 : 0
    badge.backgroundColor = surface
    badge.borderColor = rim
    badge.opacity = 1
    checkmark.strokeColor = ink
    checkmark.strokeEnd = 1

    if style == .dupe {
      badge.bounds = CGRect(x: 0, y: 0, width: 11.4, height: 11.4)
      badge.cornerRadius = 3.1
      configureCheckmark(for: 11.4, scale: 0.84)
      rearPlate.position = CGPoint(x: center.x - 2.4, y: center.y + 2.4)
      badge.position = CGPoint(x: center.x + 2.2, y: center.y - 2.2)
    } else {
      badge.bounds = CGRect(x: 0, y: 0, width: 14.4, height: 14.4)
      badge.cornerRadius = 7.2
      configureCheckmark(for: 14.4, scale: 1.0)
      badge.position = center
      rearPlate.position = center
    }

    if !reduceMotion {
      let now = CACurrentMediaTime()

      switch style {
      case .spring:
        if entering {
          let pop = CASpringAnimation(keyPath: "transform.scale")
          pop.fromValue = 0.72
          pop.toValue = 1.0
          pop.stiffness = 420
          pop.damping = 21
          pop.mass = 1.0
          pop.duration = pop.settlingDuration
          badge.add(pop, forKey: "pop")

          let draw = CABasicAnimation(keyPath: "strokeEnd")
          draw.fromValue = 0
          draw.toValue = 1
          draw.duration = 0.165
          draw.beginTime = now + 0.025
          draw.fillMode = .backwards
          draw.timingFunction = CAMediaTimingFunction(name: .easeOut)
          checkmark.add(draw, forKey: "draw")
        }
        let exitLift = CABasicAnimation(keyPath: "position.y")
        exitLift.fromValue = center.y
        exitLift.toValue = center.y + 3.0
        exitLift.duration = fadeDuration
        exitLift.beginTime = now + duration - fadeDuration
        exitLift.timingFunction = cubicIn
        exitLift.fillMode = .forwards
        exitLift.isRemovedOnCompletion = false
        badge.add(exitLift, forKey: "exitLift")

        let exitScale = CABasicAnimation(keyPath: "transform.scale")
        exitScale.fromValue = 1.0
        exitScale.toValue = 0.90
        exitScale.duration = fadeDuration
        exitScale.beginTime = now + duration - fadeDuration
        exitScale.timingFunction = cubicIn
        exitScale.fillMode = .forwards
        exitScale.isRemovedOnCompletion = false
        badge.add(exitScale, forKey: "exitScale")

      case .pulse:
        let ringScale = CABasicAnimation(keyPath: "transform.scale")
        ringScale.fromValue = 0.92
        ringScale.toValue = 1.88
        ringScale.duration = 0.36
        ringScale.timingFunction = expoOut
        pulseRing.add(ringScale, forKey: "ringScale")

        let ringFade = CABasicAnimation(keyPath: "opacity")
        ringFade.fromValue = 0.65
        ringFade.toValue = 0.0
        ringFade.duration = 0.36
        ringFade.timingFunction = CAMediaTimingFunction(name: .easeOut)
        pulseRing.add(ringFade, forKey: "ringFade")

        if entering {
          let pop = CABasicAnimation(keyPath: "transform.scale")
          pop.fromValue = 0.86
          pop.toValue = 1.0
          pop.duration = 0.16
          pop.timingFunction = expoOut
          badge.add(pop, forKey: "pop")

          let draw = CABasicAnimation(keyPath: "strokeEnd")
          draw.fromValue = 0
          draw.toValue = 1
          draw.duration = 0.145
          draw.beginTime = now + 0.02
          draw.fillMode = .backwards
          draw.timingFunction = CAMediaTimingFunction(name: .easeOut)
          checkmark.add(draw, forKey: "draw")
        }

      case .lift:
        if entering {
          let glide = CABasicAnimation(keyPath: "position.y")
          glide.fromValue = center.y - 6.5
          glide.toValue = center.y
          glide.duration = 0.22
          glide.timingFunction = expoOut
          badge.add(glide, forKey: "glide")

          let draw = CABasicAnimation(keyPath: "strokeEnd")
          draw.fromValue = 0
          draw.toValue = 1
          draw.duration = 0.175
          draw.beginTime = now + 0.025
          draw.fillMode = .backwards
          draw.timingFunction = CAMediaTimingFunction(name: .easeOut)
          checkmark.add(draw, forKey: "draw")
        }
        let exitLift = CABasicAnimation(keyPath: "position.y")
        exitLift.fromValue = center.y
        exitLift.toValue = center.y + 4.5
        exitLift.duration = fadeDuration
        exitLift.beginTime = now + duration - fadeDuration
        exitLift.timingFunction = cubicIn
        exitLift.fillMode = .forwards
        exitLift.isRemovedOnCompletion = false
        badge.add(exitLift, forKey: "exitLift")

      case .dupe:
        if entering {
          let rearMove = CASpringAnimation(keyPath: "position")
          rearMove.fromValue = NSValue(point: center)
          rearMove.toValue = NSValue(point: CGPoint(x: center.x - 2.4, y: center.y + 2.4))
          rearMove.stiffness = 380
          rearMove.damping = 22
          rearMove.duration = rearMove.settlingDuration
          rearPlate.add(rearMove, forKey: "rearMove")

          let frontMove = CASpringAnimation(keyPath: "position")
          frontMove.fromValue = NSValue(point: center)
          frontMove.toValue = NSValue(point: CGPoint(x: center.x + 2.2, y: center.y - 2.2))
          frontMove.stiffness = 380
          frontMove.damping = 22
          frontMove.duration = frontMove.settlingDuration
          badge.add(frontMove, forKey: "frontMove")

          let draw = CABasicAnimation(keyPath: "strokeEnd")
          draw.fromValue = 0
          draw.toValue = 1
          draw.duration = 0.165
          draw.beginTime = now + 0.04
          draw.fillMode = .backwards
          draw.timingFunction = CAMediaTimingFunction(name: .easeOut)
          checkmark.add(draw, forKey: "draw")
        }
      }

      let fade = CAKeyframeAnimation(keyPath: "opacity")
      if style == .lift && entering {
        fade.values = [0, 1, 1, 0]
        fade.keyTimes = [0, NSNumber(value: 0.10 / duration), NSNumber(value: fadeStart), 1]
      } else {
        fade.values = [1, 1, 0]
        fade.keyTimes = [0, NSNumber(value: fadeStart), 1]
      }
      fade.duration = duration
      fade.fillMode = .forwards
      fade.isRemovedOnCompletion = false
      rootLayer.add(fade, forKey: "fade")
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
