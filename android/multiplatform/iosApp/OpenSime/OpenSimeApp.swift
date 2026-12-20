import SwiftUI
import OpenSimeShared

@main
struct OpenSimeApp: App {
    init() {
        // iOS 26 already provides a moving selection background.
        if #unavailable(iOS 26.0) {
            let appearance = UITabBarAppearance()
            appearance.configureWithDefaultBackground()
            let item = appearance.stackedLayoutAppearance
            item.normal.iconColor = UIColor(Sime.muted)
            item.normal.titleTextAttributes = [.foregroundColor: UIColor(Sime.muted)]
            item.selected.iconColor = UIColor(Sime.accent)
            item.selected.titleTextAttributes = [
                .foregroundColor: UIColor(Sime.accent),
                .font: UIFont.systemFont(ofSize: 11, weight: .semibold)
            ]
            let renderer = UIGraphicsImageRenderer(size: CGSize(width: 58, height: 49))
            appearance.selectionIndicatorImage = renderer.image { _ in
                UIColor(Sime.accent).withAlphaComponent(0.12).setFill()
                UIBezierPath(roundedRect: CGRect(x: 3, y: 2, width: 52, height: 30), cornerRadius: 15).fill()
            }.withRenderingMode(.alwaysOriginal)
            UITabBar.appearance().standardAppearance = appearance
            UITabBar.appearance().scrollEdgeAppearance = appearance
        }
    }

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
    @Published private(set) var starting = true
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
        defer { starting = false }
        if defaults.bool(forKey: "signedOut") {
            await logout()
        } else if defaults.bool(forKey: "onboarded") {
            await load { session.restore(language: language, completion: $0) }
            if page == nil { route = .login }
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
        .tint(Sime.accent)
        .preferredColorScheme(theme == "SYSTEM" ? nil : (theme == "DARK" ? .dark : .light))
        .fontWeight(contrast ? .medium : nil)
        .transaction { transaction in
            if systemMotion { transaction.disablesAnimations = true }
        }
    }

    private var live: some View {
        Group {
            if store.starting {
                VStack(spacing: 20) {
                    BrandMark(size: 96)
                    Text(store.labels.appTitle).font(.largeTitle.bold())
                        .accessibilityIdentifier("startup_title")
                    ProgressView().tint(Sime.accent)
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .background(Sime.canvas.ignoresSafeArea())
            } else if let page = store.page {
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
            if store.busy && !store.starting {
                ProgressView().padding(24).background(.regularMaterial, in: RoundedRectangle(cornerRadius: 18))
            }
        }
        .task {
            #if DEBUG
            if ProcessInfo.processInfo.arguments.contains("-HoldStartup") { return }
            #endif
            await store.start()
        }
        .alert(store.error ?? "", isPresented: Binding(
            get: { store.error != nil && (store.page != nil || store.route == .signedOut) },
            set: { if !$0 { store.error = nil } }
        )) { Button(store.labels.actionClose, role: .cancel) {} }
    }
}

private struct BrandMark: View {
    let size: CGFloat

    var body: some View {
        ZStack {
            Circle().fill(Sime.tint).frame(width: size * 0.85, height: size * 0.85)
            ForEach(0..<12, id: \.self) { step in
                Circle().fill(Sime.tint).frame(width: size * 0.31, height: size * 0.31)
                    .offset(y: -size * 0.345)
                    .rotationEffect(.degrees(Double(step) * 30))
            }
            Text("OS").font(.system(size: size * 0.36, weight: .heavy, design: .rounded))
                .foregroundStyle(Sime.ink)
        }
        .frame(width: size, height: size).accessibilityHidden(true)
    }
}

private struct Welcome: View {
    @EnvironmentObject private var store: AgendaStore
    @State private var second = false
    var signedOut = false

    var body: some View {
        let s = store.labels
        GeometryReader { bounds in
            ScrollView {
                VStack(spacing: 16) {
                    Spacer(minLength: 12)
                    if second {
                        HStack(alignment: .bottom, spacing: 12) {
                            feature("clock", s.tabTimetable)
                            feature("star.fill", s.tabMarks, featured: true)
                            feature("calendar.badge.minus", s.tabAbsences)
                        }.padding(.bottom, 18)
                    } else {
                        BrandMark(size: 128).padding(.bottom, 16)
                        if !signedOut {
                            Text(s.onboardingBadge).font(.subheadline.weight(.semibold)).foregroundStyle(Sime.accent)
                        }
                    }
                    Text(signedOut ? s.signedOutHeroTitle : (second ? s.onboardingPage2Title : s.onboardingTitle))
                        .font(.largeTitle.bold()).accessibilityAddTraits(.isHeader)
                    Text(signedOut ? s.signedOutHeroSubtitle : (second ? s.compactOnboardingSubtitle : s.onboardingSubtitle))
                        .font(.body).foregroundStyle(Sime.muted)
                    if signedOut {
                        Label(s.signedOutNoticeTitle, systemImage: "lock.shield").font(.headline)
                        Text(s.signedOutNoticeDesc).font(.subheadline)
                    }
                    Spacer(minLength: 24)
                }
                .multilineTextAlignment(.center).frame(maxWidth: 480, minHeight: bounds.size.height)
                .padding(.horizontal, 24).frame(maxWidth: .infinity)
            }
        }
        .safeAreaInset(edge: .bottom) {
            VStack(spacing: 18) {
                if !signedOut {
                    HStack(spacing: 6) {
                        ForEach([false, true], id: \.self) { page in
                            Capsule().fill(page == second ? Sime.accent : Sime.muted.opacity(0.3))
                                .frame(width: page == second ? 24 : 8, height: 8)
                        }
                    }.accessibilityHidden(true)
                }
                Button {
                    if signedOut || second {
                        UserDefaults.standard.set(true, forKey: "onboarded")
                        store.route = .login
                    } else {
                        second = true
                    }
                } label: {
                    Text(signedOut ? s.signedOutActionSignIn : (second ? s.onboardingActionStart : s.onboardingActionNext))
                        .pageButton()
                }
                .accessibilityIdentifier(second ? "onboarding_action_continue" : "onboarding_action_next")
                if signedOut { Button(s.onboardingActionStart) { store.route = .welcome } }
            }.frame(maxWidth: 480).padding(20)
        }
        .background(Sime.canvas.ignoresSafeArea())
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            ToolbarItem(placement: .navigationBarLeading) {
                if second {
                    Button { second = false } label: { Image(systemName: "chevron.left") }
                } else {
                    Link(destination: URL(string: "https://github.com/Dany0443/open-sime")!) {
                        Label(s.onboardingGithubLabel, systemImage: "chevron.left.forwardslash.chevron.right")
                    }
                }
            }
        }
    }

    private func feature(_ symbol: String, _ title: String, featured: Bool = false) -> some View {
        VStack(spacing: 10) {
            Image(systemName: symbol).font(.title)
                .foregroundStyle(featured ? Sime.ochre : Sime.ink)
                .frame(width: featured ? 88 : 72, height: featured ? 88 : 72)
                .background(featured ? Sime.ochre.opacity(0.15) : Sime.tint,
                            in: RoundedRectangle(cornerRadius: featured ? 26 : 36))
                .accessibilityHidden(true)
            Text(title).font(.caption.weight(.semibold))
        }.frame(maxWidth: .infinity)
    }
}

