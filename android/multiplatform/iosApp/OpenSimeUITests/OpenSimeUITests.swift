import XCTest

final class OpenSimeUITests: XCTestCase {
    // Capture only the empty onboarding flow and the bundled offline students.
    private func preview(_ name: String, in app: XCUIApplication) {
        #if targetEnvironment(simulator)
        let image = XCTAttachment(screenshot: app.screenshot())
        image.name = "SimePreview-\(name)-\(Int(app.frame.width))"
        image.lifetime = .keepAlways
        add(image)
        #endif
    }

    func testRestorationDoesNotExposeLoginOrWelcome() {
        let app = XCUIApplication()
        app.launchArguments = ["-HoldStartup", "-onboarded", "YES"]
        app.launch()
        XCTAssertTrue(app.staticTexts["startup_title"].waitForExistence(timeout: 10))
        XCTAssertFalse(app.buttons["auth_submit_btn"].exists)
        XCTAssertFalse(app.buttons["onboarding_action_next"].exists)
        preview("startup", in: app)
    }

    func testOnboardingReachesLoginAndRejectsEmptyInput() {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchArguments = ["-onboarded", "NO", "-signedOut", "NO"]
        app.launch()
        func control(_ id: String) -> XCUIElement {
            let element = app.descendants(matching: .any).matching(identifier: id).firstMatch
            XCTAssertTrue(element.waitForExistence(timeout: 15))
            return element
        }
        let next = control("onboarding_action_next")
        preview("welcome", in: app)
        next.tap()
        let start = control("onboarding_action_continue")
        preview("intro", in: app)
        start.tap()
        XCTAssertLessThan(control("auth_role_PARENT").frame.midX, control("auth_role_STUDENT").frame.midX)
        XCTAssertTrue(control("auth_role_PARENT").isSelected)
        _ = control("remember_me")
        preview("login", in: app)
        let submit = control("auth_submit_btn")
        if !submit.isHittable { app.swipeUp() }
        submit.tap()
        _ = control("auth_error_banner")
    }

    func testRomanianDarkHome() {
        let app = XCUIApplication()
        app.launchArguments = ["-OfflineSamples", "-language", "ro", "-theme", "DARK"]
        app.launch()
        let student = app.buttons["student.sample-student-11r"]
        XCTAssertTrue(student.waitForExistence(timeout: 15))
        student.tap()
        XCTAssertTrue(app.buttons["today_lessons"].waitForExistence(timeout: 10))
        preview("dark", in: app)
    }

    func testNativeNavigationPerformance() throws {
        guard #available(iOS 26.0, *) else { throw XCTSkip("Hitch metrics require iOS 26") }
        let app = XCUIApplication()
        app.launchArguments = ["-OfflineSamples", "-language", "en"]
        app.launch()
        let student = app.buttons["student.sample-student-7a"]
        XCTAssertTrue(student.waitForExistence(timeout: 15))
        student.tap()
        let tabs = app.tabBars.buttons
        XCTAssertTrue(tabs["Grades"].waitForExistence(timeout: 10))
        let options = XCTMeasureOptions()
        options.iterationCount = 3
        measure(metrics: [XCTHitchMetric(application: app)], options: options) {
            tabs["Grades"].tap()
            app.swipeUp()
            app.swipeDown()
            tabs["Timetable"].tap()
            tabs["Absences"].tap()
            tabs["Homework"].tap()
            tabs["Home"].tap()
        }
    }

