// PagePilot cho macOS — giao diện SwiftUI bọc lõi Rust `pagepilot` (đóng gói trong Resources).
import AppKit
import SwiftUI

@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate {
    func applicationDidFinishLaunching(_ notification: Notification) {
        SettingsStore.shared.writeConfig()
        Runner.shared.refresh()
        if SettingsStore.shared.s.autoStartDaemon { Runner.shared.start() }
    }

    func applicationWillTerminate(_ notification: Notification) { Runner.shared.stopAll() }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { false }
}

@main
struct PagePilotApp: App {
    @NSApplicationDelegateAdaptor(AppDelegate.self) var delegate
    @StateObject private var runner = Runner.shared
    @StateObject private var store = SettingsStore.shared

    var body: some Scene {
        Window("PagePilot", id: "main") {
            RootView()
                .environmentObject(runner)
                .environmentObject(store)
                .tint(Theme.brand)
                .frame(minWidth: 980, minHeight: 660)
        }
        .windowToolbarStyle(.unified)

        MenuBarExtra {
            MenuContent().environmentObject(runner).environmentObject(store)
        } label: {
            Image(systemName: runner.running ? "paperplane.fill" : "paperplane")
                .accessibilityLabel(runner.running ? "PagePilot đang chạy" : "PagePilot đã dừng")
        }
    }
}

struct MenuContent: View {
    @EnvironmentObject var runner: Runner
    @EnvironmentObject var store: SettingsStore
    @Environment(\.openWindow) private var openWindow

    var body: some View {
        Text(runner.running ? "Đang chạy" : "Đã dừng")
        if runner.running, let next = Schedule.next(store.s.postTimes) {
            Text("Lượt tới: \(next.formatted(date: .omitted, time: .shortened))")
        }
        Button(runner.running ? "Dừng" : "Bắt đầu chạy") { runner.running ? runner.stop() : runner.start() }
            .disabled(!runner.running && !(store.s.hasClaude && store.s.hasTelegram))
        Divider()
        Button("Mở PagePilot") {
            openWindow(id: "main")
            NSApp.activate(ignoringOtherApps: true)
        }
        Button("Thoát PagePilot") { NSApp.terminate(nil) }
            .keyboardShortcut("q")
    }
}
