import AppKit

@MainActor
enum Preferences {
  private static let defaults = UserDefaults.standard
  private static let enabledKey = "enabled"
  private static let appearanceKey = "appearance"
  private static let animationKey = "animation"

  enum Theme: Int {
    case system, light, dark
  }

  enum AnimationStyle: Int, CaseIterable {
    case spring = 0
    case pulse = 1
    case lift = 2
    case dupe = 3

    var title: String {
      switch self {
      case .spring: return "轻弹微勾"
      case .pulse:  return "光环脉冲"
      case .lift:   return "折纸浮现"
      case .dupe:   return "双层叠影"
      }
    }

    var tag: String {
      switch self {
      case .spring: return "Spring"
      case .pulse:  return "Pulse"
      case .lift:   return "Lift"
      case .dupe:   return "Dupe"
      }
    }

    var subtitle: String {
      switch self {
      case .spring: return "弹性微缩与笔触绘制"
      case .pulse:  return "雷达光环扩散确认"
      case .lift:   return "无重力上浮与淡出"
      case .dupe:   return "双层卡片剥离叠影"
      }
    }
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

  static var animation: AnimationStyle {
    get { AnimationStyle(rawValue: defaults.integer(forKey: animationKey)) ?? .spring }
    set { defaults.set(newValue.rawValue, forKey: animationKey) }
  }

  static func applyAppearance() {
    switch theme {
    case .system: NSApp.appearance = nil
    case .light: NSApp.appearance = NSAppearance(named: .aqua)
    case .dark: NSApp.appearance = NSAppearance(named: .darkAqua) ?? NSAppearance(named: .aqua)
    }
  }
}

private struct LinearPalette {
  let dark: Bool
  let bg: NSColor
  let card: NSColor
  let cardHover: NSColor
  let cardActive: NSColor
  let border: NSColor
  let divider: NSColor
  let text: NSColor
  let muted: NSColor
  let subtle: NSColor
  let accent: NSColor
  let live: NSColor
  let pillBg: NSColor

  static func forAppearance(_ appearance: NSAppearance) -> LinearPalette {
    let dark = appearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua
    func hex(_ v: Int) -> NSColor {
      NSColor(srgbRed: CGFloat((v >> 16) & 255) / 255,
              green: CGFloat((v >> 8) & 255) / 255,
              blue: CGFloat(v & 255) / 255, alpha: 1)
    }
    if dark {
      return LinearPalette(
        dark: true, bg: hex(0x0e0f12), card: hex(0x15161b), cardHover: hex(0x1b1d24),
        cardActive: hex(0x181c26), border: hex(0x24262e), divider: hex(0x1e2028),
        text: hex(0xf3f4f6), muted: hex(0x8a8f98), subtle: hex(0x5c616b),
        accent: hex(0x38bdf8), live: hex(0x34d399), pillBg: hex(0x161922)
      )
    } else {
      return LinearPalette(
        dark: false, bg: hex(0xf6f8fb), card: hex(0xffffff), cardHover: hex(0xf8fafc),
        cardActive: hex(0xf0f7ff), border: hex(0xe3e8ef), divider: hex(0xedf1f6),
        text: hex(0x0f172a), muted: hex(0x64748b), subtle: hex(0x94a3b8),
        accent: hex(0x0284c7), live: hex(0x10b981), pillBg: hex(0xedf2f7)
      )
    }
  }
}

private final class LinearBackgroundView: NSView {
  override func draw(_ dirtyRect: NSRect) {
    let p = LinearPalette.forAppearance(effectiveAppearance)
    p.bg.setFill()
    dirtyRect.fill()
  }
}

private final class LinearCardView: NSView {
  override func draw(_ dirtyRect: NSRect) {
    let p = LinearPalette.forAppearance(effectiveAppearance)
    let rect = bounds.insetBy(dx: 0.5, dy: 0.5)
    let path = NSBezierPath(roundedRect: rect, xRadius: 10, yRadius: 10)
    p.card.setFill()
    path.fill()
    p.border.setStroke()
    path.lineWidth = 1
    path.stroke()
    p.divider.setStroke()
    NSBezierPath.strokeLine(from: NSPoint(x: 1, y: bounds.midY),
                            to: NSPoint(x: bounds.maxX - 1, y: bounds.midY))
  }
}

private final class LinearStatusPill: NSView {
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
    let p = LinearPalette.forAppearance(effectiveAppearance)
    let rect = bounds.insetBy(dx: 0.5, dy: 0.5)
    let path = NSBezierPath(roundedRect: rect, xRadius: 10.5, yRadius: 10.5)
    p.pillBg.setFill()
    path.fill()
    p.border.setStroke()
    path.lineWidth = 1
    path.stroke()
    dot.layer?.cornerRadius = 3
    dot.layer?.backgroundColor = (isLive ? p.live : p.subtle).cgColor
    label.textColor = p.muted
  }
}

