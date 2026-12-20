import SwiftUI
import OpenSimeShared

struct NativeAgenda: View {
    let student: PreviewStudent
    var close: (() -> Void)?
    @EnvironmentObject private var store: AgendaStore
    @AppStorage("simple") private var simple = false
    @State private var tab = 0
    @State private var profile = false
    @State private var detail: Subject?
    @State private var offset: Int32 = 0
    @State private var period: Int?
    @State private var grouped = false

    private struct Subject: Identifiable {
        let row: PreviewRow
        var id: String { row.title }
    }

    private var s: AppStrings { store.labels }

    var body: some View {
        let sections = student.sections
        let titles = [
            s.tabHome, s.marksLabel(simpleMode: simple), s.timetableLabel(simpleMode: simple),
            s.absencesLabel(simpleMode: simple), s.homeworkLabel(simpleMode: simple)
        ]
        TabView(selection: $tab) {
            ForEach(sections.indices, id: \.self) { index in
                NavigationStack {
                    List {
                        switch index {
                        case 0: home(sections)
                        case 1: rows(sections[1].rows, empty: s.noDisciplinesTitle)
                        case 2: timetable
                        case 3: absences
                        default: rows(sections[4].rows, empty: s.noHomeworkTitle)
                        }
                    }
                    .listStyle(.insetGrouped)
                    .refreshable {
                        if let key = store.page?.selected { await store.select(key) }
                    }
                    .navigationTitle(titles[index])
                    .toolbar {
                        if let close {
                            ToolbarItem(placement: .navigationBarLeading) {
                                Button(action: close) { Label(s.actionClose, systemImage: "xmark") }
                                    .accessibilityIdentifier("sample_close")
                            }
                        }
                        ToolbarItem(placement: .navigationBarTrailing) { accountMenu }
                    }
                }
                .tabItem { Label(titles[index], systemImage: sections[index].symbol) }
                .tag(index)
            }
        }
        .sheet(item: $detail) { subject in
            NavigationStack {
                let details = subject.row.subjectRows
                List {
                    if let teacher = details.first, teacher.title == s.subjectTeacherLabel {
                        Section(teacher.title) {
                            Text(verbatim: teacher.detail)
                                .font(.headline)
                                .accessibilityIdentifier("subject_teacher")
                        }
                        rows(Array(details.dropFirst()), empty: s.subjectNoRelatedData)
                    } else {
                        rows(details, empty: s.subjectNoRelatedData)
                    }
                }
                .navigationTitle(subject.row.title)
                .toolbar {
                    ToolbarItem(placement: .confirmationAction) {
                        Button(s.actionClose) { detail = nil }.accessibilityIdentifier("subject_details_close")
                    }
                }
            }.presentationDragIndicator(.visible)
        }
        .sheet(isPresented: $profile) {
            NavigationStack {
                List {
                    Section(student.name) { rows(student.profile, empty: s.subjectDataUnavailable) }
                    Section(s.teachersSection) { rows(student.teachers, empty: s.noTeachersTitle) }
                }
                .navigationTitle(s.tabProfile)
                .toolbar {
                    ToolbarItem(placement: .confirmationAction) {
                        Button(s.actionClose) { profile = false }
                    }
                }
            }
        }
    }

    private var accountMenu: some View {
        Menu {
            if let page = store.page, page.choices.count > 1 {
                Section(s.studentLabel) {
                    ForEach(page.choices, id: \.key) { choice in
                        Button {
                            Task { await store.select(choice.key) }
                        } label: {
                            Label(choice.name, systemImage: choice.key == page.selected ? "checkmark" : "person")
                        }.disabled(choice.key == page.selected)
                    }
                }
            }
            Button { profile = true } label: { Label(student.name, systemImage: "person") }
            if store.page != nil {
                Button { store.settings = true } label: { Label(s.actionSettings, systemImage: "gearshape") }
                Button(role: .destructive) { Task { await store.logout() } } label: {
                    Label(s.logoutAction, systemImage: "rectangle.portrait.and.arrow.right")
                }
            }
        } label: {
            Label(student.name, systemImage: "person.crop.circle").font(.title2)
        }
    }

    @ViewBuilder private func home(_ sections: [PreviewSection]) -> some View {
        let recent = Array(sections[0].rows.dropFirst(student.average == nil ? 0 : 1))
        Section {
            Button { profile = true } label: {
                HStack {
                    Image(systemName: "person.crop.circle.fill").font(.largeTitle).foregroundStyle(.tint)
                    VStack(alignment: .leading, spacing: 4) {
                        Text(student.name).font(.headline)
                        Text(student.classLabel).font(.subheadline)
                    }
                    Spacer()
                    Image(systemName: "chevron.right").font(.caption)
                }.frame(minHeight: 48)
            }.buttonStyle(.plain)
            if let average = student.average {
                Button { tab = 1 } label: {
                    ViewThatFits(in: .horizontal) {
                        HStack {
                            Text(s.generalAverageEstimated)
                            Spacer()
                            Text(average).font(.title.bold().monospacedDigit())
                        }
                        VStack(alignment: .leading) {
                            Text(s.generalAverageEstimated)
                            Text(average).font(.title.bold())
                        }
                    }.frame(minHeight: 48)
                }
            } else if !simple {
                Text(s.generalAverageUnavailable)
            }
        }
        Section(s.todaysLessons) {
            TimelineView(.everyMinute) { _ in
                let day = student.day(offset: 0)
                Button { offset = 0; tab = 2 } label: {
                    VStack(alignment: .leading, spacing: 6) {
                        if day.stale { Label(s.timetableStale, systemImage: "clock.arrow.circlepath") }
                        if let lesson = day.focus {
                            AgendaRow(row: lesson)
                        } else {
                            Text(day.unavailable ? s.timetableDayUnavailable :
                                    (day.rows.isEmpty ? s.noLessonsTodayTitle : s.lessonsFinishedToday))
                        }
                    }.frame(maxWidth: .infinity, minHeight: 48, alignment: .leading)
                }.buttonStyle(.plain)
            }
        }
        Section(s.recentGrades) {
            rows(Array(recent.prefix(simple ? 3 : 5)), empty: s.noGradesTitle)
            Button(s.allMarks) { tab = 1 }
        }
        if !simple {
            Section(s.homeworkPreview) {
                rows(Array(sections[4].rows.prefix(2)), empty: s.noHomeworkTitle)
                Button(s.allHomework) { tab = 4 }
            }
        }
        Button { tab = 3 } label: {
            Label(s.absencesLabel(simpleMode: simple), systemImage: "person.badge.minus")
        }
    }

