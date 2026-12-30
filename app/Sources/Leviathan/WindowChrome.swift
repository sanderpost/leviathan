import AppKit
import SwiftUI

enum WindowChrome {
    static let tabBarHeight: CGFloat = 32
    static let trafficLightInset: CGFloat = 78

    static func configure(_ window: NSWindow) {
        window.titleVisibility = .hidden
        window.titlebarAppearsTransparent = true
        window.styleMask.insert(.fullSizeContentView)
        window.titlebarSeparatorStyle = .none
        window.isMovableByWindowBackground = false
        if window.toolbar != nil { window.toolbar = nil }
    }

    static func zoomOrMinimize(_ window: NSWindow) {
        switch UserDefaults.standard.string(forKey: "AppleActionOnDoubleClick") ?? "Maximize" {
        case "Minimize": window.miniaturize(nil)
        case "None": break
        default: window.performZoom(nil)
        }
    }
}

/// Hides the title and lets the tab strip sit in the title-bar row beside the traffic lights.
struct WindowChromeConfigurator: NSViewRepresentable {
    func makeNSView(context: Context) -> NSView {
        let view = ChromeAttachView()
        view.onWindow = { window in WindowChrome.configure(window) }
        return view
    }

    func updateNSView(_ nsView: NSView, context: Context) {
        if let window = nsView.window { WindowChrome.configure(window) }
    }
}

private final class ChromeAttachView: NSView {
    var onWindow: ((NSWindow) -> Void)?

    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        if let window { onWindow?(window) }
    }
}

/// Empty title-bar space drags the window; a double-click zooms or miniaturizes.
struct WindowDragRegion: NSViewRepresentable {
    func makeNSView(context: Context) -> NSView { DragView() }
    func updateNSView(_ nsView: NSView, context: Context) {}

    private final class DragView: NSView {
        override var mouseDownCanMoveWindow: Bool { true }

        override func mouseDown(with event: NSEvent) {
            guard let window else { return }
            if event.clickCount == 2 {
                WindowChrome.zoomOrMinimize(window)
                return
            }
            window.performDrag(with: event)
        }
    }
}

@MainActor
final class WindowChromeState: ObservableObject {
    @Published var isFullScreen = false
    private var tokens: [NSObjectProtocol] = []

    init() {
        let center = NotificationCenter.default
        tokens.append(center.addObserver(forName: NSWindow.didEnterFullScreenNotification, object: nil, queue: .main) { [weak self] note in
            guard let window = note.object as? NSWindow, window.isVisible else { return }
            Task { @MainActor in self?.isFullScreen = true }
        })
        tokens.append(center.addObserver(forName: NSWindow.didExitFullScreenNotification, object: nil, queue: .main) { [weak self] note in
            guard note.object is NSWindow else { return }
            Task { @MainActor in self?.isFullScreen = false }
        })
    }

    deinit {
        for token in tokens { NotificationCenter.default.removeObserver(token) }
    }
}