private final class MotionOptionCard: NSControl {
  let style: Preferences.AnimationStyle
  private let titleField = NSTextField(labelWithString: "")
  private let tagField = NSTextField(labelWithString: "")
  private let descField = NSTextField(labelWithString: "")
  private var hovered = false
  private var trackingAreaRef: NSTrackingArea?

  var isSelectedOption: Bool = false { didSet { needsDisplay = true } }

  init(style: Preferences.AnimationStyle, target: AnyObject?, action: Selector?) {
    self.style = style
    super.init(frame: .zero)
    self.target = target
    self.action = action

    titleField.stringValue = style.title
    titleField.font = .systemFont(ofSize: 13, weight: .semibold)
    tagField.stringValue = style.tag
    tagField.font = .systemFont(ofSize: 10, weight: .semibold)
    tagField.alignment = .right
    descField.stringValue = style.subtitle
    descField.font = .systemFont(ofSize: 11, weight: .regular)

    for v in [titleField, tagField, descField] {
      v.translatesAutoresizingMaskIntoConstraints = false
      v.isSelectable = false
      addSubview(v)
    }

    NSLayoutConstraint.activate([
      heightAnchor.constraint(equalToConstant: 62),
      titleField.leadingAnchor.constraint(equalTo: leadingAnchor, constant: 12),
      titleField.topAnchor.constraint(equalTo: topAnchor, constant: 11),
      tagField.trailingAnchor.constraint(equalTo: trailingAnchor, constant: -12),
      tagField.centerYAnchor.constraint(equalTo: titleField.centerYAnchor),
      descField.leadingAnchor.constraint(equalTo: leadingAnchor, constant: 12),
      descField.trailingAnchor.constraint(equalTo: trailingAnchor, constant: -12),
      descField.bottomAnchor.constraint(equalTo: bottomAnchor, constant: -11)
    ])
  }

  @available(*, unavailable)
  required init?(coder: NSCoder) { return nil }

  override func updateTrackingAreas() {
    super.updateTrackingAreas()
    if let old = trackingAreaRef { removeTrackingArea(old) }
    let area = NSTrackingArea(rect: bounds, options: [.mouseEnteredAndExited, .activeInKeyWindow],
                              owner: self, userInfo: nil)
    addTrackingArea(area)
    trackingAreaRef = area
  }

  override func mouseEntered(with event: NSEvent) {
    hovered = true
    needsDisplay = true
  }

  override func mouseExited(with event: NSEvent) {
    hovered = false
    needsDisplay = true
  }

  override func mouseUp(with event: NSEvent) {
    let pt = convert(event.locationInWindow, from: nil)
    if bounds.contains(pt), let action = action {
      sendAction(action, to: target)
    }
  }

  override func draw(_ dirtyRect: NSRect) {
    let p = LinearPalette.forAppearance(effectiveAppearance)
    let rect = bounds.insetBy(dx: 0.5, dy: 0.5)
    let path = NSBezierPath(roundedRect: rect, xRadius: 9, yRadius: 9)
    let bg = isSelectedOption ? p.cardActive : (hovered ? p.cardHover : p.card)
    let bd = isSelectedOption ? p.accent : p.border
    bg.setFill()
    path.fill()
    bd.setStroke()
    path.lineWidth = 1
    path.stroke()

    titleField.textColor = p.text
    tagField.textColor = isSelectedOption ? p.accent : p.subtle
    descField.textColor = p.muted
  }
}

final class SettingsWindow: NSWindow {
  private let onEnabledChange: () -> Void
  private let preview: () -> Void
  private let statusPill = LinearStatusPill()
  private var motionCards: [MotionOptionCard] = []

  @available(*, unavailable)
  required init?(coder: NSCoder) { return nil }

