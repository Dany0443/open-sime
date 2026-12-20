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

    func testEachStudentOpensTheirOwnMathDetails() {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchArguments = ["-OfflineSamples", "-AppleLanguages", "(en)", "-AppleLocale", "en_US"]
        app.launch()

        func openStudent(_ key: String, teacher: String, otherTeacher: String) {
            let student = app.buttons["student.\(key)"]
            XCTAssertTrue(student.waitForExistence(timeout: 15))
            student.tap()

            let elements = app.descendants(matching: .any)
            for route in ["home", "marks", "timetable", "absences", "homework"] {
                XCTAssertTrue(elements.matching(identifier: "nav_item_\(route)").firstMatch.waitForExistence(timeout: 10))
            }
            elements.matching(identifier: "nav_item_marks").firstMatch.tap()
            let math = elements.matching(identifier: "subject_card_Matematica").firstMatch
            XCTAssertTrue(math.waitForExistence(timeout: 5))
            math.tap()

            let expected = elements.matching(NSPredicate(format: "label CONTAINS %@", teacher))
            let unexpected = elements.matching(NSPredicate(format: "label CONTAINS %@", otherTeacher))
            XCTAssertTrue(expected.firstMatch.waitForExistence(timeout: 5))
            XCTAssertFalse(unexpected.firstMatch.exists)
        }

        openStudent("sample-student-7a", teacher: "Prof. Exemplu Rusu", otherTeacher: "Prof. Exemplu Bălan")
        let elements = app.descendants(matching: .any)
        elements.matching(identifier: "subject_details_close").firstMatch.tap()
        XCTAssertTrue(elements.matching(identifier: "nav_item_marks").firstMatch.waitForExistence(timeout: 5))
        app.navigationBars.buttons.firstMatch.tap()
        openStudent("sample-student-11r", teacher: "Prof. Exemplu Bălan", otherTeacher: "Prof. Exemplu Rusu")
    }
}
