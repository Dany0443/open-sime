import SwiftUI
import OpenSimeShared

struct NativeAgenda: View {
    let student: PreviewStudent
    var close: (() -> Void)?
    @EnvironmentObject private var store: AgendaStore
    @Environment(\.dynamicTypeSize) private var size
    @ScaledMetric(relativeTo: .largeTitle) private var homeAverageSize: CGFloat = 44
    @State private var tab = 0
    @State private var profile = false
    @State private var detail: Subject?
    @State private var offset: Int32 = 0
    @State private var period: Int?

    private struct Subject: Identifiable {
        let row: PreviewRow
        var id: String { row.title }
    }

    private var s: AppStrings { store.labels }

    var body: some View {
        let sections = student.sections
        let titles = sections.map(\.title)
        VStack(spacing: 0) {
            HStack(spacing: 12) {
                Text(titles[tab])
                    .font(.largeTitle.bold())
                    .accessibilityAddTraits(.isHeader)
                    .accessibilityIdentifier("agenda_title")
                Spacer(minLength: 0)
                accountMenu
            }
            .frame(maxWidth: 680)
            .padding(.horizontal, Sime.inset).padding(.vertical, 6)
            TabView(selection: $tab) {
                ForEach(sections.indices, id: \.self) { index in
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
                    .modifier(TabEntrance())
                    .background(Sime.canvas.ignoresSafeArea())
                    .refreshable {
                        if let key = store.page?.selected { await store.select(key) }
                    }
                    .tabItem {
                        Label(titles[index], systemImage: sections[index].symbol)
                            .environment(\.symbolVariants, tab == index ? .fill : .none)
                    }
                    .tag(index)
                }
            }
        }
        .background(Sime.canvas.ignoresSafeArea())
        .sheet(item: $detail) { subject in
            NavigationStack {
                SubjectList(name: subject.row.title, details: subject.row.subjectRows, s: s)
                    .scrollContentBackground(.hidden).background(Sime.canvas)
                    .navigationBarTitleDisplayMode(.inline)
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
                        Button(s.actionClose) { profile = false }.accessibilityIdentifier("close_profile")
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
            Button { profile = true } label: { Label(s.tabProfileShort, systemImage: "person") }
                .accessibilityIdentifier("open_profile")
            if store.page != nil {
                Button { store.settings = true } label: { Label(s.actionSettings, systemImage: "gearshape") }
                Button(role: .destructive) { Task { await store.logout() } } label: {
                    Label(s.logoutAction, systemImage: "rectangle.portrait.and.arrow.right")
                }
            }
            if let close {
                Button(action: close) { Label(s.actionClose, systemImage: "xmark") }
                    .accessibilityIdentifier("sample_close")
            }
        } label: {
            Monogram(name: student.name)
                .frame(width: 48, height: 48)
                .contentShape(Circle())
        }
        .menuIndicator(.hidden)
        .accessibilityLabel(s.tabProfileShort)
        .accessibilityIdentifier("profile_menu")
    }

    @ViewBuilder private func home(_ sections: [PreviewSection]) -> some View {
        let recent = student.recent
        let layout = size.isAccessibilitySize ? AnyLayout(VStackLayout(spacing: Sime.gap))
                                              : AnyLayout(HStackLayout(alignment: .top, spacing: Sime.gap))
        TimelineView(.everyMinute) { _ in
            let day = student.day(offset: 0)
            Button { offset = day.tomorrow == nil ? 0 : 1; tab = 2 } label: {
                SchoolDayCard(day: day, s: s)
            }.buttonStyle(.plain).accessibilityIdentifier("today_lessons")
        }
        if let value = student.average {
            Button { tab = 1 } label: {
                HStack(spacing: 12) {
                    VStack(alignment: .leading, spacing: 4) {
                        Text(s.generalAverage).font(.headline)
                        Text(value).font(.system(size: homeAverageSize, weight: .bold, design: .rounded).monospacedDigit())
                    }
                    Spacer(minLength: 0)
                    if !size.isAccessibilitySize {
                        Image(systemName: "chart.bar.fill").font(.title)
                            .frame(width: 56, height: 56)
                            .background(Sime.canvas.opacity(0.16), in: Circle())
                    }
                    Image(systemName: "chevron.right").font(.subheadline.bold())
                }.foregroundStyle(Sime.canvas).padding(4).panel(Sime.accent)
            }.buttonStyle(.plain).accessibilityIdentifier("home_average")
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
                       recent.first?.title ?? s.noGradesYetShort, mark: recent.first?.badges.first)
            }
        }.buttonStyle(.plain)

