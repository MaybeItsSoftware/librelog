import SwiftUI

/// The day's rating, 1 to 10 (SPEC.md §8): one tap sets it, tapping the
/// chosen number again clears it. No entry needed.
struct DayRatingRow: View {
    @Environment(AppModel.self) private var app
    let date: String
    @State private var rating: Int32?
    /// Counts taps, for the haptic.
    @State private var taps = 0

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text("Day rating")
                .font(.system(size: 13))
                .foregroundStyle(Color.muted)
            HStack(spacing: 0) {
                ForEach(Int32(1)...10, id: \.self) { n in
                    let chosen = rating == n
                    Button { set(chosen ? nil : n) } label: {
                        Text("\(n)")
                            .font(Typeface.mono(14, relativeTo: .body))
                            .lineLimit(1)
                            .minimumScaleFactor(0.6)
                            .foregroundStyle(chosen ? Color.onPrimary : Color.ink)
                            .frame(maxWidth: .infinity, minHeight: 44)
                            .background(chosen ? Color.primary : Color.raised)
                            .contentShape(Rectangle())
                    }
                    // Plain, so each number is its own target inside a List row.
                    .buttonStyle(.plain)
                    .accessibilityLabel("\(n) out of 10")
                    .accessibilityAddTraits(chosen ? .isSelected : [])
                }
            }
            .clipShape(RoundedRectangle(cornerRadius: Radius.control))
            .overlay(RoundedRectangle(cornerRadius: Radius.control).strokeBorder(Color.hairline))
        }
        .sensoryFeedback(.selection, trigger: taps)
        .task(id: "\(date)|\(app.revision)") { await load() }
    }

    private func set(_ value: Int32?) {
        let day = date
        rating = value
        taps += 1
        Task { await app.write { try $0.setDayRating(journalId: nil, date: day, rating: value) } }
    }

    private func load() async {
        let day = date
        if let value = try? await app.run({ try $0.dayRating(journalId: nil, date: day) }) {
            rating = value
        } else {
            rating = nil
        }
    }
}
