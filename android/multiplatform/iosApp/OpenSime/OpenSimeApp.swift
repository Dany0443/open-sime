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
                        StudentAgenda(student: student)
                            .navigationTitle(student.name)
                            .navigationBarTitleDisplayMode(.inline)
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

private struct StudentAgenda: UIViewControllerRepresentable {
    let student: PreviewStudent

    func makeUIViewController(context: Context) -> UIViewController {
        AgendaControllerKt.sampleController(
            language: Locale.current.language.languageCode?.identifier ?? "ro",
            studentKey: student.studentKey
        )
    }

    func updateUIViewController(_ controller: UIViewController, context: Context) {}
}
