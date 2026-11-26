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
        #expect(summary.filename == "LTC_01000000_5mins_30_NDF_FPS_48000x16.wav")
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
        config.durationMinutes = 1
        config.prerollSeconds = 2
        config.sampleRate = 44100
        config.bitDepth = 24
        let summary = try Core.describe(config).get()
        #expect(summary.filename == "Jysk Awards_03_Opening_LTC_01010002_1mins_29_97_DF_FPS_44100x24_PR2s.wav")
        #expect(summary.firstTc == "01:00:58;00")
    }

    @Test func invalidConfigIsTheCoresMessage() {
        var config = Core.defaultConfig()
        config.durationMinutes = 0
        #expect(Core.describe(config) == .failure(CoreError(message: "Duration must be 1–1440 minutes")))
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
        config.durationMinutes = 1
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
