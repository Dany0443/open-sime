import SwiftUI
import OpenSimeShared

@main
struct OpenSimeApp: App {
    var body: some Scene {
        WindowGroup { MobileRoot() }
    }
}

@MainActor
final class AgendaStore: ObservableObject {
    enum Route { case welcome, login, signedOut }

    private let session = NativeSession(services: PortalServices())
    private let defaults = UserDefaults.standard
    @Published var route: Route = .welcome
    @Published private(set) var page: NativePage?
    @Published private(set) var labels: AppStrings
    @Published private(set) var busy = false
    @Published var error: String?
    @Published var settings = false
    private var started = false
    private(set) var language: String
    var languages: [AppLanguage] { ["ro", "ru", "en"].map { session.strings(language: $0).language } }

    init() {
        let preferred = UserDefaults.standard.string(forKey: "language")
            ?? Locale.current.language.languageCode?.identifier ?? "ro"
        let strings = session.strings(language: preferred)
        labels = strings
        language = strings.language.code
    }

    func start() async {
        guard !started else { return }
        started = true
        if defaults.bool(forKey: "signedOut") {
            await logout()
        } else if defaults.bool(forKey: "onboarded") {
            route = .login
            await load { session.restore(language: language, completion: $0) }
        }
    }

    func login(username: String, password: String, student: Bool, remember: Bool) async {
        guard !username.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty, !password.isEmpty else {
            error = labels.loginRequired
            return
        }
        let account = StoredAccount(username: username, password: password, student: student)
        await load { session.login(account: account, remember: remember, language: language, completion: $0) }
    }

    func select(_ key: String) async {
        await load { session.select(key: key, language: language, completion: $0) }
    }

    func changeLanguage(_ code: String) async {
        guard !busy, language != code else { return }
        language = code
        defaults.set(code, forKey: "language")
        labels = session.strings(language: code)
        error = nil
        if page != nil { await load { session.relabel(language: code, completion: $0) } }
    }

    func logout() async {
        guard !busy else { return }
        defaults.set(true, forKey: "signedOut")
        settings = false
        page = nil
        route = .signedOut
        await load { session.logout(language: language, completion: $0) }
    }

    private func load(_ operation: (@escaping @Sendable (NativeResult) -> Void) -> Void) async {
        guard !busy else { return }
        busy = true
        error = nil
        defer { busy = false }
        let result: NativeResult = await withCheckedContinuation { continuation in
            operation { continuation.resume(returning: $0) }
        }
        if result.page != nil {
            defaults.set(false, forKey: "signedOut")
        } else if page != nil {
            route = .login
        }
        page = result.page
        error = result.message
    }
}

private struct MobileRoot: View {
    @StateObject private var store = AgendaStore()
    @AppStorage("theme") private var theme = "SYSTEM"
    @AppStorage("motion") private var reduceMotion = false
    @AppStorage("contrast") private var contrast = false
    @Environment(\.accessibilityReduceMotion) private var systemMotion

    var body: some View {
        Group {
            #if DEBUG
            if ProcessInfo.processInfo.arguments.contains("-OfflineSamples") {
                Samples()
            } else {
                live
            }
            #else
            live
            #endif
        }
        .sheet(isPresented: $store.settings) { Preferences() }
        .environmentObject(store)
        .preferredColorScheme(theme == "SYSTEM" ? nil : (theme == "DARK" ? .dark : .light))
        .fontWeight(contrast ? .medium : nil)
        .transaction { transaction in
            if reduceMotion || systemMotion { transaction.disablesAnimations = true }
        }
    }

