import SwiftUI
import OpenSimeShared

struct NativeAgenda: View {
    let student: PreviewStudent
    var close: (() -> Void)?
    @EnvironmentObject private var store: AgendaStore
    @AppStorage("simple") private var simple = false
    @Environment(\.dynamicTypeSize) private var size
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
                    ScrollView {
                        LazyVStack(alignment: .leading, spacing: Sime.gap) {
                            switch index {
                            case 0: home(sections)
                            case 1: grades(sections[1].rows)
                            case 2: Schedule(student: student, s: s, offset: $offset)
                            case 3: absences
                            default: assignments(sections[4].rows)
                            }
                        }
                        .frame(maxWidth: 680)
                        .padding(.horizontal, Sime.inset).padding(.vertical, 12)
                        .frame(maxWidth: .infinity)
                    }
                    .background(Sime.canvas.ignoresSafeArea())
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
                SubjectList(details: subject.row.subjectRows, s: s)
                .scrollContentBackground(.hidden).background(Sime.canvas)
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
                    let profileRows = student.profile
                    let teachers = student.teachers
                    Section(student.name) {
                        if profileRows.isEmpty { Text(s.subjectDataUnavailable) }
                        ForEach(profileRows.indices, id: \.self) { index in
                            AgendaRow(row: profileRows[index])
                        }
                    }
                    Section(s.teachersSection) {
                        if teachers.isEmpty { Text(s.noTeachersTitle) }
                        ForEach(teachers.indices, id: \.self) { index in
                            AgendaRow(row: teachers[index])
                        }
                    }
                }
                .scrollContentBackground(.hidden).background(Sime.canvas)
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
            HStack(spacing: 8) {
                VStack(alignment: .trailing, spacing: 1) {
                    Text(student.name).font(.subheadline.weight(.semibold)).foregroundStyle(Color.primary)
                    if !student.classLabel.isEmpty {
                        Text(student.classLabel).font(.caption).foregroundStyle(Sime.muted)
                    }
                }.lineLimit(1)
                Monogram(name: student.name)
            }.frame(minHeight: 48)
        }
    }

    @ViewBuilder private func home(_ sections: [PreviewSection]) -> some View {
        let recent = student.recent
        let layout = size.isAccessibilitySize ? AnyLayout(VStackLayout(spacing: Sime.gap))
                                              : AnyLayout(HStackLayout(alignment: .top, spacing: Sime.gap))
        TimelineView(.everyMinute) { _ in
            Button { offset = 0; tab = 2 } label: {
                SchoolDayCard(day: student.day(offset: 0), s: s)
            }.buttonStyle(.plain).accessibilityIdentifier("today_lessons")
        }
        if student.average != nil {
            Button { tab = 1 } label: { average }.buttonStyle(.plain)
        }
        layout {
            Button { tab = 3 } label: {
                metric(s.tabAbsences, "person.badge.minus", Sime.ochre,
                       String(student.absenceTotal), s.inThisSchoolYear)
            }
            Button {
                if let last = recent.first, last.opensSubject { detail = Subject(row: last) }
                else { tab = 1 }
            } label: {
                metric(s.lastGrade, "star.fill", Sime.forest, recent.first?.detail ?? "—",
                       recent.first?.title ?? s.noGradesYetShort)
            }
        }.buttonStyle(.plain)

        heading(s.recentGrades, action: s.allMarks) { tab = 1 }
        if recent.isEmpty {
            EmptyPanel(symbol: "graduationcap", title: s.noGradesTitle, message: s.noGradesSub)
        } else {
            let preview = Array(recent.prefix(simple ? 3 : 5))
            VStack(spacing: 10) {
                ForEach(preview.indices, id: \.self) { index in
                    let row = preview[index]
                    if index > 0 { Divider() }
                    Button { detail = Subject(row: row) } label: {
                        GradeLine(row: row, s: s)
                    }.buttonStyle(.plain).disabled(!row.opensSubject)
                }
            }.panel()
        }
        if !simple {
            heading(s.homeworkPreview, action: s.allHomework) { tab = 4 }
            assignments(Array(sections[4].rows.prefix(2)))
        }
    }

    private func heading(_ title: String, action: String, go: @escaping () -> Void) -> some View {
        HStack {
            Text(title).font(.title3.bold()).accessibilityAddTraits(.isHeader)
            Spacer(minLength: 4)
            Button(action: go) {
                Image(systemName: "chevron.right.circle.fill").font(.title2).symbolRenderingMode(.hierarchical)
                    .frame(width: 48, height: 48)
            }.accessibilityLabel(action)
        }.padding(.bottom, -8)
    }

    private func metric(_ title: String, _ icon: String, _ color: Color,
                        _ value: String, _ subtitle: String) -> some View {
        VStack(alignment: .leading, spacing: 7) {
            Label(title, systemImage: icon).font(.subheadline.weight(.semibold)).foregroundStyle(color)
            Text(value).font(.system(.largeTitle, design: .rounded).bold().monospacedDigit())
            Text(subtitle).font(.footnote).foregroundStyle(Sime.muted).lineLimit(2, reservesSpace: true)
        }.panel()
    }

    private var average: some View {
        HStack(spacing: 12) {
            Image(systemName: "chart.bar.fill").foregroundStyle(Sime.accent)
                .frame(width: 42, height: 42).background(Sime.tint, in: Circle())
            Text(student.average == nil ? s.generalAverageUnavailable : s.generalAverageEstimated)
                .font(.subheadline.weight(.semibold))
            Spacer(minLength: 0)
            if let value = student.average {
                Text(value).font(.system(.title, design: .rounded).bold().monospacedDigit())
                    .foregroundStyle(Sime.accent)
            }
        }.panel()
    }

    @ViewBuilder private func grades(_ values: [PreviewRow]) -> some View {
        if student.average != nil || !simple { average }
        if values.isEmpty {
            EmptyPanel(symbol: "graduationcap", title: s.noDisciplinesTitle, message: s.noDisciplinesSub)
        } else {
            if student.semester == 1 || student.semester == 2 {
                Text(student.semester == 1 ? s.semester1 : s.semester2)
                    .font(.title3.bold()).padding(.top, 6).accessibilityAddTraits(.isHeader)
            }
            ForEach(values.indices, id: \.self) { index in
                let row = values[index]
                Button { detail = Subject(row: row) } label: {
                    VStack(alignment: .leading, spacing: 12) {
                        HStack {
                            Text(row.title).font(.headline)
                            Spacer(minLength: 0)
                            if row.opensSubject {
                                Image(systemName: "chevron.right").font(.caption.bold()).foregroundStyle(Sime.muted)
                            }
                        }
                        let badges = row.badges
                        if badges.isEmpty {
                            Text(row.detail).font(.subheadline).foregroundStyle(Sime.muted)
                        } else {
                            MarkFlow {
                                ForEach(badges.indices, id: \.self) { number in
                                    GradeToken(mark: badges[number], s: s)
                                }
                            }
                        }
                    }.panel()
                }
                .accessibilityIdentifier("subject_card_\(row.title)")
                .buttonStyle(.plain).disabled(!row.opensSubject)
            }
        }
    }

    @ViewBuilder private func assignments(_ values: [PreviewRow]) -> some View {
        if values.isEmpty {
            EmptyPanel(symbol: "checkmark.circle", title: s.noHomeworkTitle, message: s.noHomeworkListSub)
        }
        ForEach(values.indices, id: \.self) { index in
            let task = values[index]
            VStack(alignment: .leading, spacing: 10) {
                HStack(alignment: .top) {
                    Text(task.title).font(.headline)
                    Spacer()
                    if let date = task.caption {
                        Label(s.formatShortDate(isoDate: date), systemImage: "calendar")
                            .font(.caption.bold()).foregroundStyle(Sime.accent)
                            .padding(.horizontal, 10).padding(.vertical, 6).background(Sime.tint, in: Capsule())
                    }
                }
                Text(task.detail).font(.body).textSelection(.enabled)
            }.panel()
        }
    }

    @ViewBuilder private var absences: some View {
        let selection = Binding<Int>(
            get: { period ?? (student.semester == 2 ? 1 : 0) },
            set: { period = $0 }
        )
        let current = student.absencePeriods[selection.wrappedValue]
        let records = current.rows
        Picker(s.tabAbsences, selection: selection) {
            Text(s.semester1).tag(0)
            Text(s.semester2).tag(1)
        }.pickerStyle(.segmented).frame(minHeight: 48)
        let layout = size.isAccessibilitySize ? AnyLayout(VStackLayout(spacing: 12)) : AnyLayout(HStackLayout(spacing: 4))
        layout {
            count(s.absTotal, current.total, Sime.accent)
            count(s.absExcused, current.excused, Sime.forest)
            count(s.absUnexcused, current.unexcused, Sime.rose)
        }.panel()
        if records.isEmpty {
            EmptyPanel(symbol: "calendar.badge.checkmark",
                       title: current.total > 0 ? s.absencesNoDetailsTitle : s.noAbsencesTitle)
        } else {
            Picker(s.tabAbsences, selection: $grouped) {
                Text(s.absChronological).tag(false)
                Text(s.absBySubject).tag(true)
            }.pickerStyle(.segmented).frame(minHeight: 48)
            if grouped {
                let groups = Dictionary(grouping: records, by: \.title)
                ForEach(groups.keys.sorted(), id: \.self) { name in
                    let group = groups[name] ?? []
                    DisclosureGroup {
                        attendance(group, showSubject: false)
                    } label: {
                        HStack {
                            Text(name).font(.headline)
                            Spacer()
                            Text(String(group.count)).font(.headline.monospacedDigit()).foregroundStyle(Sime.accent)
                        }.frame(minHeight: 48)
                    }.panel()
                }
            } else {
                attendance(records, showSubject: true).panel()
            }
        }
    }

    private func count(_ label: String, _ value: Int32, _ color: Color) -> some View {
        VStack(spacing: 4) {
            Text(String(value)).font(.system(.title, design: .rounded).bold()).foregroundStyle(color)
            Text(label).font(.caption.weight(.medium)).multilineTextAlignment(.center)
        }.frame(maxWidth: .infinity).accessibilityElement(children: .combine)
    }

    private func attendance(_ records: [PreviewRow], showSubject: Bool) -> some View {
        VStack(spacing: 12) {
            ForEach(records.indices, id: \.self) { index in
                let row = records[index]
                if index > 0 { Divider() }
                HStack {
                    VStack(alignment: .leading, spacing: 4) {
                        if showSubject { Text(row.title).font(.headline) }
                        Text(s.formatShortDate(isoDate: row.detail)).font(.subheadline).foregroundStyle(Sime.muted)
                    }
                    Spacer()
                    if let status = row.caption {
                        let excused = status == s.absStatusExcused
                        let unknown = status == s.subjectUnknownStatus
                        Label(status, systemImage: unknown ? "questionmark.circle" :
                                (excused ? "checkmark.circle.fill" : "minus.circle.fill"))
                            .font(.caption.bold()).foregroundStyle(unknown ? Sime.muted : (excused ? Sime.forest : Sime.rose))
                    }
                }.frame(minHeight: 48).accessibilityElement(children: .combine)
            }
        }
    }
}

