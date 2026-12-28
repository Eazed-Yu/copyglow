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

private struct LinearPalette {
  let bg: NSColor
  let card: NSColor
  let border: NSColor
  let divider: NSColor
  let muted: NSColor
  let subtle: NSColor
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
        bg: hex(0x0e0f12), card: hex(0x15161b), border: hex(0x24262e),
        divider: hex(0x1e2028), muted: hex(0x8a8f98), subtle: hex(0x5c616b),
        live: hex(0x34d399), pillBg: hex(0x161922)
      )
    } else {
      return LinearPalette(
        bg: hex(0xf6f8fb), card: hex(0xffffff), border: hex(0xe3e8ef),
        divider: hex(0xedf1f6), muted: hex(0x64748b), subtle: hex(0x94a3b8),
        live: hex(0x10b981), pillBg: hex(0xedf2f7)
      )
    }
  }
}

private final class LinearBackgroundView: NSView {
  override func draw(_ dirtyRect: NSRect) {
    LinearPalette.forAppearance(effectiveAppearance).bg.setFill()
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
    let rowHeight = bounds.height / 3
    NSBezierPath.strokeLine(from: NSPoint(x: 1, y: rowHeight),
                            to: NSPoint(x: bounds.maxX - 1, y: rowHeight))
    NSBezierPath.strokeLine(from: NSPoint(x: 1, y: rowHeight * 2),
                            to: NSPoint(x: bounds.maxX - 1, y: rowHeight * 2))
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

final class SettingsWindow: NSWindow {
  private let onEnabledChange: () -> Void
  private let preview: () -> Void
  private let statusPill = LinearStatusPill()
  private let enabledToggle = NSSwitch()
  private let autostartToggle = NSSwitch()
  private let autostartHint: NSTextField

  @available(*, unavailable)
  required init?(coder: NSCoder) { return nil }

  init(onEnabledChange: @escaping () -> Void, preview: @escaping () -> Void) {
    self.onEnabledChange = onEnabledChange
    self.preview = preview
    self.autostartHint = NSTextField(labelWithString: "登录 macOS 时在菜单栏静默运行")
    super.init(contentRect: NSRect(x: 0, y: 0, width: 424, height: 294),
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

    let header = NSStackView(views: [
      label("CopyGlow", size: 16, weight: .bold),
      statusPill,
      NSView(),
      previewButton()
    ])
    header.spacing = 8
    header.alignment = .centerY

    enabledToggle.setAccessibilityLabel("启用复制提示")
    enabledToggle.target = self
    enabledToggle.action = #selector(changeEnabled(_:))

    let enabledText = NSStackView(views: [
      label("启用复制提示", size: 13, weight: .medium),
      label("在鼠标旁显示「已复制 ✓」", size: 11, color: .secondaryLabelColor)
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
    autostartHint.textColor = .secondaryLabelColor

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
      label("设置面板与提示配色", size: 11, color: .secondaryLabelColor)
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
    for row in [enabledRow, autostartRow, themeRow] {
      row.translatesAutoresizingMaskIntoConstraints = false
      card.addSubview(row)
      NSLayoutConstraint.activate([
        row.leadingAnchor.constraint(equalTo: card.leadingAnchor, constant: 14),
        row.trailingAnchor.constraint(equalTo: card.trailingAnchor, constant: -14)
      ])
    }

    let privacy = NSStackView(views: [
      symbol("lock", size: 10, color: .secondaryLabelColor),
      label("仅监听剪贴板变化，不读取或保存内容。", size: 11, color: .secondaryLabelColor)
    ])
    privacy.spacing = 5
    privacy.alignment = .centerY

    for view in [header, card, privacy] {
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
    button.toolTip = "预览提示 (⌘↩)"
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

  @objc private func changeAutostart(_ sender: NSSwitch) {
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