        heading(s.recentGrades, action: s.allMarks) { tab = 1 }
        if recent.isEmpty {
            EmptyPanel(symbol: "graduationcap", title: s.noGradesTitle, message: s.noGradesSub)
        } else {
            let preview = Array(recent.prefix(5))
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
        heading(s.homeworkPreview, action: s.allHomework) { tab = 4 }
        assignments(sections[4].rows)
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
                        _ value: String, _ subtitle: String, mark: GradeBadge? = nil) -> some View {
        VStack(alignment: .leading, spacing: 7) {
            Label(title, systemImage: icon).font(.subheadline.weight(.semibold)).foregroundStyle(color)
            if let mark {
                GradeToken(mark: mark, s: s, prominent: true)
            } else {
                Text(value).font(.system(.largeTitle, design: .rounded).bold().monospacedDigit()).frame(minHeight: 46)
            }
            Text(subtitle).font(.footnote).foregroundStyle(Sime.muted).lineLimit(2, reservesSpace: true)
        }.panel()
    }

    private var average: some View {
        HStack(spacing: 12) {
            Image(systemName: "chart.bar.fill").foregroundStyle(Sime.accent)
                .frame(width: 42, height: 42).background(Sime.tint, in: Circle())
            Text(student.average == nil ? s.generalAverageUnavailable : s.generalAverage)
                .font(.subheadline.weight(.semibold))
            Spacer(minLength: 0)
            if let value = student.average {
                Text(value).font(.system(.title, design: .rounded).bold().monospacedDigit())
                    .foregroundStyle(Sime.accent)
            }
        }.panel()
    }

