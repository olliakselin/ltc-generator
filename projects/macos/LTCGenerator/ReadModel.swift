import Foundation
import Observation

/// The Read tab: the files of the last Open… or drop, each with what the core read from it.
@MainActor @Observable
final class ReadModel {
    struct Entry: Identifiable {
        let id: String
        let url: URL
        /// Nil while the file is being read.
        var result: Result<ReadSummary, CoreError>?
    }

    private(set) var entries: [Entry] = []
    var isImporting = false
    /// Goes up with every Open… or drop, so that results for files no longer listed are discarded.
    private var batch = 0

    /// The reads of the current list. A new list cancels them: reads not yet started are skipped, one already
    /// running finishes (the core cannot be interrupted) and its result is discarded.
    private var reads: [Task<Result<ReadSummary, CoreError>?, Never>] = []

    /// Lists `urls` in order, replacing the previous files, and reads each one in the background.
    func read(_ urls: [URL]) {
        batch += 1
        let batch = batch
        reads.forEach { $0.cancel() }
        entries = urls.enumerated().map { Entry(id: "\(batch)-\($0.offset)", url: $0.element, result: nil) }
        reads = urls.map { url in
            Task.detached {
                guard !Task.isCancelled else { return nil }
                let scoped = url.startAccessingSecurityScopedResource()
                defer { if scoped { url.stopAccessingSecurityScopedResource() } }
                return Core.readFile(url)
            }
        }
        for (index, read) in reads.enumerated() {
            Task {
                guard let result = await read.value, self.batch == batch else { return }
                entries[index].result = result
            }
        }
    }
}
