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
  private static let positionKey = "position"
  private static let styleKey = "style"
  private static let contentKey = "content"
  private static let sizeKey = "size"
  private static let opacityKey = "opacity"
  private static let appearanceKey = "appearance"

  static let sizeRange = 75...200
  static let opacityRange = 50...100
  private static let step = 5

  enum Theme: Int {
    case system, light, dark
  }

  static var enabled: Bool {
    get { defaults.object(forKey: enabledKey) as? Bool ?? true }
    set { defaults.set(newValue, forKey: enabledKey) }
  }

  static var position: IndicatorPosition {
    get { IndicatorPosition(rawValue: defaults.integer(forKey: positionKey)) ?? .right }
    set { defaults.set(newValue.rawValue, forKey: positionKey) }
  }

  static var style: IndicatorStyle {
    get { IndicatorStyle(rawValue: defaults.integer(forKey: styleKey)) ?? .flat }
    set { defaults.set(newValue.rawValue, forKey: styleKey) }
  }

  /// Older settings predate the content option: derive it once from the style (flat had text,
  /// glossy was check-only) and store it so content and style stay independent.
  static var content: IndicatorContent {
    get {
      if let raw = defaults.object(forKey: contentKey) as? Int,
         let value = IndicatorContent(rawValue: raw) {
        return value
      }
      let derived: IndicatorContent = style == .flat ? .textAndCheck : .checkOnly
      defaults.set(derived.rawValue, forKey: contentKey)
      return derived
    }
    set { defaults.set(newValue.rawValue, forKey: contentKey) }
  }

  static var size: Int {
    get { stepped(defaults.object(forKey: sizeKey) as? Int ?? 100, in: sizeRange) }
    set { defaults.set(stepped(newValue, in: sizeRange), forKey: sizeKey) }
  }

  static var opacity: Int {
    get { stepped(defaults.object(forKey: opacityKey) as? Int ?? 90, in: opacityRange) }
    set { defaults.set(stepped(newValue, in: opacityRange), forKey: opacityKey) }
  }

  private static func stepped(_ value: Int, in range: ClosedRange<Int>) -> Int {
    let clamped = min(max(value, range.lowerBound), range.upperBound)
    let offset = clamped - range.lowerBound
    return range.lowerBound + Int((Double(offset) / Double(step)).rounded()) * step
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

// Monochrome surfaces with hairline borders. Green only ever means "live" or "copied".
private struct Palette {
  let bg, card, border, divider, edge, text, muted, subtle, live: NSColor
  let accent, accentHover, onAccent, switchOff, switchHover, knobOff: NSColor

  static func forAppearance(_ appearance: NSAppearance) -> Palette {
    let dark = appearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua
    func pick(_ light: Int, _ night: Int) -> NSColor { .hex(dark ? night : light) }
    return Palette(
      bg: pick(0xfafafa, 0x000000),
      card: pick(0xffffff, 0x0a0a0a),
      border: pick(0xeaeaea, 0x333333),
      divider: pick(0xeaeaea, 0x242424),
      edge: pick(0xd4d4d4, 0x444444),
      text: pick(0x171717, 0xededed),
      muted: pick(0x666666, 0xa1a1a1),
      subtle: pick(0xa1a1a1, 0x666666),
      live: pick(0x008a4e, 0x00dc82),
      accent: pick(0x171717, 0xffffff),
      accentHover: pick(0x383838, 0xcccccc),
      onAccent: pick(0xffffff, 0x000000),
      switchOff: pick(0xc9c9c9, 0x333333),
      switchHover: pick(0xb3b3b3, 0x444444),
      knobOff: pick(0xffffff, 0xa1a1a1)
    )
  }

  static func dynamic(_ key: KeyPath<Palette, NSColor>) -> NSColor {
    NSColor(name: nil) { forAppearance($0)[keyPath: key] }
  }
}

/// A still of the feedback capsule, in the selected style, content, size and opacity.
private final class CapsuleSample: NSView {
  override var isFlipped: Bool { true }
  // Fixed to the largest (200%) text sample so the hero does not jump while dragging size.
  override var intrinsicContentSize: NSSize { NSSize(width: 154, height: 68) }

  override func draw(_ dirtyRect: NSRect) {
    let dark = effectiveAppearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua
    let size = CGFloat(Preferences.size) / 100
    // Trim the 9 pt left margin to line up with the title and center vertically at any size.
    if let context = NSGraphicsContext.current?.cgContext {
      context.translateBy(x: -9 * size, y: bounds.midY - 22 * size)
    }
    CapsulePainter(dark: dark, style: Preferences.style, content: Preferences.content,
                   size: size, backingScale: window?.backingScaleFactor ?? 1).draw()
  }
}

/// NSSwitch always follows the system accent, so draw the switch to keep it monochrome.
private final class FlatSwitch: NSButton {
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
    let p = Palette.forAppearance(effectiveAppearance)
    let on = state == .on
    let color = on ? (isHighlighted ? p.accentHover : p.accent) : (isHighlighted ? p.switchHover : p.switchOff)
    color.setFill()
    NSBezierPath(roundedRect: bounds, xRadius: bounds.height / 2, yRadius: bounds.height / 2).fill()
    (on ? p.onAccent : p.knobOff).setFill()
    NSBezierPath(ovalIn: NSRect(x: on ? bounds.maxX - 18 : 2, y: 2, width: 16, height: 16)).fill()
  }
}

