import SwiftUI

/// A text field for one integer of the config. What typing and ↑/↓ do is `NumberField`'s; this keeps the field's
/// text in step with the config.
struct DigitField: View {
    let field: NumberField
    let model: GenerateModel
    var prompt: String?
    var width: CGFloat = 30
    var alignment = TextAlignment.trailing

    @State private var text = ""

    private var shown: String { field.text(in: model.config) }

    var body: some View {
        TextField("", text: $text, prompt: prompt.map { Text($0) })
            .labelsHidden()
            .multilineTextAlignment(alignment)
            .monospacedDigit()
            .frame(width: width)
            .onAppear { text = shown }
            // The config changed elsewhere: stepped, reset, or a rate change moved the frames range.
            .onChange(of: shown) { text = shown }
            .onChange(of: text) {
                model.update { field.edit(text, in: &$0) }
                // Typed text that did not change the value ("01" + "x") still shows the value.
                if text != shown { text = shown }
            }
            .onKeyPress(.upArrow) { step(1) }
            .onKeyPress(.downArrow) { step(-1) }
    }

    private func step(_ delta: Int) -> KeyPress.Result {
        guard field != .trackNumber else { return .ignored }
        model.update { field.step(delta, in: &$0) }
        return .handled
    }
}
