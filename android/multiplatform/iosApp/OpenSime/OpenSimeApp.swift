import Foundation
import SwiftUI
import OpenSimeShared

@main
struct OpenSimeApp: App {
    private let agenda = PreviewAgenda(language: Locale.current.language.languageCode?.identifier ?? "ro")

    var body: some Scene {
        WindowGroup {
            NavigationStack {
                List(agenda.students, id: \.studentKey) { student in
                    NavigationLink {
                        StudentAgenda(student: student, title: agenda.title)
                    } label: {
                        VStack(alignment: .leading) {
                            Text(student.name).font(.headline)
                            Text(student.classLabel).foregroundStyle(.secondary)
                        }
                        .frame(minHeight: 48)
                    }
                    .accessibilityIdentifier("student.\(student.studentKey)")
                }
                .navigationTitle(agenda.title)
            }
        }
    }
}

private struct StudentAgenda: View {
    let student: PreviewStudent
    let title: String

    var body: some View {
        TabView {
            ForEach(student.sections, id: \.title) { section in
                List(section.rows.indices, id: \.self) { index in
                    let row = section.rows[index]
                    if row.subjectRows.isEmpty {
                        AgendaRow(row: row)
                    } else {
                        NavigationLink {
                            List(row.subjectRows.indices, id: \.self) { subjectIndex in
                                AgendaRow(row: row.subjectRows[subjectIndex])
                            }
                            .navigationTitle(row.title)
                        } label: {
                            AgendaRow(row: row)
                        }
                        .accessibilityIdentifier("subject.\(row.title)")
                    }
                }
                .tabItem { Label(section.title, systemImage: section.symbol) }
            }
        }
        .navigationTitle(student.name)
        .navigationBarTitleDisplayMode(.inline)
        .toolbar { ToolbarItem(placement: .navigationBarTrailing) { Text(title).font(.caption) } }
    }
}

private struct AgendaRow: View {
    let row: PreviewRow

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(row.title).font(.headline)
            Text(row.detail)
            if let caption = row.caption {
                Text(caption).font(.subheadline).foregroundStyle(.secondary)
            }
        }
        .frame(minHeight: 48)
        .accessibilityElement(children: .combine)
    }
}
