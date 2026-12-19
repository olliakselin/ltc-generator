import Testing
@testable import LTCGenerator

struct NumberFieldTests {
    private var config = Core.defaultConfig()

    @Test func lastDigitsKeepsTheTailAndIgnoresNonDigits() {
        #expect(NumberField.lastDigits("013", 2) == 13)
        #expect(NumberField.lastDigits("1a2", 3) == 12)
        #expect(NumberField.lastDigits("abc", 2) == nil)
        #expect(NumberField.lastDigits("", 4) == nil)
        #expect(NumberField.lastDigits("99999", 4) == 9999)
        #expect(NumberField.lastDigits("١٢", 2) == nil)
    }

    @Test mutating func editAndDisplayTimecodeFields() {
        NumberField.minutes.edit("005", in: &config)
        #expect(config.start.mm == 5)
        #expect(NumberField.minutes.text(in: config) == "05")
        NumberField.frames.edit("", in: &config)
        #expect(config.start.ff == 0)
        // No clamping: the core reports the error.
        NumberField.seconds.edit("75", in: &config)
        #expect(config.start.ss == 75)
        NumberField.lengthMinutes.edit("123", in: &config)
        #expect(config.length.mm == 23)
        #expect(NumberField.lengthMinutes.text(in: config) == "23")
        NumberField.lengthSeconds.edit("", in: &config)
        #expect(config.length.ss == 0)
    }

    @Test mutating func trackNumberIsOptional() {
        #expect(NumberField.trackNumber.text(in: config) == "")
        NumberField.trackNumber.edit("1234", in: &config)
        #expect(config.trackNumber == 234)
        #expect(NumberField.trackNumber.text(in: config) == "234")
        NumberField.trackNumber.step(1, in: &config)
        #expect(config.trackNumber == 234)
        NumberField.trackNumber.edit("x", in: &config)
        #expect(config.trackNumber == nil)
    }

    @Test mutating func stepStopsAtTheRange() {
        config.start.hh = 23
        NumberField.hours.step(1, in: &config)
        #expect(config.start.hh == 23)
        config.length.hh = 24
        NumberField.lengthHours.step(1, in: &config)
        #expect(config.length.hh == 24)
        config.length.ss = 0
        NumberField.lengthSeconds.step(-1, in: &config)
        #expect(config.length.ss == 0)
        config.setRate(.fps25)
        config.start.ff = 23
        NumberField.frames.step(1, in: &config)
        NumberField.frames.step(1, in: &config)
        #expect(config.start.ff == 24)
        // Above the range, ↑ goes to the top of it.
        config.start.ss = 75
        NumberField.seconds.step(1, in: &config)
        #expect(config.start.ss == 59)
    }

    @Test mutating func rateChangeClearsDropFrameWhereNotAllowed() {
        config.dropFrame = true
        config.setRate(.fps29_97)
        #expect(config.dropFrame)
        config.setRate(.fps25)
        #expect(!config.dropFrame)
        config.setRate(.fps30)
        #expect(!config.dropFrame)
    }

    @Test func levelText() {
        #expect(Level.dbfs(-6) == "−6 dBFS")
        #expect(Level.dbfs(0) == "0 dBFS")
        #expect(Level.percent(-6) == 50)
    }
}

@MainActor
struct GenerateModelTests {
    @Test func everyModelStartsFromTheDefaults() {
        let first = GenerateModel()
        #expect(first.config == Core.defaultConfig())
        first.update {
            $0.projectName = "Show"
            $0.trackNumber = 3
            $0.trackName = "Opening"
            $0.setRate(.fps25)
        }
        #expect(first.config.trackName == "Opening")
        // A new launch remembers nothing.
        #expect(GenerateModel().config == Core.defaultConfig())
    }
}