    @ViewBuilder private func grades(_ values: [PreviewRow]) -> some View {
        average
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
                    .accessibilityIdentifier("assignment_\(index)")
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
            Text(s.absBySubject).font(.title3.bold()).accessibilityAddTraits(.isHeader)
                .accessibilityIdentifier("absence_groups")
            ForEach(current.groups, id: \.title) { subject in
                let group = subject.rows
                DisclosureGroup {
                    attendance(group, showSubject: false)
                } label: {
                    HStack {
                        Text(subject.title).font(.headline)
                        Spacer()
                        Text(String(group.count)).font(.headline.monospacedDigit()).foregroundStyle(Sime.accent)
                    }.frame(minHeight: 48)
                }.panel()
            }
            Text(s.absChronological).font(.title3.bold()).padding(.top, 10)
                .accessibilityAddTraits(.isHeader).accessibilityIdentifier("absence_history")
            attendance(records, showSubject: true).panel()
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

private struct TabEntrance: ViewModifier {
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var visible = false

    func body(content: Content) -> some View {
        content
            .opacity(visible || reduceMotion ? 1 : 0.82)
            .offset(y: visible || reduceMotion ? 0 : 5)
            .onAppear {
                withAnimation(reduceMotion ? nil : .easeOut(duration: 0.16)) { visible = true }
            }
            .onDisappear { visible = false }
    }
}

private struct SubjectList: View {
    let name: String
    let details: [PreviewRow]
    @Environment(\.dynamicTypeSize) private var size
    @ScaledMetric(relativeTo: .largeTitle) private var averageSize: CGFloat = 42
    let s: AppStrings

    var body: some View {
        let groups = Dictionary(grouping: details, by: \.title)
        let teacher = groups[s.subjectTeacherLabel]?.first
        let average = groups[s.subjectAverageEstimate]?.first
        let periods = [s.semester1Marks, s.semester2Marks, s.unknownSemesterMarks]
        let layout = size.isAccessibilitySize ? AnyLayout(VStackLayout(alignment: .leading, spacing: 12))
                                              : AnyLayout(HStackLayout(alignment: .center, spacing: 18))
        List {
            Section {
                VStack(alignment: .leading, spacing: 16) {
                    Text(name).font(.title.bold()).accessibilityAddTraits(.isHeader)
                    if teacher != nil || average != nil {
                        layout {
                            if let average {
                                VStack(alignment: .leading, spacing: 2) {
                                    Text(s.subjectAverageTitle).font(.subheadline.weight(.medium))
                                    Text(average.detail)
                                        .font(.system(size: averageSize, weight: .bold, design: .rounded).monospacedDigit())
                                        .foregroundStyle(Sime.accent).accessibilityIdentifier("subject_average")
                                }.layoutPriority(1)
                            }
                            if let teacher {
                                VStack(alignment: .leading, spacing: 6) {
                                    Label(s.subjectTeacherLabel, systemImage: "person.fill")
                                        .font(.caption).foregroundStyle(Sime.muted)
                                    Text(verbatim: teacher.detail).font(.headline).accessibilityIdentifier("subject_teacher")
                                }
                            }
                        }
                    }
                }.padding(.vertical, 6)
            }.listRowBackground(Sime.tint)
            ForEach(periods, id: \.self) { period in
                if let marks = groups[period] {
                    Section(period) {
                        GradeTable(marks: marks, s: s)
                    }
                }
            }
            if !periods.contains(where: { groups[$0] != nil }) { Text(s.noGradesYetShort) }
            if let records = groups[s.subjectAbsencesLabel] {
                Section(s.subjectAbsencesLabel) {
                    ForEach(records.indices, id: \.self) { index in
                        let row = records[index]
                        if let status = row.caption {
                            LabeledContent(row.detail, value: status)
                        } else {
                            Text(row.detail).font(.subheadline.weight(.medium))
                        }
                    }
                }
            }
            if let tasks = groups[s.subjectHomeworkLabel] {
                Section(s.subjectHomeworkLabel) {
                    ForEach(tasks.indices, id: \.self) { index in
                        let item = tasks[index]
                        VStack(alignment: .leading, spacing: 4) {
                            Text(item.detail)
                            if let date = item.caption, !date.isEmpty {
                                Text(s.formatShortDate(isoDate: date)).font(.caption).foregroundStyle(Sime.muted)
                            }
                        }
                    }
                }
            }
            if groups[s.subjectSavedDataStale] != nil { Text(s.subjectSavedDataStale) }
        }
    }
}

private struct GradeTable: View {
    let marks: [PreviewRow]
    let s: AppStrings
    @State private var selected: Int?

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            MarkFlow {
                ForEach(marks.indices, id: \.self) { index in
                    if let mark = marks[index].badges.first {
                        let hasTopic = !(marks[index].caption ?? "").isEmpty
                        let chip = VStack(spacing: 5) {
                            GradeToken(mark: mark, s: s)
                            HStack(spacing: 2) {
                                Text(mark.date)
                                if hasTopic {
                                    Image(systemName: selected == index ? "chevron.up" : "chevron.down")
                                        .font(.caption2.bold())
                                }
                            }.font(.caption2.weight(.medium)).foregroundStyle(Sime.muted)
                        }
                        .frame(minWidth: 48).padding(.vertical, 4)
                        .background(selected == index ? Sime.tint : Color.clear, in: RoundedRectangle(cornerRadius: 12))
                        .contentShape(Rectangle())
                        if hasTopic {
                            Button { selected = selected == index ? nil : index } label: { chip }
                                .buttonStyle(.plain)
                        } else {
                            chip.accessibilityElement(children: .combine)
                        }
                    }
                }
            }
            .accessibilityElement(children: .contain)
            .accessibilityIdentifier("grade_table")
            if let selected, marks.indices.contains(selected), let topic = marks[selected].caption {
                Divider()
                Text(topic).font(.subheadline).padding(.vertical, 4)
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