    func testEachStudentOpensTheirOwnMathDetails() {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchArguments = ["-OfflineSamples", "-language", "en", "-AppleLanguages", "(en)", "-AppleLocale", "en_US"]
        app.launch()

        func openStudent(_ key: String, teacher: String, otherTeacher: String) {
            let student = app.buttons["student.\(key)"]
            XCTAssertTrue(student.waitForExistence(timeout: 15))
            student.tap()

            let elements = app.descendants(matching: .any)
            let tabs = app.tabBars.buttons
            for title in ["Home", "Grades", "Timetable", "Absences", "Homework"] {
                XCTAssertTrue(tabs[title].waitForExistence(timeout: 10))
            }
            func checkHeader(_ label: String) {
                let title = app.staticTexts["agenda_title"]
                let menu = app.buttons["profile_menu"]
                XCTAssertTrue(title.waitForExistence(timeout: 5))
                XCTAssertTrue(menu.waitForExistence(timeout: 5))
                XCTAssertEqual(title.label, label)
                XCTAssertLessThan(title.frame.maxX, menu.frame.minX)
                XCTAssertEqual(title.frame.midY, menu.frame.midY, accuracy: 2)
            }
            checkHeader("Home")
            XCTAssertTrue(app.buttons["today_lessons"].waitForExistence(timeout: 5))
            if key == "sample-student-7a" {
                XCTAssertTrue(app.buttons["home_average"].exists)
                preview("home", in: app)
                let lastTask = elements.matching(identifier: "assignment_2").firstMatch
                for _ in 0..<6 {
                    if lastTask.exists && lastTask.isHittable { break }
                    app.swipeUp()
                }
                XCTAssertTrue(lastTask.isHittable)
                preview("tasks", in: app)
            }
            tabs["Timetable"].tap()
            let date = app.staticTexts["schedule_date"]
            XCTAssertTrue(date.waitForExistence(timeout: 5))
            if key == "sample-student-7a" { preview("timetable", in: app) }
            checkHeader("Timetable")
            let today = date.label
            app.buttons["schedule_next"].tap()
            let tomorrow = date.label
            XCTAssertNotEqual(today, tomorrow)
            tabs["Homework"].tap()
            if key == "sample-student-7a" {
                preview("homework", in: app)
                tabs["Absences"].tap()
                let groups = app.staticTexts["absence_groups"]
                let history = app.staticTexts["absence_history"]
                XCTAssertTrue(groups.waitForExistence(timeout: 5))
                XCTAssertFalse(app.buttons["By subject"].exists)
                preview("absences", in: app)
                if !history.exists || !history.isHittable { app.swipeUp() }
                XCTAssertTrue(history.waitForExistence(timeout: 5))
                preview("history", in: app)
            }
            tabs["Timetable"].tap()
            XCTAssertEqual(date.label, tomorrow)
            tabs["Grades"].tap()
            let math = app.buttons["subject_card_Matematica"]
            XCTAssertTrue(math.waitForExistence(timeout: 5))
            checkHeader("Grades")
            if key == "sample-student-7a" { preview("grades", in: app) }
            math.tap()

            XCTAssertTrue(app.buttons["subject_details_close"].waitForExistence(timeout: 5))
            let teacherName = app.staticTexts["subject_teacher"]
            XCTAssertTrue(teacherName.waitForExistence(timeout: 5))
            XCTAssertEqual(teacherName.label, teacher)
            let average = app.staticTexts["subject_average"]
            XCTAssertTrue(average.exists)
            XCTAssertLessThan(average.frame.midX, teacherName.frame.midX)
            XCTAssertTrue(elements.matching(identifier: "grade_table").firstMatch.exists)
            XCTAssertFalse(app.staticTexts["Estimate"].exists)
            if key == "sample-student-7a" { preview("subject", in: app) }
            let unexpected = elements.matching(NSPredicate(format: "label CONTAINS %@", otherTeacher))
            XCTAssertFalse(unexpected.firstMatch.exists)
        }

        openStudent("sample-student-7a", teacher: "Prof. Exemplu Rusu", otherTeacher: "Prof. Exemplu Bălan")
        let elements = app.descendants(matching: .any)
        elements.matching(identifier: "subject_details_close").firstMatch.tap()
        XCTAssertTrue(app.tabBars.buttons["Grades"].waitForExistence(timeout: 5))
        app.buttons["profile_menu"].tap()
        app.buttons["open_profile"].tap()
        XCTAssertTrue(app.buttons["close_profile"].waitForExistence(timeout: 5))
        app.buttons["close_profile"].tap()
        app.buttons["profile_menu"].tap()
        app.buttons["sample_close"].tap()
        openStudent("sample-student-11r", teacher: "Prof. Exemplu Bălan", otherTeacher: "Prof. Exemplu Rusu")
    }
}
