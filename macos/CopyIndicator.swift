import AppKit
import QuartzCore

private final class IndicatorPanel: NSPanel {
  override var canBecomeKey: Bool { false }
  override var canBecomeMain: Bool { false }
}

@MainActor
final class CopyIndicator: NSObject {
  private let canvasSize: CGFloat = 32
  private let duration: Double = 0.70
  private let exitStart: Double = 0.54
  private let exitDuration: Double = 0.16
  private var tracking: Timer?
  private let panel: NSPanel
  private let motionLayer = CALayer()
  private let glowLayer = CAShapeLayer()
  private let gradientLayer = CAGradientLayer()
  private let checkMask = CAShapeLayer()
  private let specularLayer = CAShapeLayer()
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

    motionLayer.frame = bounds
    view.layer?.addSublayer(motionLayer)

    let cx = canvasSize / 2
    let cy = canvasSize / 2
    let path = CGMutablePath()
    // AppKit y-up coordinates matching (-5.2, 0.4) -> (-1.5, 4.1) -> (5.6, -3.5)
    path.move(to: CGPoint(x: cx - 5.2, y: cy - 0.4))
    path.addLine(to: CGPoint(x: cx - 1.5, y: cy - 4.1))
    path.addLine(to: CGPoint(x: cx + 5.6, y: cy + 3.5))

    glowLayer.frame = bounds
    glowLayer.path = path
    glowLayer.fillColor = nil
    glowLayer.lineWidth = 5.4
    glowLayer.lineCap = .round
    glowLayer.lineJoin = .round
    glowLayer.shadowOffset = .zero
    glowLayer.shadowRadius = 2.8
    motionLayer.addSublayer(glowLayer)

    checkMask.frame = bounds
    checkMask.path = path
    checkMask.fillColor = nil
    checkMask.strokeColor = NSColor.white.cgColor
    checkMask.lineWidth = 2.55
    checkMask.lineCap = .round
    checkMask.lineJoin = .round

    gradientLayer.frame = bounds
    gradientLayer.startPoint = CGPoint(x: 0.15, y: 0.25)
    gradientLayer.endPoint = CGPoint(x: 0.85, y: 0.75)
    gradientLayer.mask = checkMask
    motionLayer.addSublayer(gradientLayer)

