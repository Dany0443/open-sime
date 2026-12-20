import SwiftUI
import OpenSimeShared

struct SchoolDayCard: View {
    let day: AgendaDay
    let s: AppStrings
    @Environment(\.dynamicTypeSize) private var size

    var body: some View {
        let lessons = day.rows
        VStack(alignment: .leading, spacing: 14) {
            HStack {
                VStack(alignment: .leading, spacing: 3) {
                    Text(s.todaysLessons).font(.title3.bold())
                    Text(day.date).font(.subheadline).foregroundStyle(Sime.muted)
                }
                Spacer(minLength: 0)
                if !day.unavailable && !lessons.isEmpty {
                    Text(s.formatLessonCount(count: Int32(lessons.count)))
                        .font(.caption.bold()).foregroundStyle(Sime.accent)
                }
                Image(systemName: "chevron.right").font(.caption.bold())
                    .foregroundStyle(Sime.muted).accessibilityHidden(true)
            }

            if day.unavailable {
                Label(s.timetableUnknown, systemImage: "calendar.badge.exclamationmark")
                    .foregroundStyle(Sime.muted)
            } else if let tomorrow = day.tomorrow {
                Label(lessons.isEmpty ? s.noLessonsTodayTitle : s.lessonsFinishedToday,
                      systemImage: lessons.isEmpty ? "sun.max.fill" : "checkmark.circle.fill")
                    .font(.headline).foregroundStyle(Sime.ink).panel(Sime.tint)
                tomorrowPreview(tomorrow)
            } else if let focus = day.focus, let lesson = focus.lesson {
                focusPanel(focus, lesson: lesson)
                progress(lessons)
                lessonList(lessons, tomorrow: false)
            }
            if day.stale { Label(s.timetableStale, systemImage: "clock.arrow.circlepath").font(.footnote) }
        }.panel()
    }

    private func focusPanel(_ focus: PreviewRow, lesson: LessonItem) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack {
                Label(focus.live ? s.liveBadge : s.nextBadge, systemImage: focus.live ? "waveform" : "clock")
                    .font(.caption.bold()).padding(.horizontal, 10).padding(.vertical, 5)
                    .foregroundStyle(Sime.canvas).background(Sime.accent, in: Capsule())
                Spacer(minLength: 0)
                Text("\(lesson.startTime) – \(lesson.endTime)").font(.footnote.weight(.semibold).monospacedDigit())
            }
            Text(focus.title).font(.title2.bold())
            let meta = [lesson.teacherName, lesson.room].filter { !$0.isEmpty }.joined(separator: "  ·  ")
            if !meta.isEmpty { Text(meta).font(.subheadline) }
            if let countdown = day.countdown {
                Label(countdown, systemImage: "timer").font(.subheadline.weight(.semibold).monospacedDigit())
                    .foregroundStyle(Sime.accent)
            }
        }.foregroundStyle(Sime.ink).panel(Sime.tint)
    }

    private func progress(_ rows: [PreviewRow]) -> some View {
        let duration = rows.reduce(0) { $0 + Int($1.duration) }
        return GeometryReader { bounds in
            let width = max(0, bounds.size.width - CGFloat(rows.count - 1) * 4)
            HStack(spacing: 4) {
                ForEach(rows.indices, id: \.self) { index in
                    let row = rows[index]
                    let segment = width * CGFloat(row.duration) / CGFloat(max(1, duration))
                    Capsule().fill(Sime.tint)
                        .frame(width: segment)
                        .overlay(alignment: .leading) {
                            Capsule().fill(Sime.accent).frame(width: segment * CGFloat(row.progress))
                        }
                }
            }
        }.frame(height: 7).accessibilityHidden(true)
    }

    @ViewBuilder private func tomorrowPreview(_ tomorrow: AgendaDay) -> some View {
        Text(s.tomorrow).font(.headline)
        if tomorrow.unavailable {
            Text(s.tomorrowUnknown).font(.subheadline).foregroundStyle(Sime.muted)
        } else if tomorrow.rows.isEmpty {
            Label(s.tomorrowFree, systemImage: "sun.max").foregroundStyle(Sime.forest)
        } else {
            lessonList(tomorrow.rows, tomorrow: true)
        }
    }

    private func lessonList(_ rows: [PreviewRow], tomorrow: Bool) -> some View {
        let layout = size.isAccessibilitySize ? AnyLayout(VStackLayout(alignment: .leading, spacing: 3))
                                              : AnyLayout(HStackLayout(spacing: 10))
        return VStack(spacing: 10) {
            ForEach(rows.indices, id: \.self) { index in
                let row = rows[index]
                if let lesson = row.lesson {
                    let live = !tomorrow && row.live
                    let next = !tomorrow && row.next
                    layout {
                        Text(tomorrow ? "\(lesson.startTime) – \(lesson.endTime)" : lesson.startTime)
                            .font(.footnote.monospacedDigit()).foregroundStyle(live ? Sime.accent : Sime.muted)
                        Text(row.title).font(.subheadline.weight(live || next ? .bold : .regular))
                            .frame(maxWidth: .infinity, alignment: .leading)
                        if live {
                            Image(systemName: "waveform").accessibilityLabel(s.liveBadge)
                        } else if next {
                            Text(s.nextBadge).font(.caption.bold()).foregroundStyle(Sime.accent)
                        } else if !lesson.room.isEmpty && !tomorrow {
                            Text(lesson.room).font(.caption).foregroundStyle(Sime.muted)
                        }
                    }
                    .foregroundStyle(live ? Sime.accent : Color.primary)
                }
            }
        }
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
