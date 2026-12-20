import XCTest

final class OpenSimeUITests: XCTestCase {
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
        control("onboarding_action_next").tap()
        control("onboarding_action_continue").tap()
        XCTAssertLessThan(control("auth_role_PARENT").frame.midX, control("auth_role_STUDENT").frame.midX)
        let submit = control("auth_submit_btn")
        if !submit.isHittable { app.swipeUp() }
        submit.tap()
        _ = control("auth_error_banner")
    }

    func testNativeNavigationPerformance() throws {
        guard #available(iOS 26.0, *) else { throw XCTSkip("Hitch metrics require iOS 26") }
        let app = XCUIApplication()
        app.launchArguments = ["-OfflineSamples", "-language", "en", "-simple", "NO"]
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
        app.launchArguments = ["-OfflineSamples", "-language", "en", "-simple", "NO", "-AppleLanguages", "(en)", "-AppleLocale", "en_US"]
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
            tabs["Timetable"].tap()
            let date = app.staticTexts["schedule_date"]
            XCTAssertTrue(date.waitForExistence(timeout: 5))
            let today = date.label
            app.buttons["schedule_next"].tap()
            let tomorrow = date.label
            XCTAssertNotEqual(today, tomorrow)
            tabs["Homework"].tap()
            tabs["Timetable"].tap()
            XCTAssertEqual(date.label, tomorrow)
            tabs["Grades"].tap()
            let math = app.buttons["subject_card_Matematica"]
            XCTAssertTrue(math.waitForExistence(timeout: 5))
            math.tap()

            XCTAssertTrue(app.buttons["subject_details_close"].waitForExistence(timeout: 5))
            let teacherName = app.staticTexts["subject_teacher"]
            XCTAssertTrue(teacherName.waitForExistence(timeout: 5))
            XCTAssertEqual(teacherName.label, teacher)
            let unexpected = elements.matching(NSPredicate(format: "label CONTAINS %@", otherTeacher))
            XCTAssertFalse(unexpected.firstMatch.exists)
        }

        openStudent("sample-student-7a", teacher: "Prof. Exemplu Rusu", otherTeacher: "Prof. Exemplu Bălan")
        let elements = app.descendants(matching: .any)
        elements.matching(identifier: "subject_details_close").firstMatch.tap()
        XCTAssertTrue(app.tabBars.buttons["Grades"].waitForExistence(timeout: 5))
        app.buttons["sample_close"].tap()
        openStudent("sample-student-11r", teacher: "Prof. Exemplu Bălan", otherTeacher: "Prof. Exemplu Rusu")
    }
}