    private var live: some View {
        Group {
            if let page = store.page {
                NativeAgenda(student: page.student)
                    .id(page.student.studentKey)
            } else {
                NavigationStack {
                    Group {
                        switch store.route {
                        case .welcome: Welcome()
                        case .signedOut: Welcome(signedOut: true)
                        case .login: SignIn()
                        }
                    }
                    .toolbar {
                        ToolbarItem(placement: .navigationBarTrailing) {
                            Button { store.settings = true } label: {
                                Label(store.labels.actionSettings, systemImage: "gearshape")
                            }
                        }
                    }
                }
            }
        }
        .disabled(store.busy)
        .overlay {
            if store.busy {
                ProgressView().padding(24).background(.regularMaterial, in: RoundedRectangle(cornerRadius: 18))
            }
        }
        .task { await store.start() }
        .alert(store.error ?? "", isPresented: Binding(
            get: { store.error != nil && (store.page != nil || store.route == .signedOut) },
            set: { if !$0 { store.error = nil } }
        )) { Button(store.labels.actionClose, role: .cancel) {} }
    }
}

private struct Welcome: View {
    @EnvironmentObject private var store: AgendaStore
    @State private var second = false
    var signedOut = false

    var body: some View {
        let s = store.labels
        ScrollView {
            VStack(alignment: .leading, spacing: 22) {
                Image(systemName: second ? "calendar" : "book.fill")
                    .font(.system(size: 58)).foregroundStyle(.tint).accessibilityHidden(true)
                Text(signedOut ? s.signedOutHeroTitle : (second ? s.onboardingPage2Title : s.onboardingTitle))
                    .font(.largeTitle.bold())
                Text(signedOut ? s.signedOutHeroSubtitle : (second ? s.onboardingPage2Subtitle : s.onboardingSubtitle))
                    .font(.title3)
                if second {
                    Label(s.onboardingPointAgenda, systemImage: "graduationcap")
                    Label(s.onboardingPointPortal, systemImage: "network")
                    Label(s.onboardingPointSecurity, systemImage: "lock.shield")
                } else if signedOut {
                    Label(s.signedOutNoticeTitle, systemImage: "lock.shield").font(.headline)
                    Text(s.signedOutNoticeDesc)
                } else {
                    Label(s.onboardingFeatureDirectTitle, systemImage: "network")
                    Label(s.onboardingFeaturePrivacyTitle, systemImage: "lock.shield")
                    Label(s.onboardingFeatureCleanTitle, systemImage: "rectangle.stack")
                }
                Link(s.onboardingGithubLabel, destination: URL(string: "https://github.com/Dany0443/open-sime")!)
            }.frame(maxWidth: .infinity, alignment: .leading).padding(24)
        }
        .safeAreaInset(edge: .bottom) {
            VStack {
                Button {
                    if signedOut || second {
                        UserDefaults.standard.set(true, forKey: "onboarded")
                        store.route = .login
                    } else {
                        second = true
                    }
                } label: {
                    Text(signedOut ? s.signedOutActionSignIn : (second ? s.onboardingActionContinue : s.onboardingActionNext))
                        .frame(maxWidth: .infinity, minHeight: 32)
                }
                .buttonStyle(.borderedProminent).controlSize(.large)
                .accessibilityIdentifier(second ? "onboarding_action_continue" : "onboarding_action_next")
                if signedOut {
                    Button(s.onboardingActionStart) { store.route = .welcome }
                }
            }.padding().background(.bar)
        }
    }
}

private struct SignIn: View {
    @EnvironmentObject private var store: AgendaStore
    @State private var student = false
    @State private var remember = true
    @State private var username = ""
    @State private var password = ""
    @State private var visible = false

