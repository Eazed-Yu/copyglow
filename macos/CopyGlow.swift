import AppKit
import Darwin

private let showSettingsNotification = Notification.Name("com.eazedyu.copyglow.showSettings")

@main
@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate {
  private let indicator = CopyIndicator()
  private var statusItem: NSStatusItem?
  private var watcher: Timer?
  private var lastChange = 0
  private lazy var settings = SettingsWindow(
    onEnabledChange: { [weak self] in self?.updateMonitoring() },
    preview: { [weak self] in self?.indicator.show() }
  )

  func applicationDidFinishLaunching(_ notification: Notification) {
    Preferences.applyAppearance()
    let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.squareLength)
    item.button?.image = NSImage(systemSymbolName: "checkmark.square", accessibilityDescription: "CopyGlow")
    item.button?.toolTip = "CopyGlow"
    let menu = NSMenu()
    menu.addItem(withTitle: "设置…", action: #selector(showSettings(_:)), keyEquivalent: ",").target = self
    menu.addItem(.separator())
    menu.addItem(withTitle: "退出 CopyGlow", action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q").target = NSApp
    item.menu = menu
    statusItem = item

    DistributedNotificationCenter.default().addObserver(
      self, selector: #selector(showSettings(_:)), name: showSettingsNotification, object: nil
    )
    updateMonitoring()
    showSettings(nil)
  }

  func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows flag: Bool) -> Bool {
    showSettings(nil)
    return true
  }

  @objc private func showSettings(_ sender: Any?) {
    NSApp.activate(ignoringOtherApps: true)
    settings.makeKeyAndOrderFront(nil)
  }

  private func updateMonitoring() {
    watcher?.invalidate()
    watcher = nil
    guard Preferences.enabled else {
      indicator.dismiss()
      return
    }

    // Resuming starts from the current count, so copies made while paused stay silent.
    lastChange = NSPasteboard.general.changeCount
    let timer = Timer(timeInterval: 0.08, target: self, selector: #selector(checkForCopy(_:)),
                      userInfo: nil, repeats: true)
    timer.tolerance = 0.01
    RunLoop.main.add(timer, forMode: .common)
    watcher = timer
  }

  @objc private func checkForCopy(_ timer: Timer) {
    let current = NSPasteboard.general.changeCount
    guard current != lastChange else { return }
    lastChange = current
    indicator.show()
  }

  static func main() {
    // Launch Services handles normal reopens. Also serialize direct launches of the executable.
    let lockURL = FileManager.default.temporaryDirectory.appendingPathComponent("com.eazedyu.copyglow.lock")
    let instanceLock = open(lockURL.path, O_CREAT | O_RDWR | O_EXLOCK | O_NONBLOCK | O_NOFOLLOW, 0o600)
    if instanceLock == -1 {
      guard errno == EWOULDBLOCK else {
        perror("CopyGlow")
        exit(EXIT_FAILURE)
      }
      DistributedNotificationCenter.default().postNotificationName(
        showSettingsNotification, object: nil, userInfo: nil, deliverImmediately: true
      )
      exit(EXIT_SUCCESS)
    }

    let app = NSApplication.shared
    let delegate = AppDelegate()
    app.delegate = delegate
    withExtendedLifetime(delegate) { app.run() }
    close(instanceLock)
  }
}