    let hiPath = CGMutablePath()
    hiPath.move(to: CGPoint(x: cx - 5.35, y: cy - 0.05))
    hiPath.addLine(to: CGPoint(x: cx - 1.65, y: cy - 3.75))
    hiPath.addLine(to: CGPoint(x: cx + 5.45, y: cy + 3.85))
    specularLayer.frame = bounds
    specularLayer.path = hiPath
    specularLayer.fillColor = nil
    specularLayer.lineWidth = 0.85
    specularLayer.lineCap = .round
    specularLayer.lineJoin = .round
    motionLayer.addSublayer(specularLayer)
  }

  // Analytical second-order damped harmonic oscillator (mass = 1)
  private func springEval(t: Double, from: Double, target: Double, v0: Double,
                          stiffness: Double, damping: Double) -> Double {
    if t <= 0 { return from }
    let x0 = from - target
    let w0 = sqrt(stiffness)
    let zeta = damping / (2.0 * w0)
    if zeta < 1.0 {
      let wd = w0 * sqrt(1.0 - zeta * zeta)
      let decay = exp(-zeta * w0 * t)
      let b = (v0 + zeta * w0 * x0) / wd
      return target + decay * (x0 * cos(wd * t) + b * sin(wd * t))
    }
    let decay = exp(-w0 * t)
    return target + decay * (x0 + (v0 + w0 * x0) * t)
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
    let x = mouse.x + 4 + size.width <= area.maxX ? mouse.x + 4 : mouse.x - 4 - size.width
    let y = mouse.y - 8 - size.height >= area.minY ? mouse.y - 8 - size.height : mouse.y + 8
    let point = NSPoint(x: x, y: y)
    if panel.frame.origin != point { panel.setFrameOrigin(point) }
    let scale = screen.backingScaleFactor
    glowLayer.contentsScale = scale
    checkMask.contentsScale = scale
    gradientLayer.contentsScale = scale
    specularLayer.contentsScale = scale
  }

  func show() {
    placeAtPointer()
    let entering = tracking == nil
    if entering {
      let timer = Timer(timeInterval: 0.008, target: self, selector: #selector(track(_:)),
                        userInfo: nil, repeats: true)
      RunLoop.main.add(timer, forMode: .common)
      tracking = timer
    }
    dismissal?.invalidate()

    let dark = panel.effectiveAppearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua
    func color(_ rgb: Int, alpha: CGFloat = 1) -> CGColor {
      NSColor(srgbRed: CGFloat((rgb >> 16) & 255) / 255,
              green: CGFloat((rgb >> 8) & 255) / 255,
              blue: CGFloat(rgb & 255) / 255, alpha: alpha).cgColor
    }

    CATransaction.begin()
    CATransaction.setDisableActions(true)
    for layer in [motionLayer, glowLayer, checkMask, specularLayer] {
      layer.removeAllAnimations()
    }
    motionLayer.transform = CATransform3DIdentity
    motionLayer.opacity = 1
    glowLayer.strokeEnd = 1
    checkMask.strokeEnd = 1
    specularLayer.strokeEnd = 1

    if dark {
      gradientLayer.colors = [color(0x33dac7), color(0x5dc3ff)]
      glowLayer.strokeColor = color(0x38befa, alpha: 0.24)
      glowLayer.shadowColor = color(0x38befa)
      glowLayer.shadowOpacity = 0.45
      specularLayer.strokeColor = color(0xffffff, alpha: 0.46)
    } else {
      gradientLayer.colors = [color(0x0eb2a6), color(0x258ff5)]
      glowLayer.strokeColor = color(0xffffff, alpha: 0.55)
      glowLayer.shadowColor = color(0xffffff)
      glowLayer.shadowOpacity = 0.70
      specularLayer.strokeColor = color(0xffffff, alpha: 0.34)
    }

    if !NSWorkspace.shared.accessibilityDisplayShouldReduceMotion {
      let samples = 64
      var transforms: [NSValue] = []
      var opacities: [NSNumber] = []
      var keyTimes: [NSNumber] = []
      transforms.reserveCapacity(samples + 1)
      opacities.reserveCapacity(samples + 1)
      keyTimes.reserveCapacity(samples + 1)

      for i in 0...samples {
        let frac = Double(i) / Double(samples)
        let t = frac * duration
        let baseScale: Double
        let stretch: Double
        let angle: Double
        var dy: Double
        var alpha: Double

        if entering {
          baseScale = springEval(t: t, from: 0.22, target: 1.0, v0: 16.5, stiffness: 460, damping: 15.2)
          stretch   = springEval(t: t, from: 0.0,  target: 0.0, v0: 6.8,  stiffness: 390, damping: 13.0)
          angle     = springEval(t: t, from: -0.36, target: 0.0, v0: 8.5, stiffness: 350, damping: 13.5)
          dy        = springEval(t: t, from: 7.0,   target: 0.0, v0: -38.0, stiffness: 380, damping: 16.5)
          alpha     = min(1.0, t / 0.045)
        } else {
          baseScale = springEval(t: t, from: 0.84, target: 1.0, v0: 11.0, stiffness: 440, damping: 15.0)
          stretch   = springEval(t: t, from: 0.0,  target: 0.0, v0: 4.8,  stiffness: 380, damping: 13.5)
          angle     = springEval(t: t, from: -0.14, target: 0.0, v0: 4.5, stiffness: 340, damping: 14.0)
          dy        = springEval(t: t, from: 1.8,   target: 0.0, v0: -16.0, stiffness: 360, damping: 16.0)
          alpha     = 1.0
        }

        let sClamp = max(-0.35, min(0.45, stretch))
        var sx = max(0.05, baseScale / (1.0 + sClamp * 0.85))
        var sy = max(0.05, baseScale * (1.0 + sClamp))

        if t > exitStart {
          let u = min(1.0, (t - exitStart) / exitDuration)
          let exitScale: Double
          if u < 0.32 {
            let p = u / 0.32
            exitScale = 1.0 + 0.085 * sin(p * .pi * 0.5)
          } else {
            let p = (u - 0.32) / 0.68
            exitScale = 1.085 - 0.58 * p * p * p
          }
          sx *= exitScale
          sy *= exitScale
          dy -= 4.5 * u * u
          alpha *= 1.0 - pow(u, 1.55)
        }

        var m = CATransform3DIdentity
        // AppKit y-up: negate dy and angle for consistent orientation
        m = CATransform3DTranslate(m, 0, CGFloat(-dy), 0)
        m = CATransform3DRotate(m, CGFloat(-angle), 0, 0, 1)
        m = CATransform3DScale(m, CGFloat(sx), CGFloat(sy), 1)
        transforms.append(NSValue(caTransform3D: m))
        opacities.append(NSNumber(value: max(0.0, min(1.0, alpha))))
        keyTimes.append(NSNumber(value: frac))
      }

      let bodyAnim = CAKeyframeAnimation(keyPath: "transform")
      bodyAnim.values = transforms
      bodyAnim.keyTimes = keyTimes
      bodyAnim.duration = duration
      bodyAnim.fillMode = .forwards
      bodyAnim.isRemovedOnCompletion = false
      motionLayer.add(bodyAnim, forKey: "springTransform")

      let alphaAnim = CAKeyframeAnimation(keyPath: "opacity")
      alphaAnim.values = opacities
      alphaAnim.keyTimes = keyTimes
      alphaAnim.duration = duration
      alphaAnim.fillMode = .forwards
      alphaAnim.isRemovedOnCompletion = false
      motionLayer.add(alphaAnim, forKey: "springOpacity")

      if entering {
        let draw = CABasicAnimation(keyPath: "strokeEnd")
        draw.fromValue = 0
        draw.toValue = 1
        draw.duration = 0.115
        draw.timingFunction = CAMediaTimingFunction(controlPoints: 0.16, 1, 0.3, 1)
        glowLayer.add(draw, forKey: "draw")
        checkMask.add(draw, forKey: "draw")
        specularLayer.add(draw, forKey: "draw")
      }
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
