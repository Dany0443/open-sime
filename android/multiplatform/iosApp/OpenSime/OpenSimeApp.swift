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
        List {
            ForEach(student.sections, id: \.title) { section in
                Section(section.title) {
                    ForEach(section.rows.indices, id: \.self) { index in
                        let row = section.rows[index]
                        VStack(alignment: .leading) {
                            Text(row.title).font(.headline)
                            Text(row.detail).foregroundStyle(.secondary)
                        }
                        .accessibilityElement(children: .combine)
                    }
                }
            }
        }
        .navigationTitle(student.name)
        .navigationBarTitleDisplayMode(.inline)
        .toolbar { ToolbarItem(placement: .bottomBar) { Text(title).font(.caption) } }
    }
}
