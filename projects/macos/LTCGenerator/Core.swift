import Foundation
import LTCCore

/// What the Generate tab shows for a valid config, formatted by the core.
struct Summary: Decodable, Equatable, Sendable {
    let filename: String
    let firstTc: String
    let lastTc: String
    let length: String
    let size: String
    /// The first frame as biphase-mark half-cells, for the waveform.
    let halfCells: [Bool]
}

/// What the Read tab shows for a good file, formatted by the core like `Summary`.
struct ReadSummary: Decodable, Equatable, Sendable {
    let frameRate: String
    let firstTc: String
    let lastTc: String
    let length: String
    let format: String
    let level: String
}

/// A message from the core: a validation error, or why a file could not be written or read.
struct CoreError: Error, Equatable, Sendable {
    let message: String
}

/// The Rust core (`src/ffi.rs` at the repository root), called through its C interface.
/// `writeFile` and `readFile` block until done: call them off the main actor.
enum Core {
    static func defaultConfig() -> Config {
        switch value(Config.self, ltc_default_config()) {
        case .success(let config): config
        case .failure(let error): fatalError("The core's default config does not decode: \(error.message)")
        }
    }

    static func describe(_ config: Config) -> Result<Summary, CoreError> {
        value(Summary.self, json(config).withCString { ltc_describe($0) })
    }

    static func writeFile(_ config: Config, to url: URL) -> Result<Void, CoreError> {
        done(json(config).withCString { config in url.path(percentEncoded: false).withCString { ltc_write_file(config, $0) } })
    }

    static func readFile(_ url: URL) -> Result<ReadSummary, CoreError> {
        value(ReadSummary.self, url.path(percentEncoded: false).withCString { ltc_read_file($0) })
    }

    // MARK: JSON across the C interface

    /// `{"ok": value}` or `{"error": message}`.
    private struct Reply<Value: Decodable>: Decodable {
        let ok: Value?
        let error: String?
    }

    /// The `ok` of a function that returns nothing is null.
    private struct Nothing: Decodable {}

    private static func json(_ config: Config) -> String {
        // A struct of strings, numbers and booleans always encodes.
        String(decoding: try! JSONEncoder().encode(config), as: UTF8.self)
    }

    /// Decodes and frees a string the core returned.
    private static func reply<Value: Decodable>(_ type: Value.Type, _ text: UnsafeMutablePointer<CChar>) -> Reply<Value> {
        defer { ltc_string_free(text) }
        do {
            return try JSONDecoder().decode(Reply<Value>.self, from: Data(String(cString: text).utf8))
        } catch {
            return Reply(ok: nil, error: "The app could not read the core's reply: \(error)")
        }
    }

    private static func value<Value: Decodable>(_ type: Value.Type, _ text: UnsafeMutablePointer<CChar>) -> Result<Value, CoreError> {
        let reply = reply(type, text)
        if let ok = reply.ok { return .success(ok) }
        return .failure(CoreError(message: reply.error ?? "The core replied with neither a value nor an error"))
    }

    private static func done(_ text: UnsafeMutablePointer<CChar>) -> Result<Void, CoreError> {
        let reply = reply(Nothing.self, text)
        return reply.error.map { .failure(CoreError(message: $0)) } ?? .success(())
    }
}