    @ViewBuilder private var timetable: some View {
        Section {
            HStack {
                Button { offset -= 1 } label: {
                    Label(s.prevDay, systemImage: "chevron.left").labelStyle(.iconOnly)
                        .frame(width: 48, height: 48)
                }
                Spacer()
                Button(s.today) { offset = 0 }.frame(minHeight: 48)
                Spacer()
                Button { offset += 1 } label: {
                    Label(s.nextDay, systemImage: "chevron.right").labelStyle(.iconOnly)
                        .frame(width: 48, height: 48)
                }.accessibilityIdentifier("schedule_next")
            }.buttonStyle(.borderless)
        }
        TimelineView(.everyMinute) { _ in
            let day = student.day(offset: offset)
            VStack(alignment: .leading, spacing: 14) {
                Text(day.date).font(.headline).accessibilityIdentifier("schedule_date")
                if day.stale { Label(s.timetableStale, systemImage: "clock.arrow.circlepath").font(.footnote) }
                if day.unavailable {
                    Text(s.timetableDayUnavailable)
                    Text(s.timetableDayUnavailableDesc).font(.footnote)
                } else if day.rows.isEmpty {
                    Text(s.noLessonsTitle)
                } else {
                    let lessons = day.rows
                    ForEach(lessons.indices, id: \.self) { index in
                        Divider()
                        AgendaRow(row: lessons[index])
                    }
                }
            }.padding(.vertical, 6)
        }
    }

    @ViewBuilder private var absences: some View {
        let periods = student.absencePeriods
        let selection = Binding<Int>(
            get: { period ?? (student.semester == 2 ? 1 : 0) },
            set: { period = $0 }
        )
        let current = periods[selection.wrappedValue]
        let records = current.rows
        Section {
            Picker(s.tabAbsences, selection: selection) {
                Text(s.semester1).tag(0)
                Text(s.semester2).tag(1)
            }.pickerStyle(.segmented)
            LabeledContent(s.absTotal, value: String(current.total)).font(.headline)
            LabeledContent(s.absExcused, value: String(current.excused))
            LabeledContent(s.absUnexcused, value: String(current.unexcused))
            if !records.isEmpty {
                Picker(s.tabAbsences, selection: $grouped) {
                    Text(s.absChronological).tag(false)
                    Text(s.absBySubject).tag(true)
                }
            }
        }
        if grouped && !records.isEmpty {
            let groups = Dictionary(grouping: records, by: \.title)
            ForEach(groups.keys.sorted(), id: \.self) { name in
                Section(name) { rows(groups[name] ?? [], empty: s.absencesNoDetailsTitle) }
            }
        } else {
            rows(records, empty: current.total > 0 ? s.absencesNoDetailsTitle : s.noAbsencesTitle)
        }
    }

    @ViewBuilder private func rows(_ values: [PreviewRow], empty: String) -> some View {
        if values.isEmpty { Text(empty) }
        ForEach(values.indices, id: \.self) { index in
            let row = values[index]
            Group {
                if row.opensSubject {
                    Button { detail = Subject(row: row) } label: {
                        HStack {
                            AgendaRow(row: row).foregroundStyle(.primary)
                            Image(systemName: "chevron.right").font(.caption).accessibilityHidden(true)
                        }.contentShape(Rectangle())
                    }
                    .accessibilityIdentifier("subject_card_\(row.title)")
                } else {
                    AgendaRow(row: row)
                }
            }
        }
    }
}

private struct AgendaRow: View {
    let row: PreviewRow
    @AppStorage("contrast") private var contrast = false
    @Environment(\.colorSchemeContrast) private var systemContrast

    var body: some View {
        VStack(alignment: .leading, spacing: 5) {
            Text(row.title).font(.headline)
            if !row.detail.isEmpty { Text(row.detail).font(.body.monospacedDigit()) }
            if let caption = row.caption, !caption.isEmpty {
                Text(caption).font(.subheadline)
                    .foregroundColor(contrast || systemContrast == .increased ? .primary : .secondary)
            }
        }
        .frame(maxWidth: .infinity, minHeight: 48, alignment: .leading)
        .padding(.vertical, 4)
        .accessibilityElement(children: .combine)
    }
}
