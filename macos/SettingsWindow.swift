import AppKit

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

private final class SettingsCard: NSView {
  override func draw(_ dirtyRect: NSRect) {
    let rect = bounds.insetBy(dx: 0.5, dy: 0.5)
    let path = NSBezierPath(roundedRect: rect, xRadius: 12, yRadius: 12)
    NSColor.controlBackgroundColor.setFill()
    path.fill()
    NSColor.controlAccentColor.withAlphaComponent(0.035).setFill()
    path.fill()
    NSColor.separatorColor.setStroke()
    path.stroke()
    NSBezierPath.strokeLine(from: NSPoint(x: 18, y: bounds.midY),
                            to: NSPoint(x: bounds.maxX - 18, y: bounds.midY))
  }
}

final class SettingsWindow: NSWindow {
  private let onEnabledChange: () -> Void
  private let preview: () -> Void

  @available(*, unavailable)
  required init?(coder: NSCoder) { return nil }

  init(onEnabledChange: @escaping () -> Void, preview: @escaping () -> Void) {
    self.onEnabledChange = onEnabledChange
    self.preview = preview
    super.init(contentRect: NSRect(x: 0, y: 0, width: 440, height: 290),
               styleMask: [.titled, .closable, .miniaturizable, .fullSizeContentView],
               backing: .buffered, defer: false)
    title = "CopyGlow 设置"
    titleVisibility = .hidden
    titlebarAppearsTransparent = true
    isReleasedWhenClosed = false
    isMovableByWindowBackground = true
    center()

    let header = NSStackView(views: [
      symbol("checkmark.square.fill", size: 24, color: .controlAccentColor),
      label("CopyGlow", size: 21, weight: .semibold), NSView(), previewButton()
    ])
    header.spacing = 9

    let toggle = NSSwitch()
    toggle.state = Preferences.enabled ? .on : .off
    toggle.setAccessibilityLabel("复制提示")
    toggle.target = self
    toggle.action = #selector(changeEnabled(_:))
    let description = NSStackView(views: [
      label("复制提示", size: 14, weight: .medium),
      label("复制时在鼠标下方短暂显示对勾", size: 12, color: .secondaryLabelColor)
    ])
    description.orientation = .vertical
    description.alignment = .leading
    description.spacing = 4
    let enabledRow = NSStackView(views: [description, NSView(), toggle])

    let theme = NSSegmentedControl(labels: ["跟随系统", "浅色", "深色"], trackingMode: .selectOne,
                                   target: self, action: #selector(changeTheme(_:)))
    theme.selectedSegment = Preferences.theme.rawValue
    theme.setAccessibilityLabel("外观")
    let themeRow = NSStackView(views: [label("外观", size: 14, weight: .medium), NSView(), theme])
    let card = SettingsCard()
    let privacy = NSStackView(views: [
      symbol("lock", size: 11, color: .secondaryLabelColor),
      label("仅检测剪贴板变化，不读取或保存内容。", size: 12, color: .secondaryLabelColor)
    ])
    privacy.spacing = 5

    for row in [header, enabledRow, themeRow] {
      row.distribution = .fill
      row.alignment = .centerY
    }
    guard let content = contentView else { return }
    for view in [header, card, privacy] {
      view.translatesAutoresizingMaskIntoConstraints = false
      content.addSubview(view)
    }
    for row in [enabledRow, themeRow] {
      row.translatesAutoresizingMaskIntoConstraints = false
      card.addSubview(row)
      NSLayoutConstraint.activate([
        row.leadingAnchor.constraint(equalTo: card.leadingAnchor, constant: 18),
        row.trailingAnchor.constraint(equalTo: card.trailingAnchor, constant: -18)
      ])
    }
    NSLayoutConstraint.activate([
      card.leadingAnchor.constraint(equalTo: content.leadingAnchor, constant: 24),
      card.trailingAnchor.constraint(equalTo: content.trailingAnchor, constant: -24),
      card.centerYAnchor.constraint(equalTo: content.centerYAnchor, constant: 22),
      card.heightAnchor.constraint(equalToConstant: 144),
      enabledRow.centerYAnchor.constraint(equalTo: card.centerYAnchor, constant: -36),
      themeRow.centerYAnchor.constraint(equalTo: card.centerYAnchor, constant: 36),
      header.leadingAnchor.constraint(equalTo: card.leadingAnchor),
      header.trailingAnchor.constraint(equalTo: card.trailingAnchor),
      header.centerYAnchor.constraint(equalTo: card.topAnchor, constant: -34),
      privacy.leadingAnchor.constraint(equalTo: card.leadingAnchor, constant: 2),
      privacy.topAnchor.constraint(equalTo: card.bottomAnchor, constant: 14)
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
    button.toolTip = "预览提示 (⌘↩)"
    return button
  }

  @objc private func showPreview() {
    preview()
  }

  @objc private func changeEnabled(_ sender: NSSwitch) {
    Preferences.enabled = sender.state == .on
    onEnabledChange()
  }

  @objc private func changeTheme(_ sender: NSSegmentedControl) {
    Preferences.theme = Preferences.Theme(rawValue: sender.selectedSegment) ?? .system
  }
}
