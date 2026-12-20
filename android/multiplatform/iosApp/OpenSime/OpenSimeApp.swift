import Foundation
import SwiftUI
import OpenSimeShared

@main
struct OpenSimeApp: App {
    var body: some Scene {
        WindowGroup {
            #if DEBUG
            if ProcessInfo.processInfo.arguments.contains("-OfflineSamples") {
                SampleList()
            } else {
                LiveAgenda().ignoresSafeArea()
            }
            #else
            LiveAgenda().ignoresSafeArea()
            #endif
        }
    }
}

private struct LiveAgenda: UIViewControllerRepresentable {
    func makeUIViewController(context: Context) -> UIViewController {
        MobileControllerKt.mobileController(
            language: Locale.current.language.languageCode?.identifier ?? "ro",
            services: PortalServices()
        )
    }

    func updateUIViewController(_ controller: UIViewController, context: Context) {}
}

#if DEBUG
private struct SampleList: View {
    private let agenda = PreviewAgenda(language: Locale.current.language.languageCode?.identifier ?? "ro")

    var body: some View {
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
#endif