private struct SubjectList: View {
    let details: [PreviewRow]
    let s: AppStrings

    var body: some View {
        let groups = Dictionary(grouping: details, by: \.title)
        let headings = details.reduce(into: [String]()) { titles, item in
            if !titles.contains(item.title) { titles.append(item.title) }
        }
        List {
            if details.isEmpty { Text(s.subjectNoRelatedData) }
            ForEach(headings, id: \.self) { heading in
                let items = groups[heading] ?? []
                Section(heading) {
                    ForEach(items.indices, id: \.self) { position in
                        let item = items[position]
                        if heading == s.subjectTeacherLabel {
                            Text(verbatim: item.detail).font(.headline).accessibilityIdentifier("subject_teacher")
                        } else if heading == s.subjectAverageEstimate {
                            Text(item.detail).font(.system(.title, design: .rounded).bold().monospacedDigit())
                                .foregroundStyle(Sime.accent).accessibilityIdentifier("subject_estimate")
                        } else if let mark = item.badges.first {
                            HStack(spacing: 14) {
                                GradeToken(mark: mark, s: s, prominent: true)
                                Text(item.caption ?? "").font(.subheadline)
                            }.accessibilityElement(children: .combine)
                        } else if !item.detail.isEmpty {
                            VStack(alignment: .leading, spacing: 4) {
                                Text(item.detail)
                                if let caption = item.caption, !caption.isEmpty {
                                    Text(caption).font(.subheadline).foregroundStyle(Sime.muted)
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

private struct AgendaRow: View {
    let row: PreviewRow

    var body: some View {
        VStack(alignment: .leading, spacing: 5) {
            Text(row.title).font(.headline)
            if !row.detail.isEmpty { Text(row.detail).font(.body.monospacedDigit()) }
            if let caption = row.caption, !caption.isEmpty {
                Text(caption).font(.subheadline)
                    .foregroundStyle(Sime.muted)
            }
        }
        .frame(maxWidth: .infinity, minHeight: 48, alignment: .leading)
        .padding(.vertical, 4)
        .accessibilityElement(children: .combine)
    }
}
