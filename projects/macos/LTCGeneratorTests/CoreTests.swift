import Foundation
import Testing
@testable import LTCGenerator

/// The Swift side of the C interface: JSON both ways, errors, and files written and read through the core.
struct CoreTests {
    @Test func defaultConfigDescribes() throws {
        let config = Core.defaultConfig()
        #expect(config.rate == .fps30)
        #expect(config.trackNumber == nil)
        let summary = try Core.describe(config).get()
        #expect(summary.filename == "LTC_01000000_5m_30_NDF_FPS_48k_16bit.wav")
        #expect(summary.firstTc == "01:00:00:00")
        #expect(summary.lastTc == "01:04:59:29")
        #expect(summary.length == "5 min 0 s · 9,000 frames")
        #expect(summary.size == "27.5 MiB")
        #expect(summary.halfCells.count == 160)
    }

    @Test func everyFieldReachesTheCore() throws {
        var config = Core.defaultConfig()
        config.projectName = "Jysk Awards"
        config.trackNumber = 3
        config.trackName = "Opening"
        config.setRate(.fps29_97)
        config.dropFrame = true
        config.start = Timecode(hh: 1, mm: 1, ss: 0, ff: 2)
        config.length = Timecode(hh: 0, mm: 1, ss: 0, ff: 0)
        config.prerollSeconds = 2
        config.sampleRate = 44100
        config.bitDepth = 24
        let summary = try Core.describe(config).get()
        #expect(summary.filename == "Jysk Awards_03_Opening_LTC_01010002_1m_29_97_DF_FPS_44.1k_24bit_PR2s.wav")
        #expect(summary.firstTc == "01:00:58;00")
    }

    @Test func exactLengthReachesTheCore() throws {
        var config = Core.defaultConfig()
        config.length = Timecode(hh: 0, mm: 3, ss: 30, ff: 0)
        let summary = try Core.describe(config).get()
        #expect(summary.filename == "LTC_01000000_3m30s_30_NDF_FPS_48k_16bit.wav")
        #expect(summary.lastTc == "01:03:29:29")
    }

    @Test func invalidConfigIsTheCoresMessage() {
        var config = Core.defaultConfig()
        config.length = Timecode(hh: 0, mm: 0, ss: 0, ff: 0)
        #expect(Core.describe(config) == .failure(CoreError(message: "Length must be from one frame to 24 hours")))
        config = Core.defaultConfig()
        config.projectName = "A/B"
        #expect(Core.describe(config) == .failure(CoreError(message: "Project name cannot contain '/'")))
    }

    @Test func writeThenRead() throws {
        let dir = FileManager.default.temporaryDirectory.appending(path: "ltc-generator-tests-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: dir) }

        var config = Core.defaultConfig()
        config.setRate(.fps25)
        config.length = Timecode(hh: 0, mm: 1, ss: 0, ff: 0)
        let url = dir.appending(path: "one wäv.wav")
        try Core.writeFile(config, to: url).get()

        let reading = try Core.readFile(url).get()
        #expect(reading == ReadSummary(
            frameRate: "25 fps", firstTc: "01:00:00:00", lastTc: "01:00:59:24",
            length: "1 min 0 s · 1,500 frames", format: "48000 Hz · 16-bit", level: "−6.0 dBFS"
        ))

        let missing = Core.readFile(dir.appending(path: "missing.wav"))
        guard case .failure(let error) = missing else {
            Issue.record("a missing file was read")
            return
        }
        #expect(error.message.contains("missing.wav"))
    }
}

/// The limits the Swift side keeps for stepping and typing (`NumberField`, `Rate`, `Config`) are the core's.
struct LimitsMatchTheCoreTests {
    private let fields: [NumberField] = [
        .trackNumber, .hours, .minutes, .seconds, .frames, .lengthHours, .lengthMinutes, .lengthSeconds, .preroll,
    ]

    private func isValid(_ config: Config) -> Bool {
        if case .success = Core.describe(config) { true } else { false }
    }

    @Test func numberFieldRangesAreTheCores() {
        for rate in Rate.allCases {
            for field in fields {
                var base = Core.defaultConfig()
                base.setRate(rate)
                // A length of one frame stays valid whichever length field is set to zero.
                base.length = Timecode(hh: 0, mm: 0, ss: 0, ff: 1)
                // 24 hours only fits the 4 GiB WAV limit at 8-bit and 44.1 kHz.
                base.bitDepth = 8
                base.sampleRate = 44100
                let range = field.range(in: base)
                for (value, valid) in [(range.lowerBound, true), (range.upperBound, true), (range.lowerBound - 1, false), (range.upperBound + 1, false)] {
                    var config = base
                    // 24 hours is the longest length, and only as exactly 24:00:00:00.
                    if field == .lengthHours && value >= 24 { config.length.ff = 0 }
                    field.set(value, in: &config)
                    #expect(isValid(config) == valid, "\(rate) \(field) = \(value)")
                }
            }
        }
    }

    @Test func dropFrameIsAllowedWhereTheRateSaysSo() {
        for rate in Rate.allCases {
            var config = Core.defaultConfig()
            config.rate = rate
            config.dropFrame = true
            #expect(isValid(config) == rate.allowsDropFrame, "\(rate)")
        }
    }

    @Test func audioOptionsAreTheCores() {
        for sampleRate in Config.sampleRates {
            var config = Core.defaultConfig()
            config.sampleRate = sampleRate
            #expect(isValid(config), "\(sampleRate) Hz")
        }
        for bitDepth in Config.bitDepths {
            var config = Core.defaultConfig()
            config.bitDepth = bitDepth
            #expect(isValid(config), "\(bitDepth)-bit")
        }
        for (level, valid) in [(Config.levelRange.lowerBound, true), (Config.levelRange.upperBound, true),
                               (Config.levelRange.lowerBound - 1, false), (Config.levelRange.upperBound + 1, false)] {
            var config = Core.defaultConfig()
            config.levelDb = level
            #expect(isValid(config) == valid, "\(level) dB")
        }
        var config = Core.defaultConfig()
        config.sampleRate = 96000
        #expect(!isValid(config))
        config = Core.defaultConfig()
        config.bitDepth = 32
        #expect(!isValid(config))
    }
}
