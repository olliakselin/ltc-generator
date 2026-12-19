import SwiftUI

@main
struct LTCGeneratorApp: App {
    @NSApplicationDelegateAdaptor private var appDelegate: AppDelegate

    var body: some Scene {
        let model = appDelegate.model
        Window("LTC Generator", id: "main") {
            ContentView(model: model)
        }
        .defaultSize(width: ContentView.width, height: 860)
        // Width fixed by the content; only the height can change.
        .windowResizability(.contentSize)
        .commands {
            CommandGroup(replacing: .newItem) {
                Button("Open…") {
                    model.tab = .read
                    model.reader.isImporting = true
                }
                .keyboardShortcut("o")
            }
            CommandGroup(replacing: .saveItem) {
                Button("Generate…") {
                    model.tab = .generate
                    model.generate.generate()
                }
                .keyboardShortcut("s")
                .disabled(!model.generate.canGenerate)
            }
        }
    }
}

enum AppTab: Hashable {
    case generate, read
}

@MainActor @Observable
final class AppModel {
    var tab = AppTab.generate
    let generate = GenerateModel()
    let reader = ReadModel()

    /// Reads `urls` in the Read tab.
    func open(_ urls: [URL]) {
        tab = .read
        reader.read(urls)
    }
}

@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate {
    let model = AppModel()

    /// One window: closing it quits the app.
    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { true }

    /// A quit (⌘Q, or closing the window) during a write waits for the file to be finished.
    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        guard model.generate.isWriting else { return .terminateNow }
        model.generate.quitWhenDone = true
        return .terminateLater
    }

    /// Files opened with the app in Finder, or dropped on its Dock icon.
    func application(_ application: NSApplication, open urls: [URL]) {
        model.open(urls)
    }
}

struct ContentView: View {
    /// The window's fixed width.
    static let width: CGFloat = 520

    @Bindable var model: AppModel
    @State private var isDropTargeted = false

    private var generate: GenerateModel { model.generate }

    var body: some View {
        @Bindable var reader = model.reader
        Group {
            switch model.tab {
            case .generate: GenerateView(model: generate)
            case .read: ReadView(model: reader)
            }
        }
        .frame(width: Self.width)
        .frame(minHeight: 480)
        // Without the title, the Generate/Read switch and the Generate… or Open… button always fit the toolbar
        // at this width, so neither goes into the overflow menu. The title stays in the Window menu.
        .toolbar(removing: .title)
        .toolbar {
            ToolbarItem(placement: .principal) {
                Picker("View", selection: $model.tab) {
                    Text("Generate").tag(AppTab.generate)
                    Text("Read").tag(AppTab.read)
                }
                .pickerStyle(.segmented)
                .labelsHidden()
                .fixedSize()
            }
            ToolbarItem(placement: .primaryAction) {
                switch model.tab {
                case .generate:
                    Button("Generate") { generate.generate() }
                        .disabled(!generate.canGenerate)
                case .read:
                    Button("Open…") { reader.isImporting = true }
                }
            }
        }
        // Files dropped anywhere on the window are read.
        .dropDestination(for: URL.self) { urls, _ in
            let files = urls.filter(\.isFileURL)
            guard !files.isEmpty else { return false }
            model.open(files)
            return true
        } isTargeted: {
            isDropTargeted = $0
        }
        .overlay {
            if isDropTargeted {
                RoundedRectangle(cornerRadius: 8)
                    .strokeBorder(Color.accentColor, lineWidth: 3)
                    .padding(4)
                    .allowsHitTesting(false)
            }
        }
        .fileImporter(isPresented: $reader.isImporting, allowedContentTypes: [.wav], allowsMultipleSelection: true) {
            if case .success(let urls) = $0, !urls.isEmpty {
                reader.read(urls)
            }
        }
    }
}