private struct SignIn: View {
    @EnvironmentObject private var store: AgendaStore
    @State private var student = false
    @State private var remember = true
    @State private var username = ""
    @State private var password = ""
    @State private var visible = false
    @FocusState private var passwordFocused: Bool

    var body: some View {
        let s = store.labels
        ScrollView {
            VStack(alignment: .leading, spacing: 18) {
                BrandMark(size: 64)
                VStack(alignment: .leading, spacing: 6) {
                    Text(s.authTitle).font(.largeTitle.bold()).accessibilityAddTraits(.isHeader)
                    Text(s.authLead).foregroundStyle(Sime.muted)
                }
                HStack(spacing: 0) {
                    role(s.roleParent, isStudent: false)
                    role(s.roleStudent, isStudent: true)
                }.padding(4).background(Sime.tint, in: Capsule())

                VStack(spacing: 0) {
                    HStack(spacing: 12) {
                        Image(systemName: "person.fill").frame(width: 22).foregroundStyle(Sime.muted)
                        TextField(s.usernameLabel, text: $username, prompt: Text(s.usernameLabel).foregroundColor(Sime.muted))
                            .textContentType(.username).textInputAutocapitalization(.never).autocorrectionDisabled()
                            .submitLabel(.next).onSubmit { passwordFocused = true }
                    }.frame(minHeight: 56)
                    Divider().padding(.leading, 34)
                    HStack(spacing: 12) {
                        Image(systemName: "lock.fill").frame(width: 22).foregroundStyle(Sime.muted)
                        Group {
                            if visible { TextField(s.passwordLabel, text: $password, prompt: Text(s.passwordLabel).foregroundColor(Sime.muted)) }
                            else { SecureField(s.passwordLabel, text: $password, prompt: Text(s.passwordLabel).foregroundColor(Sime.muted)) }
                        }.textContentType(.password).textInputAutocapitalization(.never).autocorrectionDisabled()
                            .focused($passwordFocused).submitLabel(.go).onSubmit(submit)
                        Button { visible.toggle() } label: {
                            Label(visible ? s.hidePassword : s.showPassword, systemImage: visible ? "eye.slash" : "eye")
                                .labelStyle(.iconOnly).frame(width: 48, height: 48)
                        }
                    }.frame(minHeight: 56)
                }.padding(.vertical, -12).panel()

                Toggle(s.compactRememberMe, isOn: $remember).font(.body.weight(.medium))
                    .accessibilityIdentifier("remember_me")
                if let error = store.error {
                    Label(error, systemImage: "exclamationmark.circle.fill").foregroundStyle(Sime.rose)
                        .accessibilityIdentifier("auth_error_banner")
                }
                Button(action: submit) { Text(s.loginSubmit).pageButton() }
                    .accessibilityIdentifier("auth_submit_btn")
            }.frame(maxWidth: 480).padding(20).frame(maxWidth: .infinity)
        }
        .background(Sime.canvas.ignoresSafeArea())
        .navigationBarTitleDisplayMode(.inline)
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

    private func submit() {
        passwordFocused = false
        Task { await store.login(username: username, password: password, student: student, remember: remember) }
    }

    private func role(_ title: String, isStudent: Bool) -> some View {
        let selected = student == isStudent
        return Button { student = isStudent } label: {
            Label(title, systemImage: isStudent ? "graduationcap.fill" : "person.fill")
                .font(.subheadline.weight(selected ? .bold : .regular))
                .foregroundStyle(selected ? Sime.accent : Sime.ink)
                .frame(maxWidth: .infinity, minHeight: 48)
                .background(selected ? Sime.surface : Color.clear, in: Capsule()).contentShape(Capsule())
        }
        .accessibilityAddTraits(selected ? .isSelected : [])
        .accessibilityIdentifier(isStudent ? "auth_role_STUDENT" : "auth_role_PARENT")
    }
}

private struct Preferences: View {
    @EnvironmentObject private var store: AgendaStore
    @AppStorage("theme") private var theme = "SYSTEM"
    @AppStorage("contrast") private var contrast = false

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
                    Toggle(isOn: $contrast) {
                        Text(s.contrastTitle)
                        Text(s.contrastDesc).font(.caption).foregroundStyle(Sime.muted)
                    }
                }
                if store.page != nil {
                    Button(s.logoutAction, role: .destructive) { Task { await store.logout() } }
                }
            }
            .scrollContentBackground(.hidden)
            .background(Sime.canvas)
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
    @State private var samples = PreviewAgenda(language: UserDefaults.standard.string(forKey: "language") ?? "ro")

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
