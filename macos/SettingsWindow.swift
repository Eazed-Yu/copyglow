import AppKit
import ServiceManagement

@MainActor
enum LaunchAtLogin {
  static var isEnabled: Bool {
    SMAppService.mainApp.status == .enabled
  }

  static var requiresApproval: Bool {
    SMAppService.mainApp.status == .requiresApproval
  }

  static func setEnabled(_ enabled: Bool) throws {
    if enabled {
      try SMAppService.mainApp.register()
    } else {
      try SMAppService.mainApp.unregister()
    }
  }
}

@MainActor
enum Preferences {
  private static let defaults = UserDefaults.standard
  private static let enabledKey = "enabled"
  private static let appearanceKey = "appearance"

  enum Theme: Int {
    case system, light, dark
  }

  static var enabled: Bool {
    get { defaults.object(forKey: enabledKey) as? Bool ?? true }
    set { defaults.set(newValue, forKey: enabledKey) }
  }

  static var theme: Theme {
    get { Theme(rawValue: defaults.integer(forKey: appearanceKey)) ?? .system }
    set {
      defaults.set(newValue.rawValue, forKey: appearanceKey)
      applyAppearance()
    }
  }

  static func applyAppearance() {
    switch theme {
    case .system: NSApp.appearance = nil
    case .light: NSApp.appearance = NSAppearance(named: .aqua)
    case .dark: NSApp.appearance = NSAppearance(named: .darkAqua) ?? NSAppearance(named: .aqua)
    }
  }
}

// Water-lily greens, shared with the feedback capsule.
private struct LilyPalette {
  let bg, card, border, divider, text, muted, subtle, accent, live, pillBg, switchOff: NSColor
  let hero, heroBorder: NSColor
  let capsule, capsuleBorder, ink, check: NSColor

  static func forAppearance(_ appearance: NSAppearance) -> LilyPalette {
    let dark = appearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua
    func pick(_ light: Int, _ night: Int) -> NSColor { .hex(dark ? night : light) }
    return LilyPalette(
      bg: pick(0xf4f8f3, 0x0f1411), card: pick(0xffffff, 0x161d19),
      border: pick(0xdbe6db, 0x26312b), divider: pick(0xe8f0e8, 0x1f2923),
      text: pick(0x22352d, 0xedf4ee), muted: pick(0x566b60, 0x8fa197),
      subtle: pick(0x9db0a4, 0x5f7067), accent: pick(0x4f8a70, 0x5e9f80),
      live: pick(0x5fae84, 0x7fcb9f), pillBg: pick(0xf3f9f0, 0x1a2420),
      switchOff: pick(0xc3d2c7, 0x2d3932),
      hero: pick(0xdcede0, 0x1e3028),
      heroBorder: pick(0xc6ddcf, 0x2e4238),
      capsule: pick(0xedf7ee, 0x283a32),
      capsuleBorder: pick(0xb9d3c3, 0x4a5f54),
      ink: pick(0x36493f, 0xeff5f0), check: pick(0x4a8468, 0xa9d8bc)
    )
  }

  static func dynamic(_ key: KeyPath<LilyPalette, NSColor>) -> NSColor {
    NSColor(name: nil) { forAppearance($0)[keyPath: key] }
  }
}

private final class HeroView: NSView {
  override func draw(_ dirtyRect: NSRect) {
    let p = LilyPalette.forAppearance(effectiveAppearance)
    let path = NSBezierPath(roundedRect: bounds.insetBy(dx: 0.5, dy: 0.5), xRadius: 12, yRadius: 12)
    p.hero.setFill()
    path.fill()
    p.heroBorder.setStroke()
    path.stroke()
  }
}

/// A still of the feedback capsule.
private final class CapsuleSample: NSView {
  override var isFlipped: Bool { true }
  override var intrinsicContentSize: NSSize { NSSize(width: 68, height: 24) }

  override func draw(_ dirtyRect: NSRect) {
    let p = LilyPalette.forAppearance(effectiveAppearance)
    let path = NSBezierPath(roundedRect: bounds.insetBy(dx: 0.5, dy: 0.5), xRadius: 11.5, yRadius: 11.5)
    p.capsule.setFill()
    path.fill()
    p.capsuleBorder.setStroke()
    path.stroke()
    ("已复制" as NSString).draw(at: NSPoint(x: 11, y: 4), withAttributes: [
      .font: NSFont.systemFont(ofSize: 11.5), .foregroundColor: p.ink
    ])
    let check = NSBezierPath()
    check.move(to: NSPoint(x: 50, y: 12))
    check.line(to: NSPoint(x: 52.5, y: 14.5))
    check.line(to: NSPoint(x: 57.5, y: 9))
    check.lineWidth = 1.45
    check.lineCapStyle = .round
    check.lineJoinStyle = .round
    p.check.setStroke()
    check.stroke()
  }
}

