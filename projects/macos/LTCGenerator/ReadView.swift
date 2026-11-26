import SwiftUI

struct ReadView: View {
    let model: ReadModel

    var body: some View {
        if model.entries.isEmpty {
            ContentUnavailableView {
                Label("No Files", systemImage: "waveform")
            } description: {
                Text("Drop LTC WAV files on the window, or choose Open… to check their frame rate, timecode and length.")
            } actions: {
                Button("Open…") { model.isImporting = true }
            }
        } else {
            Form {
                ForEach(model.entries) { entry in
                    Section {
                        switch entry.result {
                        case nil:
                            HStack {
                                ProgressView().controlSize(.small)
                                Text("Reading…")
                            }
                        case .success(let reading):
                            LabeledContent("Frame rate", value: reading.frameRate)
                            LabeledContent("Starts at", value: reading.firstTc)
                            LabeledContent("Ends at", value: reading.lastTc)
                            LabeledContent("Length", value: reading.length)
                            LabeledContent("Format", value: reading.format)
                            LabeledContent("Level", value: reading.level)
                        case .failure(let error):
                            ErrorRow(message: error.message)
                        }
                    } header: {
                        // As the filename on the Generate tab: one line, shrunk to fit, then cut in the middle.
                        Text(entry.url.lastPathComponent)
                            .lineLimit(1)
                            .minimumScaleFactor(0.8)
                            .truncationMode(.middle)
                            .help(entry.url.path(percentEncoded: false))
                    }
                }
            }
            .formStyle(.grouped)
            .textSelection(.enabled)
        }
    }
}