/// Solid, inverted call to action.
private final class PrimaryButton: NSButton {
  private var caption: NSAttributedString {
    NSAttributedString(string: title, attributes: [
      .font: NSFont.systemFont(ofSize: 12, weight: .medium),
      .foregroundColor: Palette.forAppearance(effectiveAppearance).onAccent
    ])
  }

  override var intrinsicContentSize: NSSize { NSSize(width: ceil(caption.size().width) + 26, height: 30) }
  override var focusRingMaskBounds: NSRect { bounds }

  override func drawFocusRingMask() {
    NSBezierPath(roundedRect: bounds, xRadius: 6, yRadius: 6).fill()
  }

  override func draw(_ dirtyRect: NSRect) {
    let p = Palette.forAppearance(effectiveAppearance)
    (isHighlighted ? p.accentHover : p.accent).setFill()
    NSBezierPath(roundedRect: bounds, xRadius: 6, yRadius: 6).fill()
    let text = caption
    let size = text.size()
    text.draw(at: NSPoint(x: bounds.midX - size.width / 2, y: bounds.midY - size.height / 2))
  }
}

private final class BackgroundView: NSView {
  override func draw(_ dirtyRect: NSRect) {
    Palette.forAppearance(effectiveAppearance).bg.setFill()
    dirtyRect.fill()
  }
}

private final class CardView: NSView {
  static let rowHeight: CGFloat = 58

  override func draw(_ dirtyRect: NSRect) {
    let p = Palette.forAppearance(effectiveAppearance)
    let rect = bounds.insetBy(dx: 0.5, dy: 0.5)
    let path = NSBezierPath(roundedRect: rect, xRadius: 8, yRadius: 8)
    p.card.setFill()
    path.fill()
    p.border.setStroke()
    path.lineWidth = 1
    path.stroke()
    p.divider.setStroke()
    for index in subviews.indices.dropFirst() {
      let y = CGFloat(index) * Self.rowHeight
      NSBezierPath.strokeLine(from: NSPoint(x: 14, y: y), to: NSPoint(x: bounds.maxX - 14, y: y))
    }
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
    let p = Palette.forAppearance(effectiveAppearance)
    let rect = bounds.insetBy(dx: 0.5, dy: 0.5)
    let path = NSBezierPath(roundedRect: rect, xRadius: 10.5, yRadius: 10.5)
    p.card.setFill()
    path.fill()
    p.border.setStroke()
    path.stroke()
    dot.layer?.cornerRadius = 3
    dot.layer?.backgroundColor = (isLive ? p.live : p.subtle).cgColor
    label.textColor = p.muted
  }
}

final class SettingsWindow: NSWindow {
  private let onEnabledChange: () -> Void
  private let preview: () -> Void
  private let statusPill = StatusPill()
  private let enabledToggle = FlatSwitch()
  private let positionControl = NSSegmentedControl(labels: ["右侧", "左侧", "上方", "下方"],
                                                   trackingMode: .selectOne, target: nil, action: nil)
  private let styleControl = NSSegmentedControl(labels: ["简约", "拟物"],
                                                trackingMode: .selectOne, target: nil, action: nil)
  private let contentControl = NSSegmentedControl(labels: ["文字和对勾", "仅对勾"],
                                                  trackingMode: .selectOne, target: nil, action: nil)
  private let sizeSlider = NSSlider(value: 100, minValue: 75, maxValue: 200, target: nil, action: nil)
  private let sizeValue = NSTextField(labelWithString: "100%")
  private let opacitySlider = NSSlider(value: 90, minValue: 50, maxValue: 100, target: nil, action: nil)
  private let opacityValue = NSTextField(labelWithString: "90%")
  private let sample = CapsuleSample()
  private let autostartToggle = FlatSwitch()
  private let autostartHint: NSTextField

  @available(*, unavailable)
  required init?(coder: NSCoder) { return nil }