/// NSSwitch always follows the system accent, so draw the switch to keep it green.
private final class LilySwitch: NSButton {
  override var intrinsicContentSize: NSSize { NSSize(width: 38, height: 20) }
  override var focusRingMaskBounds: NSRect { bounds }

  override init(frame frameRect: NSRect) {
    super.init(frame: frameRect)
    setButtonType(.switch)
    title = ""
  }

  @available(*, unavailable)
  required init?(coder: NSCoder) { return nil }

  override func drawFocusRingMask() {
    NSBezierPath(roundedRect: bounds, xRadius: 10, yRadius: 10).fill()
  }

  override func draw(_ dirtyRect: NSRect) {
    let p = LilyPalette.forAppearance(effectiveAppearance)
    let on = state == .on
    var color = on ? p.accent : p.switchOff
    if isHighlighted { color = color.blended(withFraction: 0.12, of: p.text) ?? color }
    color.setFill()
    NSBezierPath(roundedRect: bounds, xRadius: bounds.height / 2, yRadius: bounds.height / 2).fill()
    NSColor.white.setFill()
    NSBezierPath(ovalIn: NSRect(x: on ? bounds.maxX - 18 : 2, y: 2, width: 16, height: 16)).fill()
  }
}

private final class BackgroundView: NSView {
  override func draw(_ dirtyRect: NSRect) {
    LilyPalette.forAppearance(effectiveAppearance).bg.setFill()
    dirtyRect.fill()
  }
}

private final class CardView: NSView {
  override func draw(_ dirtyRect: NSRect) {
    let p = LilyPalette.forAppearance(effectiveAppearance)
    let rect = bounds.insetBy(dx: 0.5, dy: 0.5)
    let path = NSBezierPath(roundedRect: rect, xRadius: 12, yRadius: 12)
    p.card.setFill()
    path.fill()
    p.border.setStroke()
    path.lineWidth = 1
    path.stroke()
    p.divider.setStroke()
    let rowHeight = bounds.height / 3
    NSBezierPath.strokeLine(from: NSPoint(x: 14, y: rowHeight),
                            to: NSPoint(x: bounds.maxX - 14, y: rowHeight))
    NSBezierPath.strokeLine(from: NSPoint(x: 14, y: rowHeight * 2),
                            to: NSPoint(x: bounds.maxX - 14, y: rowHeight * 2))
  }
}

private final class StatusPill: NSView {
  private let dot = NSView()
  private let label = NSTextField(labelWithString: "运行中")
  var isLive: Bool = true { didSet { needsDisplay = true; updateText() } }

  override init(frame frameRect: NSRect) {
    super.init(frame: frameRect)
    wantsLayer = true
    dot.wantsLayer = true
    dot.translatesAutoresizingMaskIntoConstraints = false
    label.translatesAutoresizingMaskIntoConstraints = false
    label.font = .systemFont(ofSize: 11, weight: .medium)
    addSubview(dot)
    addSubview(label)
    NSLayoutConstraint.activate([
      dot.leadingAnchor.constraint(equalTo: leadingAnchor, constant: 8),
      dot.centerYAnchor.constraint(equalTo: centerYAnchor),
      dot.widthAnchor.constraint(equalToConstant: 6),
      dot.heightAnchor.constraint(equalToConstant: 6),
      label.leadingAnchor.constraint(equalTo: dot.trailingAnchor, constant: 5),
      label.trailingAnchor.constraint(equalTo: trailingAnchor, constant: -8),
      label.centerYAnchor.constraint(equalTo: centerYAnchor),
      heightAnchor.constraint(equalToConstant: 21)
    ])
    updateText()
  }

  @available(*, unavailable)
  required init?(coder: NSCoder) { return nil }

  private func updateText() {
    label.stringValue = isLive ? "运行中" : "已暂停"
  }

