import SwiftUI
import OpenSimeShared

struct SchoolDayCard: View {
    let day: AgendaDay
    let s: AppStrings

    var body: some View {
        let lessons = day.rows
        VStack(alignment: .leading, spacing: 14) {
            HStack {
                Label(s.todaysLessons, systemImage: "calendar")
                Spacer()
                Text(s.formatLessonCount(count: Int32(lessons.count)))
                    .opacity(day.unavailable ? 0 : 1)
                    .accessibilityHidden(day.unavailable)
                Image(systemName: "chevron.right").accessibilityHidden(true)
            }.font(.subheadline.weight(.semibold)).foregroundStyle(Sime.accent)

            if let focus = day.focus, let lesson = focus.lesson {
                VStack(alignment: .leading, spacing: 6) {
                    HStack {
                        Label(focus.live ? s.liveBadge : s.nextBadge, systemImage: focus.live ? "waveform" : "clock")
                            .font(.caption.bold()).padding(.horizontal, 10).padding(.vertical, 5)
                            .foregroundStyle(Sime.canvas).background(Sime.accent, in: Capsule())
                        if let countdown = day.countdown {
                            Text(countdown).font(.subheadline.weight(.medium).monospacedDigit())
                        }
                    }
                    Text(focus.title).font(.title.bold())
                    Text(["\(lesson.startTime) – \(lesson.endTime)", lesson.room]
                        .filter { !$0.isEmpty }.joined(separator: "  ·  ")).font(.subheadline.monospacedDigit())
                }
                HStack(spacing: 5) {
                    ForEach(lessons.indices, id: \.self) { index in
                        let row = lessons[index]
                        let passed = (row.lesson?.startTime ?? "") < lesson.startTime
                        Capsule().fill(Sime.accent.opacity(row.live ? 1 : (passed ? 0.65 : 0.19)))
                            .frame(height: 6)
                    }
                }.accessibilityHidden(true)
                if focus.live, let next = lessons.first(where: { $0.next }) {
                    HStack(spacing: 6) {
                        Text(s.nextBadge)
                        Image(systemName: "arrow.right").font(.caption)
                        Text(next.title).fontWeight(.semibold)
                        Spacer(minLength: 0)
                        Text(next.lesson?.startTime ?? "").monospacedDigit()
                    }.font(.subheadline)
                }
            } else {
                Text(day.unavailable ? s.timetableDayUnavailable :
                        (lessons.isEmpty ? s.noLessonsTodayTitle : s.lessonsFinishedToday))
                    .font(.title3.bold())
                Text(day.date).font(.subheadline)
            }
            if day.stale { Label(s.timetableStale, systemImage: "clock.arrow.circlepath").font(.footnote) }
        }
        .foregroundStyle(Sime.ink)
        .padding(4).panel(Sime.tint)
    }
}

struct Schedule: View {
    let student: PreviewStudent
    let s: AppStrings
    @Binding var offset: Int32
    @Environment(\.dynamicTypeSize) private var size

    var body: some View {
        TimelineView(.everyMinute) { _ in
            let day = student.day(offset: offset)
            let lessons = day.rows
            VStack(alignment: .leading, spacing: Sime.gap) {
                VStack(spacing: 4) {
                    HStack(spacing: 0) {
                        Button { offset -= 1 } label: {
                            Label(s.prevDay, systemImage: "chevron.left").labelStyle(.iconOnly)
                                .frame(width: 48, height: 48)
                        }
                        Spacer(minLength: 0)
                        Button(s.today) { offset = 0 }.frame(minHeight: 48)
                        Spacer(minLength: 0)
                        Button { offset += 1 } label: {
                            Label(s.nextDay, systemImage: "chevron.right").labelStyle(.iconOnly)
                                .frame(width: 48, height: 48)
                        }.accessibilityIdentifier("schedule_next")
                    }.font(.headline)
                    ViewThatFits(in: .horizontal) {
                        week(day)
                        ScrollView(.horizontal, showsIndicators: false) { week(day) }
                    }
                }.padding(.horizontal, -12).padding(.top, -12).panel()
                Text(day.date).font(.title3.bold()).padding(.top, 6)
                    .accessibilityIdentifier("schedule_date")
                if day.stale { Label(s.timetableStale, systemImage: "clock.arrow.circlepath").font(.footnote) }
                if day.unavailable {
                    EmptyPanel(symbol: "calendar.badge.exclamationmark", title: s.timetableDayUnavailable,
                               message: s.timetableDayUnavailableDesc)
                } else if lessons.isEmpty {
                    EmptyPanel(symbol: "sun.max", title: s.noLessonsTitle)
                } else {
                    ForEach(lessons.indices, id: \.self) { index in
                        if let lesson = lessons[index].lesson {
                            lessonCard(lesson, row: lessons[index])
                        }
                    }
                }
            }
        }
    }

    private func week(_ day: AgendaDay) -> some View {
        HStack(spacing: 0) {
            ForEach(day.week, id: \.offset) { cell in
                let selected = offset == cell.offset
                Button { offset = cell.offset } label: {
                    VStack(spacing: 6) {
                        Text(cell.weekday).font(.caption.weight(.medium))
                        Text(cell.number).font(.headline.monospacedDigit())
                    }
                    .frame(minWidth: 48, maxWidth: .infinity, minHeight: 62)
                    .foregroundStyle(selected ? Sime.canvas : (cell.offset == 0 ? Sime.accent : Color.primary))
                    .background(selected ? Sime.accent : Color.clear, in: Capsule())
                    .contentShape(Rectangle())
                }
                .accessibilityLabel(cell.label)
                .accessibilityAddTraits(selected ? .isSelected : [])
            }
        }
    }

    private func lessonCard(_ lesson: LessonItem, row: PreviewRow) -> some View {
        let live = offset == 0 && row.live
        let next = offset == 0 && row.next
        let layout = size.isAccessibilitySize ? AnyLayout(VStackLayout(alignment: .leading, spacing: 8))
                                              : AnyLayout(HStackLayout(alignment: .top, spacing: 16))
        return layout {
            VStack(alignment: .leading, spacing: 5) {
                Text(lesson.startTime).font(.headline)
                Text(lesson.endTime).font(.subheadline)
            }.monospacedDigit().foregroundStyle(Sime.accent)
            VStack(alignment: .leading, spacing: 5) {
                if live || next {
                    Label(live ? s.liveBadge : s.nextBadge, systemImage: live ? "waveform" : "clock")
                        .font(.caption.bold()).foregroundStyle(Sime.accent)
                }
                Text(lesson.subject).font(.headline)
                if !lesson.room.isEmpty { Label(lesson.room, systemImage: "mappin.and.ellipse").font(.subheadline) }
                if let caption = row.caption, !caption.isEmpty {
                    Text(caption).font(.footnote).foregroundStyle(live ? Sime.ink : Sime.muted)
                }
            }
        }.panel(live ? Sime.tint : Sime.surface).accessibilityElement(children: .combine)
    }
}
