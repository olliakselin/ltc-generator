import SwiftUI

struct GenerateView: View {
    let model: GenerateModel

    private var config: Config { model.config }

    private func binding<Value>(_ keyPath: WritableKeyPath<Config, Value>) -> Binding<Value> {
        Binding(get: { model.config[keyPath: keyPath] }, set: { value in model.update { $0[keyPath: keyPath] = value } })
    }

    var body: some View {
        Form {
            Section("Track") {
                TextField("Project", text: binding(\.projectName), prompt: Text("Optional"))
                LabeledContent("Number") {
                    DigitField(field: .trackNumber, model: model, prompt: "Optional", width: 64)
                }
                TextField("Name", text: binding(\.trackName), prompt: Text("Optional"))
            }

            Section("Timecode") {
                Picker("Frame rate", selection: Binding(get: { config.rate }, set: { rate in model.update { $0.setRate(rate) } })) {
                    ForEach(Rate.allCases) { Text($0.label).tag($0) }
                }
                if config.rate.allowsDropFrame {
                    Toggle("Drop frame", isOn: binding(\.dropFrame))
                }
                LabeledContent("Start") {
                    HStack(spacing: 3) {
                        DigitField(field: .hours, model: model, width: 34, alignment: .center)
                        Text(":")
                        DigitField(field: .minutes, model: model, width: 34, alignment: .center)
                        Text(":")
                        DigitField(field: .seconds, model: model, width: 34, alignment: .center)
                        Text(config.dropFrame ? ";" : ":")
                        DigitField(field: .frames, model: model, width: 34, alignment: .center)
                    }
                    .textFieldStyle(.roundedBorder)
                    .font(.body.monospacedDigit())
                }
                LabeledContent("Duration") {
                    HStack(spacing: 4) {
                        DigitField(field: .lengthHours, model: model, width: 34)
                        Text("h").foregroundStyle(.secondary)
                        DigitField(field: .lengthMinutes, model: model, width: 34)
                        Text("min").foregroundStyle(.secondary)
                        DigitField(field: .lengthSeconds, model: model, width: 34)
                        Text("s").foregroundStyle(.secondary)
                    }
                }
                LabeledContent("Pre-roll") {
                    HStack {
                        DigitField(field: .preroll, model: model, width: 56)
                        Text("s").foregroundStyle(.secondary)
                    }
                }
            }

            Section("Audio") {
                Picker("Sample rate", selection: binding(\.sampleRate)) {
                    ForEach(Config.sampleRates, id: \.self) { Text(verbatim: "\($0) Hz").tag($0) }
                }
                Picker("Bit depth", selection: binding(\.bitDepth)) {
                    ForEach(Config.bitDepths, id: \.self) { Text(verbatim: "\($0)-bit").tag($0) }
                }
                LabeledContent {
                    HStack {
                        Slider(
                            value: Binding(get: { Double(config.levelDb) }, set: { value in model.update { $0.levelDb = Int(value.rounded()) } }),
                            in: Double(Config.levelRange.lowerBound)...Double(Config.levelRange.upperBound),
                            step: 1
                        )
                        Text(Level.dbfs(config.levelDb))
                            .monospacedDigit()
                            .frame(width: 64, alignment: .trailing)
                    }
                } label: {
                    Text("Level")
                    Text("Amplitude \(Level.percent(config.levelDb))%")
                }
            }

            switch model.summary {
            case .success(let summary):
                Section {
                    WaveformView(halfCells: summary.halfCells, levelDb: config.levelDb)
                }
                Section("File") {
                    LabeledContent("Name") {
                        // Underscores give no place to wrap: one line, shrunk to fit, then cut in the middle.
                        Text(summary.filename)
                            .lineLimit(1)
                            .minimumScaleFactor(0.8)
                            .truncationMode(.middle)
                            .help(summary.filename)
                    }
                    LabeledContent("Starts at", value: summary.firstTc)
                    LabeledContent("Ends at", value: summary.lastTc)
                    LabeledContent("Length", value: summary.length)
                    LabeledContent("Size", value: summary.size)
                    NoticeRow(model: model)
                }
                .textSelection(.enabled)
            case .failure(let error):
                Section("File") {
                    ErrorRow(message: error.message)
                    NoticeRow(model: model)
                }
            }

            Section {
            } footer: {
                HStack {
                    Spacer()
                    Button("Reset to Defaults") { model.reset() }
                }
            }
        }
        .formStyle(.grouped)
    }
}

/// Writing in progress, the saved file, or why it could not be written.
private struct NoticeRow: View {
    let model: GenerateModel

    var body: some View {
        if model.isWriting {
            HStack {
                ProgressView().controlSize(.small)
                Text("Writing…")
            }
        } else {
            switch model.notice {
            case .saved(let url):
                HStack {
                    Label("Saved \(url.lastPathComponent)", systemImage: "checkmark.circle.fill")
                        .foregroundStyle(.green, .primary)
                        .help(url.path(percentEncoded: false))
                    Spacer()
                    Button("Show in Finder") { NSWorkspace.shared.activateFileViewerSelecting([url]) }
                }
            case .failed(let message):
                ErrorRow(message: message)
            case nil:
                EmptyView()
            }
        }
    }
}

struct ErrorRow: View {
    let message: String

    var body: some View {
        Label(message, systemImage: "exclamationmark.triangle.fill")
            .foregroundStyle(.red)
            .textSelection(.enabled)
    }
}

enum Level {
    /// "−6", with a typographic minus.
    static func signed(_ db: Int) -> String {
        db < 0 ? "−\(-db)" : "\(db)"
    }

    static func dbfs(_ db: Int) -> String {
        "\(signed(db)) dBFS"
    }

    static func amplitude(_ db: Int) -> Double {
        pow(10, Double(db) / 20)
    }

    static func percent(_ db: Int) -> Int {
        Int((100 * amplitude(db)).rounded())
    }
}