    var body: some View {
        let s = store.labels
        Form {
            Section {
                HStack {
                    role(s.roleParent, isStudent: false)
                    role(s.roleStudent, isStudent: true)
                }
                TextField(s.usernameLabel, text: $username)
                    .textContentType(.username).textInputAutocapitalization(.never).autocorrectionDisabled()
                HStack {
                    Group {
                        if visible { TextField(s.passwordLabel, text: $password) }
                        else { SecureField(s.passwordLabel, text: $password) }
                    }.textContentType(.password).textInputAutocapitalization(.never).autocorrectionDisabled()
                    Button { visible.toggle() } label: {
                        Label(visible ? s.hidePassword : s.showPassword, systemImage: visible ? "eye.slash" : "eye")
                            .labelStyle(.iconOnly).frame(width: 48, height: 48)
                    }.buttonStyle(.borderless)
                }
                Toggle(s.rememberMeLabel, isOn: $remember)
            } header: { Text(s.authLead).textCase(nil) } footer: { Text(s.rememberMeDesc) }
            if let error = store.error {
                Label(error, systemImage: "exclamationmark.circle")
                    .accessibilityIdentifier("auth_error_banner")
            }
            Button {
                Task { await store.login(username: username, password: password, student: student, remember: remember) }
            } label: {
                Text(s.loginSubmit).font(.headline).frame(maxWidth: .infinity, minHeight: 32)
            }
            .accessibilityIdentifier("auth_submit_btn")
            .buttonStyle(.borderedProminent).controlSize(.large)
            .listRowInsets(EdgeInsets()).listRowBackground(Color.clear)
        }
        .navigationTitle(s.authTitle)
        .scrollDismissesKeyboard(.interactively)
        .toolbar {
            ToolbarItem(placement: .navigationBarLeading) {
                Button {
                    store.error = nil
                    store.route = .signedOut
                } label: { Label(s.actionClose, systemImage: "chevron.left") }
            }
        }
    }

    private func role(_ text: String, isStudent: Bool) -> some View {
        Button { student = isStudent } label: {
            Label(text, systemImage: student == isStudent ? "checkmark.circle.fill" : "circle")
                .frame(maxWidth: .infinity, minHeight: 48)
        }
        .buttonStyle(.borderless)
        .accessibilityAddTraits(student == isStudent ? .isSelected : [])
        .accessibilityIdentifier(isStudent ? "auth_role_STUDENT" : "auth_role_PARENT")
    }
}

private struct Preferences: View {
    @EnvironmentObject private var store: AgendaStore
    @AppStorage("theme") private var theme = "SYSTEM"
    @AppStorage("simple") private var simple = false
    @AppStorage("contrast") private var contrast = false
    @AppStorage("motion") private var motion = false

    var body: some View {
        let s = store.labels
        NavigationStack {
            Form {
                Picker(s.settingsLangTitle, selection: Binding(
                    get: { store.language },
                    set: { code in Task { await store.changeLanguage(code) } }
                )) {
                    ForEach(store.languages, id: \.code) { language in
                        Text(language.nativeLabel).tag(language.code)
                    }
                }
                Picker(s.settingsThemeTitle, selection: $theme) {
                    Text(s.settingsThemeSystem).tag("SYSTEM")
                    Text(s.settingsThemeLight).tag("LIGHT")
                    Text(s.settingsThemeDark).tag("DARK")
                }
                Section(s.settingsA11yTitle) {
                    Toggle(s.simpleModeTitle, isOn: $simple)
                    Toggle(s.contrastTitle, isOn: $contrast)
                    Toggle(s.reduceMotionTitle, isOn: $motion)
                }
                if store.page != nil {
                    Button(s.logoutAction, role: .destructive) { Task { await store.logout() } }
                }
            }
            .disabled(store.busy)
            .navigationTitle(s.settingsTitle)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button(s.actionClose) { store.settings = false }
                }
            }
        }
    }
}

#if DEBUG
private struct Samples: View {
    @State private var selected: PreviewStudent?
    @State private var samples = PreviewAgenda(language: "en")

    var body: some View {
        if let student = selected {
            NativeAgenda(student: student, close: { selected = nil }).id(student.studentKey)
        } else {
            NavigationStack {
                List(samples.students, id: \.studentKey) { student in
                    Button { selected = student } label: {
                        VStack(alignment: .leading) {
                            Text(student.name).font(.headline)
                            Text(student.classLabel).foregroundStyle(.secondary)
                        }.frame(minHeight: 48)
                    }.accessibilityIdentifier("student.\(student.studentKey)")
                }.navigationTitle(samples.title)
            }
        }
    }
}
#endif