  init(onEnabledChange: @escaping () -> Void, preview: @escaping () -> Void) {
    self.onEnabledChange = onEnabledChange
    self.preview = preview
    self.autostartHint = NSTextField(labelWithString: "登录 macOS 时在菜单栏静默运行")
    super.init(contentRect: NSRect(x: 0, y: 0, width: 424, height: 650),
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

    let titleRow = NSStackView(views: [label("CopyGlow", size: 17, weight: .semibold), statusPill])
    titleRow.spacing = 8
    titleRow.alignment = .centerY
    sample.setAccessibilityElement(false)
    sample.wantsLayer = true
    let heroText = NSStackView(views: [titleRow, sample])
    heroText.orientation = .vertical
    heroText.alignment = .leading
    heroText.spacing = 5
    let heroRow = NSStackView(views: [heroText, NSView(), previewButton()])
    heroRow.alignment = .centerY
    heroRow.translatesAutoresizingMaskIntoConstraints = false
    let hero = NSView()
    hero.addSubview(heroRow)

    enabledToggle.setAccessibilityLabel("启用复制提示")
    enabledToggle.target = self
    enabledToggle.action = #selector(changeEnabled(_:))

    let enabledText = NSStackView(views: [
      label("启用复制提示", size: 13, weight: .medium),
      label("在鼠标旁显示复制提示", size: 11, color: Palette.dynamic(\.muted))
    ])
    enabledText.orientation = .vertical
    enabledText.alignment = .leading
    enabledText.spacing = 2
    let enabledRow = NSStackView(views: [enabledText, NSView(), enabledToggle])
    enabledRow.alignment = .centerY

    positionControl.setAccessibilityLabel("提示位置")
    positionControl.target = self
    positionControl.action = #selector(changePosition(_:))
    let positionText = NSStackView(views: [
      label("提示位置", size: 13, weight: .medium),
      label("相对于鼠标指针", size: 11, color: Palette.dynamic(\.muted))
    ])
    positionText.orientation = .vertical
    positionText.alignment = .leading
    positionText.spacing = 2
    let positionRow = NSStackView(views: [positionText, NSView(), positionControl])
    positionRow.alignment = .centerY

    styleControl.setAccessibilityLabel("提示样式")
    styleControl.target = self
    styleControl.action = #selector(changeStyle(_:))
    let styleText = NSStackView(views: [
      label("提示样式", size: 13, weight: .medium),
      label("简约黑白边框或拟物绿色玻璃", size: 11, color: Palette.dynamic(\.muted))
    ])
    styleText.orientation = .vertical
    styleText.alignment = .leading
    styleText.spacing = 2
    let styleRow = NSStackView(views: [styleText, NSView(), styleControl])
    styleRow.alignment = .centerY

    contentControl.setAccessibilityLabel("提示内容")
    contentControl.target = self
    contentControl.action = #selector(changeContent(_:))
    let contentText = NSStackView(views: [
      label("提示内容", size: 13, weight: .medium),
      label("是否显示「已复制」", size: 11, color: Palette.dynamic(\.muted))
    ])
    contentText.orientation = .vertical
    contentText.alignment = .leading
    contentText.spacing = 2
    let contentRow = NSStackView(views: [contentText, NSView(), contentControl])
    contentRow.alignment = .centerY

    let sizeRow = sliderRow(title: "提示大小", hint: "相对默认尺寸，每次 5%",
                            slider: sizeSlider, value: sizeValue,
                            action: #selector(changeSize(_:)))
    let opacityRow = sliderRow(title: "不透明度", hint: "提示整体不透明度，每次 5%",
                               slider: opacitySlider, value: opacityValue,
                               action: #selector(changeOpacity(_:)))

    autostartToggle.setAccessibilityLabel("开机自动启动")
    autostartToggle.target = self
    autostartToggle.action = #selector(changeAutostart(_:))
    autostartHint.font = .systemFont(ofSize: 11, weight: .regular)
    autostartHint.textColor = Palette.dynamic(\.muted)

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
      label("设置面板与提示配色", size: 11, color: Palette.dynamic(\.muted))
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
    let rows = [enabledRow, autostartRow, themeRow, positionRow, styleRow, contentRow, sizeRow, opacityRow]
    for (index, row) in rows.enumerated() {
      row.translatesAutoresizingMaskIntoConstraints = false
      card.addSubview(row)
      NSLayoutConstraint.activate([
        row.leadingAnchor.constraint(equalTo: card.leadingAnchor, constant: 14),
        row.trailingAnchor.constraint(equalTo: card.trailingAnchor, constant: -14),
        row.centerYAnchor.constraint(equalTo: card.topAnchor, constant: (CGFloat(index) + 0.5) * CardView.rowHeight)
      ])
    }

    let privacy = NSStackView(views: [
      symbol("lock", size: 10, color: Palette.dynamic(\.muted)),
      label("仅监听剪贴板变化，不读取或保存内容。", size: 11, color: Palette.dynamic(\.muted))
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
      hero.heightAnchor.constraint(equalToConstant: 100),
      heroRow.leadingAnchor.constraint(equalTo: hero.leadingAnchor),
      heroRow.trailingAnchor.constraint(equalTo: hero.trailingAnchor),
      heroRow.centerYAnchor.constraint(equalTo: hero.centerYAnchor),

      card.topAnchor.constraint(equalTo: hero.bottomAnchor, constant: 12),
      card.leadingAnchor.constraint(equalTo: root.leadingAnchor, constant: 20),
      card.trailingAnchor.constraint(equalTo: root.trailingAnchor, constant: -20),
      card.heightAnchor.constraint(equalToConstant: CGFloat(rows.count) * CardView.rowHeight),

      privacy.topAnchor.constraint(equalTo: card.bottomAnchor, constant: 12),
      privacy.leadingAnchor.constraint(equalTo: card.leadingAnchor)
    ])

    syncState()
  }

  func syncState() {
    enabledToggle.state = Preferences.enabled ? .on : .off
    positionControl.selectedSegment = Preferences.position.rawValue
    styleControl.selectedSegment = Preferences.style.rawValue
    contentControl.selectedSegment = Preferences.content.rawValue
    sizeSlider.doubleValue = Double(Preferences.size)
    sizeValue.stringValue = "\(Preferences.size)%"
    opacitySlider.doubleValue = Double(Preferences.opacity)
    opacityValue.stringValue = "\(Preferences.opacity)%"
    sample.alphaValue = CGFloat(Preferences.opacity) / 100
    statusPill.isLive = Preferences.enabled
    refreshAutostart()
    sample.needsDisplay = true
  }

  private func sliderRow(title: String, hint: String, slider: NSSlider, value: NSTextField,
                         action: Selector) -> NSStackView {
    slider.target = self
    slider.action = action
    slider.isContinuous = true
    slider.setAccessibilityLabel(title)
    slider.translatesAutoresizingMaskIntoConstraints = false
    slider.widthAnchor.constraint(equalToConstant: 120).isActive = true
    value.font = .monospacedDigitSystemFont(ofSize: 11, weight: .medium)
    value.textColor = Palette.dynamic(\.muted)
    value.alignment = .right
    value.translatesAutoresizingMaskIntoConstraints = false
    value.widthAnchor.constraint(equalToConstant: 36).isActive = true
    let control = NSStackView(views: [slider, value])
    control.spacing = 8
    control.alignment = .centerY
    let text = NSStackView(views: [
      label(title, size: 13, weight: .medium),
      label(hint, size: 11, color: Palette.dynamic(\.muted))
    ])
    text.orientation = .vertical
    text.alignment = .leading
    text.spacing = 2
    let row = NSStackView(views: [text, NSView(), control])
    row.alignment = .centerY
    return row
  }

  private func refreshAutostart() {
    autostartToggle.state = LaunchAtLogin.isEnabled ? .on : .off
    autostartHint.stringValue = LaunchAtLogin.requiresApproval
      ? "请在系统设置 → 登录项中允许"
      : "登录 macOS 时在菜单栏静默运行"
  }

  private func label(_ text: String, size: CGFloat, weight: NSFont.Weight = .regular,
                     color: NSColor = Palette.dynamic(\.text)) -> NSTextField {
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
    let button = PrimaryButton(title: "预览提示", target: self, action: #selector(showPreview))
    button.isBordered = false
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

  @objc private func changePosition(_ sender: NSSegmentedControl) {
    Preferences.position = IndicatorPosition(rawValue: sender.selectedSegment) ?? .right
    preview()
  }

  @objc private func changeStyle(_ sender: NSSegmentedControl) {
    Preferences.style = IndicatorStyle(rawValue: sender.selectedSegment) ?? .flat
    sample.needsDisplay = true
    preview()
  }

  @objc private func changeContent(_ sender: NSSegmentedControl) {
    Preferences.content = IndicatorContent(rawValue: sender.selectedSegment) ?? .textAndCheck
    sample.needsDisplay = true
    preview()
  }

  @objc private func changeSize(_ sender: NSSlider) {
    let size = Int((sender.doubleValue / 5).rounded()) * 5
    sender.doubleValue = Double(size)
    guard size != Preferences.size else { return }
    Preferences.size = size
    sizeValue.stringValue = "\(Preferences.size)%"
    sample.needsDisplay = true
    preview()
  }

  @objc private func changeOpacity(_ sender: NSSlider) {
    let opacity = Int((sender.doubleValue / 5).rounded()) * 5
    sender.doubleValue = Double(opacity)
    guard opacity != Preferences.opacity else { return }
    Preferences.opacity = opacity
    opacityValue.stringValue = "\(Preferences.opacity)%"
    sample.alphaValue = CGFloat(Preferences.opacity) / 100
    sample.needsDisplay = true
    preview()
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
