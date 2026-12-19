import AppKit
import Observation
import UniformTypeIdentifiers

/// The Generate tab: the config, what the core says about it, and writing the file.
@MainActor @Observable
final class GenerateModel {
    /// The result of the last save. Cleared by the next edit.
    enum Notice: Equatable {
        case saved(URL)
        case failed(String)
    }

    private(set) var config: Config
    /// What to show for the config, or why it is not valid.
    private(set) var summary: Result<Summary, CoreError>
    private(set) var notice: Notice?
    private(set) var isWriting = false
    /// Set by the app delegate when the user quits during a write; the write's end then completes the quit.
    var quitWhenDone = false

    /// Starts from the core's defaults. Nothing is remembered between launches (owner's choice).
    init() {
        let start = Core.defaultConfig()
        config = start
        summary = Core.describe(start)
    }

    var canGenerate: Bool {
        if case .success = summary { !isWriting } else { false }
    }

    /// Applies an edit and asks the core about the result.
    func update(_ edit: (inout Config) -> Void) {
        var next = config
        edit(&next)
        guard next != config else { return }
        config = next
        summary = Core.describe(next)
        notice = nil
    }

    func reset() {
        update { $0 = Core.defaultConfig() }
    }

    /// Asks where to save, then writes the file in the background.
    func generate() {
        guard canGenerate, case .success(let summary) = summary else { return }
        let panel = NSSavePanel()
        panel.nameFieldStringValue = summary.filename
        panel.allowedContentTypes = [.wav]
        panel.canCreateDirectories = true
        let config = config
        Task {
            let response = if let window = NSApp.keyWindow {
                await panel.beginSheetModal(for: window)
            } else {
                panel.runModal()
            }
            guard response == .OK, let url = panel.url else { return }
            isWriting = true
            notice = nil
            let result = await Task.detached { Core.writeFile(config, to: url) }.value
            isWriting = false
            // A quit asked for during the write waits until now.
            if quitWhenDone { NSApp.reply(toApplicationShouldTerminate: true) }
            switch result {
            case .success: notice = .saved(url)
            case .failure(let error): notice = .failed(error.message)
            }
        }
    }
}
