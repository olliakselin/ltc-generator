import Foundation

/// A frame rate, encoded as in the core's JSON.
enum Rate: String, Codable, CaseIterable, Identifiable, Sendable {
    case fps23_976 = "23.976"
    case fps24 = "24"
    case fps25 = "25"
    case fps29_97 = "29.97"
    case fps30 = "30"

    var id: Self { self }
    var label: String { "\(rawValue) fps" }

    /// Frames counted per second.
    var nominal: Int {
        switch self {
        case .fps23_976, .fps24: 24
        case .fps25: 25
        case .fps29_97, .fps30: 30
        }
    }

    var allowsDropFrame: Bool { nominal == 30 }
}

struct Timecode: Codable, Equatable, Sendable {
    var hh: Int
    var mm: Int
    var ss: Int
    var ff: Int
}

/// What the Generate tab edits: the core's `Config`, encoded as the same JSON.
/// The app does not validate or clamp it; the core does, and its message is shown.
struct Config: Codable, Equatable, Sendable {
    var projectName: String
    var trackName: String
    var trackNumber: Int?
    var rate: Rate
    var dropFrame: Bool
    var start: Timecode
    /// The length as a timecode measure. The Generate tab edits hours, minutes and seconds; the command line also frames.
    var length: Timecode
    var prerollSeconds: Int
    var sampleRate: Int
    var bitDepth: Int
    var levelDb: Int

    static let sampleRates = [44100, 48000]
    static let bitDepths = [8, 16, 24]
    static let levelRange = -18...0

    /// Sets the frame rate, clearing drop frame where the new rate does not allow it.
    mutating func setRate(_ rate: Rate) {
        self.rate = rate
        dropFrame = rate.allowsDropFrame && dropFrame
    }
}

/// An integer of the config typed into a text field. Typing keeps only digits, and of those only as many trailing
/// ones as the field's largest value has; ↑/↓ step within the field's range. Typed values are not clamped: the core
/// rejects them with a message.
enum NumberField: Hashable, Sendable {
    case trackNumber, hours, minutes, seconds, frames, lengthHours, lengthMinutes, lengthSeconds, preroll

    func range(in config: Config) -> ClosedRange<Int> {
        switch self {
        case .trackNumber: 0...999
        case .hours: 0...23
        case .minutes, .seconds, .lengthMinutes, .lengthSeconds: 0...59
        case .frames: 0...(config.rate.nominal - 1)
        case .lengthHours: 0...24
        case .preroll: 0...600
        }
    }

    /// Timecode fields show leading zeros.
    var isPadded: Bool { [.hours, .minutes, .seconds, .frames].contains(self) }

    /// Digits kept from typed text: as many as the largest value has.
    func width(in config: Config) -> Int { String(range(in: config).upperBound).count }

    /// The value, or nil for an empty track number.
    func value(in config: Config) -> Int? {
        switch self {
        case .trackNumber: config.trackNumber
        case .hours: config.start.hh
        case .minutes: config.start.mm
        case .seconds: config.start.ss
        case .frames: config.start.ff
        case .lengthHours: config.length.hh
        case .lengthMinutes: config.length.mm
        case .lengthSeconds: config.length.ss
        case .preroll: config.prerollSeconds
        }
    }

    private func set(_ value: Int, in config: inout Config) {
        switch self {
        case .trackNumber: config.trackNumber = value
        case .hours: config.start.hh = value
        case .minutes: config.start.mm = value
        case .seconds: config.start.ss = value
        case .frames: config.start.ff = value
        case .lengthHours: config.length.hh = value
        case .lengthMinutes: config.length.mm = value
        case .lengthSeconds: config.length.ss = value
        case .preroll: config.prerollSeconds = value
        }
    }

    /// What the field shows.
    func text(in config: Config) -> String {
        guard let value = value(in: config) else { return "" }
        guard isPadded else { return String(value) }
        let digits = String(value)
        return String(repeating: "0", count: max(0, width(in: config) - digits.count)) + digits
    }

    /// Applies typed text. No digits: an empty track number, 0 elsewhere.
    func edit(_ text: String, in config: inout Config) {
        let parsed = Self.lastDigits(text, width(in: config))
        if self == .trackNumber {
            config.trackNumber = parsed
        } else {
            set(parsed ?? 0, in: &config)
        }
    }

    /// ↑ (+1) or ↓ (−1), stopping at the range. The track number does not step.
    func step(_ delta: Int, in config: inout Config) {
        guard self != .trackNumber, let value = value(in: config) else { return }
        let range = range(in: config)
        set(delta > 0 ? min(range.upperBound, value + 1) : max(range.lowerBound, value - 1), in: &config)
    }

    /// The last `width` digits of `text`, ignoring everything else. Nil when there are no digits.
    static func lastDigits(_ text: String, _ width: Int) -> Int? {
        Int(String(text.filter(\.isASCIIDigit).suffix(width)))
    }
}

extension Character {
    var isASCIIDigit: Bool { ("0"..."9").contains(self) }
}
