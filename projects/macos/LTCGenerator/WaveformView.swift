import SwiftUI

/// The first LTC frame as a biphase-mark square wave at the output level, against dashed guides at full scale
/// and at the centre.
struct WaveformView: View {
    let halfCells: [Bool]
    let levelDb: Int

    private let labelWidth: CGFloat = 44
    private let inset: CGFloat = 10

    var body: some View {
        Canvas { context, size in
            let mid = size.height / 2
            let full = mid - inset
            let swing = full * Level.amplitude(levelDb)
            let plot = CGRect(x: labelWidth, y: 0, width: size.width - labelWidth, height: size.height)

            var guides = Path()
            for y in [mid - full, mid, mid + full] {
                guides.move(to: CGPoint(x: plot.minX, y: y))
                guides.addLine(to: CGPoint(x: plot.maxX, y: y))
            }
            context.stroke(guides, with: .style(.tertiary), style: StrokeStyle(lineWidth: 1, dash: [3, 3]))

            label("0 dB", at: mid - full, in: &context)
            if levelDb < 0 {
                // Below the 0 dB label when they would overlap.
                label("\(Level.signed(levelDb)) dB", at: max(mid - swing, mid - full + 11), in: &context)
            }

            guard !halfCells.isEmpty else { return }
            let cell = plot.width / CGFloat(halfCells.count)
            var wave = Path()
            for (index, high) in halfCells.enumerated() {
                let y = high ? mid - swing : mid + swing
                let x = plot.minX + CGFloat(index) * cell
                if index == 0 { wave.move(to: CGPoint(x: x, y: y)) } else { wave.addLine(to: CGPoint(x: x, y: y)) }
                wave.addLine(to: CGPoint(x: x + cell, y: y))
            }
            context.stroke(wave, with: .style(.tint), style: StrokeStyle(lineWidth: 1.5, lineJoin: .miter))
        }
        .frame(height: 120)
        .accessibilityLabel("Waveform of the first frame")
    }

    private func label(_ text: String, at y: CGFloat, in context: inout GraphicsContext) {
        context.draw(
            Text(text).font(.caption2).foregroundStyle(.secondary),
            at: CGPoint(x: 0, y: y),
            anchor: .leading
        )
    }
}
