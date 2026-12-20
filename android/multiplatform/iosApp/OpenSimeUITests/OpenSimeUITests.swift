import XCTest

final class OpenSimeUITests: XCTestCase {
    func testEachStudentOpensTheirOwnMathDetails() {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchArguments = ["-AppleLanguages", "(en)", "-AppleLocale", "en_US"]
        app.launch()

        func openStudent(_ key: String, teacher: String, otherTeacher: String) {
            let student = app.buttons["student.\(key)"]
            XCTAssertTrue(student.waitForExistence(timeout: 15))
            student.tap()

            let tabs = app.tabBars.buttons
            XCTAssertTrue(tabs["Grades"].waitForExistence(timeout: 5))
            for tab in ["Home", "Grades", "Timetable", "Absences", "Homework"] {
                XCTAssertTrue(tabs[tab].exists)
            }
            tabs["Grades"].tap()
            let math = app.buttons["subject.Matematica"]
            XCTAssertTrue(math.waitForExistence(timeout: 5))
            math.tap()

            let elements = app.descendants(matching: .any)
            let expected = elements.matching(NSPredicate(format: "label CONTAINS %@", teacher))
            let unexpected = elements.matching(NSPredicate(format: "label CONTAINS %@", otherTeacher))
            XCTAssertTrue(expected.firstMatch.waitForExistence(timeout: 5))
            XCTAssertFalse(unexpected.firstMatch.exists)
        }

        openStudent("sample-student-7a", teacher: "Prof. Exemplu Rusu", otherTeacher: "Prof. Exemplu Bălan")
        app.navigationBars.buttons.firstMatch.tap()
        XCTAssertTrue(app.tabBars.firstMatch.waitForExistence(timeout: 5))
        app.navigationBars.buttons.firstMatch.tap()
        openStudent("sample-student-11r", teacher: "Prof. Exemplu Bălan", otherTeacher: "Prof. Exemplu Rusu")
    }
}