  override func draw(_ dirtyRect: NSRect) {
    let p = LilyPalette.forAppearance(effectiveAppearance)
    let rect = bounds.insetBy(dx: 0.5, dy: 0.5)
    let path = NSBezierPath(roundedRect: rect, xRadius: 10.5, yRadius: 10.5)
    p.pillBg.setFill()
    path.fill()
    dot.layer?.cornerRadius = 3
    dot.layer?.backgroundColor = (isLive ? p.live : p.subtle).cgColor
    label.textColor = p.muted
  }
}

final class SettingsWindow: NSWindow {
  private let onEnabledChange: () -> Void
  private let preview: () -> Void
  private let statusPill = StatusPill()
  private let enabledToggle = LilySwitch()
  private let autostartToggle = LilySwitch()
  private let autostartHint: NSTextField

  @available(*, unavailable)
  required init?(coder: NSCoder) { return nil }

  init(onEnabledChange: @escaping () -> Void, preview: @escaping () -> Void) {
    self.onEnabledChange = onEnabledChange
    self.preview = preview
    self.autostartHint = NSTextField(labelWithString: "登录 macOS 时在菜单栏静默运行")
    super.init(contentRect: NSRect(x: 0, y: 0, width: 424, height: 344),
               styleMask: [.titled, .closable, .miniaturizable, .fullSizeContentView],
               backing: .buffered, defer: false)
    title = "CopyGlow 设置"
    titleVisibility = .hidden
    titlebarAppearsTransparent = true
    isReleasedWhenClosed = false
    isMovableByWindowBackground = true
    center()

    let root = BackgroundView()
    contentView = root

    let titleRow = NSStackView(views: [label("CopyGlow", size: 17, weight: .bold), statusPill])
    titleRow.spacing = 8
    titleRow.alignment = .centerY
    let sample = CapsuleSample()
    sample.setAccessibilityElement(false)
    let heroText = NSStackView(views: [titleRow, sample])
    heroText.orientation = .vertical
    heroText.alignment = .leading
    heroText.spacing = 10
    let heroRow = NSStackView(views: [heroText, NSView(), previewButton()])
    heroRow.alignment = .centerY
    heroRow.translatesAutoresizingMaskIntoConstraints = false
    let hero = HeroView()
    hero.addSubview(heroRow)

    enabledToggle.setAccessibilityLabel("启用复制提示")
    enabledToggle.target = self
    enabledToggle.action = #selector(changeEnabled(_:))

    let enabledText = NSStackView(views: [
      label("启用复制提示", size: 13, weight: .medium),
      label("在鼠标旁显示「已复制 ✓」", size: 11, color: LilyPalette.dynamic(\.muted))
    ])
    enabledText.orientation = .vertical
    enabledText.alignment = .leading
    enabledText.spacing = 2
    let enabledRow = NSStackView(views: [enabledText, NSView(), enabledToggle])
    enabledRow.alignment = .centerY

    autostartToggle.setAccessibilityLabel("开机自动启动")
    autostartToggle.target = self
    autostartToggle.action = #selector(changeAutostart(_:))
    autostartHint.font = .systemFont(ofSize: 11, weight: .regular)
    autostartHint.textColor = LilyPalette.dynamic(\.muted)

    let autostartText = NSStackView(views: [
      label("开机自动启动", size: 13, weight: .medium),
      autostartHint
    ])
    autostartText.orientation = .vertical
    autostartText.alignment = .leading
    autostartText.spacing = 2
    let autostartRow = NSStackView(views: [autostartText, NSView(), autostartToggle])
    autostartRow.alignment = .centerY

    let themeText = NSStackView(views: [
      label("外观主题", size: 13, weight: .medium),
      label("设置面板与提示配色", size: 11, color: LilyPalette.dynamic(\.muted))
    ])
    themeText.orientation = .vertical
    themeText.alignment = .leading
    themeText.spacing = 2

    let theme = NSSegmentedControl(labels: ["自动", "浅色", "深色"], trackingMode: .selectOne,
                                   target: self, action: #selector(changeTheme(_:)))
    theme.selectedSegment = Preferences.theme.rawValue
    theme.setAccessibilityLabel("外观主题")
    let themeRow = NSStackView(views: [themeText, NSView(), theme])
    themeRow.alignment = .centerY

    let card = CardView()
    for row in [enabledRow, autostartRow, themeRow] {
      row.translatesAutoresizingMaskIntoConstraints = false
      card.addSubview(row)
      NSLayoutConstraint.activate([
        row.leadingAnchor.constraint(equalTo: card.leadingAnchor, constant: 14),
        row.trailingAnchor.constraint(equalTo: card.trailingAnchor, constant: -14)
      ])
    }

    let privacy = NSStackView(views: [
      symbol("lock", size: 10, color: LilyPalette.dynamic(\.muted)),
      label("仅监听剪贴板变化，不读取或保存内容。", size: 11, color: LilyPalette.dynamic(\.muted))
    ])
    privacy.spacing = 5
    privacy.alignment = .centerY

    for view in [hero, card, privacy] {
      view.translatesAutoresizingMaskIntoConstraints = false
      root.addSubview(view)
    }

    NSLayoutConstraint.activate([
      hero.topAnchor.constraint(equalTo: root.topAnchor, constant: 34),
      hero.leadingAnchor.constraint(equalTo: root.leadingAnchor, constant: 20),
      hero.trailingAnchor.constraint(equalTo: root.trailingAnchor, constant: -20),
      hero.heightAnchor.constraint(equalToConstant: 84),
      heroRow.leadingAnchor.constraint(equalTo: hero.leadingAnchor, constant: 16),
      heroRow.trailingAnchor.constraint(equalTo: hero.trailingAnchor, constant: -16),
      heroRow.centerYAnchor.constraint(equalTo: hero.centerYAnchor),

      card.topAnchor.constraint(equalTo: hero.bottomAnchor, constant: 12),
      card.leadingAnchor.constraint(equalTo: root.leadingAnchor, constant: 20),
      card.trailingAnchor.constraint(equalTo: root.trailingAnchor, constant: -20),
      card.heightAnchor.constraint(equalToConstant: 174),
      enabledRow.centerYAnchor.constraint(equalTo: card.centerYAnchor, constant: -58),
      autostartRow.centerYAnchor.constraint(equalTo: card.centerYAnchor),
      themeRow.centerYAnchor.constraint(equalTo: card.centerYAnchor, constant: 58),

      privacy.topAnchor.constraint(equalTo: card.bottomAnchor, constant: 12),
      privacy.leadingAnchor.constraint(equalTo: card.leadingAnchor, constant: 2)
    ])

    syncState()
  }

  func syncState() {
    enabledToggle.state = Preferences.enabled ? .on : .off
    statusPill.isLive = Preferences.enabled
    refreshAutostart()
  }

  private func refreshAutostart() {
    autostartToggle.state = LaunchAtLogin.isEnabled ? .on : .off
    autostartHint.stringValue = LaunchAtLogin.requiresApproval
      ? "请在系统设置 → 登录项中允许"
      : "登录 macOS 时在菜单栏静默运行"
  }

  private func label(_ text: String, size: CGFloat, weight: NSFont.Weight = .regular,
                     color: NSColor = LilyPalette.dynamic(\.text)) -> NSTextField {
    let field = NSTextField(labelWithString: text)
    field.font = .systemFont(ofSize: size, weight: weight)
    field.textColor = color
    return field
  }

  private func symbol(_ name: String, size: CGFloat, color: NSColor) -> NSImageView {
    let view = NSImageView()
    view.image = NSImage(systemSymbolName: name, accessibilityDescription: nil)
    view.symbolConfiguration = NSImage.SymbolConfiguration(pointSize: size, weight: .medium)
    view.contentTintColor = color
    return view
  }

  private func previewButton() -> NSButton {
    let button = NSButton(title: "预览提示", target: self, action: #selector(showPreview))
    button.bezelStyle = .rounded
    button.keyEquivalent = "\r"
    button.keyEquivalentModifierMask = .command
    button.toolTip = "预览提示 (⌘↩)"
    return button
  }

  @objc private func showPreview() {
    preview()
  }

  @objc private func changeEnabled(_ sender: NSButton) {
    Preferences.enabled = sender.state == .on
    statusPill.isLive = Preferences.enabled
    onEnabledChange()
  }

  @objc private func changeAutostart(_ sender: NSButton) {
    let desired = sender.state == .on
    do {
      try LaunchAtLogin.setEnabled(desired)
      if desired && LaunchAtLogin.requiresApproval {
        SMAppService.openSystemSettingsLoginItems()
      }
      refreshAutostart()
    } catch {
      sender.state = LaunchAtLogin.isEnabled ? .on : .off
      autostartHint.stringValue = "无法更新登录项，请先移至「应用程序」"
    }
  }

  @objc private func changeTheme(_ sender: NSSegmentedControl) {
    Preferences.theme = Preferences.Theme(rawValue: sender.selectedSegment) ?? .system
  }
}