  init(onEnabledChange: @escaping () -> Void, preview: @escaping () -> Void) {
    self.onEnabledChange = onEnabledChange
    self.preview = preview
    super.init(contentRect: NSRect(x: 0, y: 0, width: 424, height: 392),
               styleMask: [.titled, .closable, .miniaturizable, .fullSizeContentView],
               backing: .buffered, defer: false)
    title = "CopyGlow 设置"
    titleVisibility = .hidden
    titlebarAppearsTransparent = true
    isReleasedWhenClosed = false
    isMovableByWindowBackground = true
    center()

    let root = LinearBackgroundView()
    contentView = root

    // Header
    statusPill.isLive = Preferences.enabled
    let header = NSStackView(views: [
      label("CopyGlow", size: 16, weight: .bold),
      statusPill,
      NSView(),
      previewButton()
    ])
    header.spacing = 8
    header.alignment = .centerY

    // General Card
    let toggle = NSSwitch()
    toggle.state = Preferences.enabled ? .on : .off
    toggle.setAccessibilityLabel("启用复制提示")
    toggle.target = self
    toggle.action = #selector(changeEnabled(_:))

    let enabledText = NSStackView(views: [
      label("启用复制提示", size: 13, weight: .medium),
      label("复制时在光标旁显示轻量化动效", size: 11, color: .secondaryLabelColor)
    ])
    enabledText.orientation = .vertical
    enabledText.alignment = .leading
    enabledText.spacing = 2
    let enabledRow = NSStackView(views: [enabledText, NSView(), toggle])
    enabledRow.alignment = .centerY

    let themeText = NSStackView(views: [
      label("外观主题", size: 13, weight: .medium),
      label("设置面板与提示徽章配色", size: 11, color: .secondaryLabelColor)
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

    let card = LinearCardView()
    for row in [enabledRow, themeRow] {
      row.translatesAutoresizingMaskIntoConstraints = false
      card.addSubview(row)
      NSLayoutConstraint.activate([
        row.leadingAnchor.constraint(equalTo: card.leadingAnchor, constant: 14),
        row.trailingAnchor.constraint(equalTo: card.trailingAnchor, constant: -14)
      ])
    }

    // Motion Section
    let motionHeader = label("动效样式  ·  点击即时预览", size: 11, weight: .semibold,
                             color: .secondaryLabelColor)
    let cards = Preferences.AnimationStyle.allCases.map { style -> MotionOptionCard in
      let cardView = MotionOptionCard(style: style, target: self, action: #selector(selectMotion(_:)))
      cardView.isSelectedOption = (style == Preferences.animation)
      return cardView
    }
    motionCards = cards

    let topRow = NSStackView(views: [cards[0], cards[1]])
    topRow.distribution = .fillEqually
    topRow.spacing = 8
    let bottomRow = NSStackView(views: [cards[2], cards[3]])
    bottomRow.distribution = .fillEqually
    bottomRow.spacing = 8
    let motionGrid = NSStackView(views: [topRow, bottomRow])
    motionGrid.orientation = .vertical
    motionGrid.spacing = 8

    // Footer Privacy Note
    let privacy = NSStackView(views: [
      symbol("lock", size: 10, color: .secondaryLabelColor),
      label("仅监听剪贴板变化，不读取或保存内容。", size: 11, color: .secondaryLabelColor)
    ])
    privacy.spacing = 5
    privacy.alignment = .centerY

    for view in [header, card, motionHeader, motionGrid, privacy] {
      view.translatesAutoresizingMaskIntoConstraints = false
      root.addSubview(view)
    }

    NSLayoutConstraint.activate([
      header.topAnchor.constraint(equalTo: root.topAnchor, constant: 34),
      header.leadingAnchor.constraint(equalTo: root.leadingAnchor, constant: 20),
      header.trailingAnchor.constraint(equalTo: root.trailingAnchor, constant: -20),

      card.topAnchor.constraint(equalTo: header.bottomAnchor, constant: 16),
      card.leadingAnchor.constraint(equalTo: root.leadingAnchor, constant: 20),
      card.trailingAnchor.constraint(equalTo: root.trailingAnchor, constant: -20),
      card.heightAnchor.constraint(equalToConstant: 116),
      enabledRow.centerYAnchor.constraint(equalTo: card.centerYAnchor, constant: -29),
      themeRow.centerYAnchor.constraint(equalTo: card.centerYAnchor, constant: 29),

      motionHeader.topAnchor.constraint(equalTo: card.bottomAnchor, constant: 16),
      motionHeader.leadingAnchor.constraint(equalTo: card.leadingAnchor, constant: 2),

      motionGrid.topAnchor.constraint(equalTo: motionHeader.bottomAnchor, constant: 8),
      motionGrid.leadingAnchor.constraint(equalTo: card.leadingAnchor),
      motionGrid.trailingAnchor.constraint(equalTo: card.trailingAnchor),

      privacy.topAnchor.constraint(equalTo: motionGrid.bottomAnchor, constant: 14),
      privacy.leadingAnchor.constraint(equalTo: card.leadingAnchor, constant: 2)
    ])
  }

  private func label(_ text: String, size: CGFloat, weight: NSFont.Weight = .regular,
                     color: NSColor = .labelColor) -> NSTextField {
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
    button.toolTip = "预览当前动效 (⌘↩)"
    return button
  }

  @objc private func showPreview() {
    preview()
  }

  @objc private func changeEnabled(_ sender: NSSwitch) {
    Preferences.enabled = sender.state == .on
    statusPill.isLive = Preferences.enabled
    onEnabledChange()
  }

  @objc private func changeTheme(_ sender: NSSegmentedControl) {
    Preferences.theme = Preferences.Theme(rawValue: sender.selectedSegment) ?? .system
  }

  @objc private func selectMotion(_ sender: MotionOptionCard) {
    Preferences.animation = sender.style
    for card in motionCards {
      card.isSelectedOption = (card.style == sender.style)
    }
    preview()
  }
}
