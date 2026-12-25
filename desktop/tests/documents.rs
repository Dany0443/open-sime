use open_sime_desktop::{
    grades::{Grade, Period, Scale},
    portal::{
        Role,
        client::{
            CalendarDocuments, GradeDocuments, OverviewDocuments, PortalDocuments, ReportSource,
        },
        documents::Documents,
        login::{LoginError, parse_redirect},
    },
    timetable::CalendarRange,
};

macro_rules! fixture {
    ($name:literal) => {
        include_str!(concat!(
            "../../android/app/src/test/resources/fixtures/portal/",
            $name
        ))
    };
}

#[test]
fn login_documents_match_the_sanitized_portal_flow() {
    let docs = Documents;
    let entry = fixture!("public_entry_parent_and_student.html");
    assert!(
        docs.dialog_link(entry, Role::Parent)
            .unwrap()
            .contains("p101_user_type=1&cs=")
    );
    assert!(
        docs.dialog_link(entry, Role::Student)
            .unwrap()
            .contains("p101_user_type=2&cs=")
    );
    let (url, _) = docs
        .login_form(
            fixture!("login_dialog_valid.html"),
            Role::Parent,
            "synthetic",
            "password",
        )
        .unwrap();
    assert_eq!(url, "wwv_flow.accept");
    assert!(
        docs.login_form(
            fixture!("login_dialog_incomplete_missing_salt.html"),
            Role::Parent,
            "synthetic",
            "password"
        )
        .is_err()
    );
    let redirect = docs
        .redirect_field(fixture!("login_response_success.json"))
        .unwrap();
    assert_eq!(parse_redirect(&redirect).unwrap().session(), "999999");
    let redirect = docs
        .redirect_field(fixture!("login_response_rejected.json"))
        .unwrap();
    assert!(matches!(
        parse_redirect(&redirect),
        Err(LoginError::Rejected)
    ));
}

#[test]
fn timetable_selects_the_calendar_identifier_from_a_multi_widget_dashboard() {
    let split_scripts = fixture!("dashboard_student_a_sanitized.html").replace(
        "<script>",
        r#"<script>apex.widget.report.init("other","unused",{"ajaxIdentifier":"OTHER_REGION"});</script><script>"#,
    );
    assert_eq!(
        Documents.calendar_fields(&split_scripts).unwrap().plugin,
        "AJAX_CAL_SANITIZED_1"
    );

    let dashboard = split_scripts.replace("</script><script>", "").replace(
        r#""ajaxIdentifier":"AJAX_CAL_SANITIZED_1""#,
        r#""ajaxIdentifier" : "AJAX_CAL_SANITIZED_1""#,
    );
    let fields = Documents.calendar_fields(&dashboard).unwrap();
    assert_eq!(fields.plugin, "AJAX_CAL_SANITIZED_1");
    assert_eq!(fields.raw_student, "ID_101");

    let without_calendar = dashboard.replace("apex.widget.fullCalendar(", "unused(");
    assert!(Documents.calendar_fields(&without_calendar).is_err());

    let missing_calendar_identifier = dashboard.replace(
        r#""ajaxIdentifier" : "AJAX_CAL_SANITIZED_1""#,
        r#""unrelatedKey":"UNUSED""#,
    );
    assert!(
        Documents
            .calendar_fields(&missing_calendar_identifier)
            .is_err()
    );

    let ambiguous = dashboard.replace(
        "</script>",
        r#"apex.widget.fullCalendar({"ajaxIdentifier":"SECOND_CALENDAR"});</script>"#,
    );
    assert!(Documents.calendar_fields(&ambiguous).is_err());
}

#[test]
fn report_plugin_accepts_whitespace_between_apex_arguments() {
    let html = fixture!("dashboard_student_a_sanitized.html").replace(
        r#"apex.widget.report.init("sem2","AJAX_SEM2_SANITIZED_1",{});"#,
        "apex.widget.report.init(\n \"sem2\",\n \"AJAX_SEM2_SANITIZED_1\", {});",
    );
    let [_, second] = Documents.semester_sources(&html);
    let Ok(ReportSource::Ajax(fields)) = second else {
        panic!("expected the second-semester report plugin");
    };
    assert_eq!(fields.raw_student, "ID_101");
    assert_eq!(fields.plugin, "AJAX_SEM2_SANITIZED_1");
}

#[test]
fn missing_ajax_fields_do_not_hide_the_inline_semester() {
    let html = fixture!("dashboard_student_a_sanitized.html")
        .replace("id=\"pSalt\"", "id=\"missing-salt\"");
    let [first, second] = Documents.semester_sources(&html);
    let Ok(ReportSource::Inline(subjects)) = first else {
        panic!("expected both inline marks to survive");
    };
    assert_eq!(subjects[0].marks.len(), 2);
    assert!(matches!(
        second,
        Err(open_sime_desktop::portal::SessionError::IncompleteDashboard)
    ));
}

#[test]
fn grades_find_androids_semester_region_and_apex_header_tokens() {
    let html = fixture!("dashboard_student_a_sanitized.html")
        .replace("id=\"SEMESTER_REG_1\"", "id=\"sem1\"")
        .replace("headers=\"DISCIPLINA\"", "headers=\"scope disciplina\"")
        .replace(
            "headers=\"LISTA_EVALUATION\"",
            "headers=\"scope lista_evaluation\"",
        );
    let [first, _] = Documents.semester_sources(&html);
    let Ok(ReportSource::Inline(subjects)) = first else {
        panic!("expected the inline first-semester report");
    };
    assert_eq!(subjects[0].label, "Matematica");
    assert_eq!(
        subjects[0]
            .marks
            .iter()
            .map(|mark| mark.label.as_str())
            .collect::<Vec<_>>(),
        ["8", "10"]
    );
}

#[test]
fn grades_find_prefixed_report_ids_without_confusing_semesters() {
    let html = fixture!("dashboard_student_a_sanitized.html")
        .replace(
            "id=\"SEMESTER_REG_1\"",
            "id=\"gradebook_semester_reg_1_panel\"",
        )
        .replace("headers=\"DISCIPLINA\"", "headers=\"col_DISCIPLINA\"")
        .replace(
            "headers=\"LISTA_EVALUATION\"",
            "headers=\"report_LISTA_EVALUATION\"",
        );
    let [first, second] = Documents.semester_sources(&html);
    let Ok(ReportSource::Inline(rows)) = first else {
        panic!("expected first-semester marks from the scoped report");
    };
    assert_eq!(rows[0].marks.len(), 2);
    assert!(
        rows[0]
            .marks
            .iter()
            .all(|mark| mark.period == Period::First)
    );
    assert!(matches!(second, Ok(ReportSource::Ajax(_))));

    let distinct_region = html.replace("semester_reg_1_panel", "semester_reg_10_panel");
    let [first, _] = Documents.semester_sources(&distinct_region);
    assert!(matches!(first, Ok(ReportSource::Ajax(_))));
}

#[test]
fn report_keeps_full_marks_with_decorated_apex_headers_and_an_average_only_subject() {
    let html = fixture!("report_sem1_marks_theses_qualifiers.html")
        .replace("headers=\"DISCIPLINA\"", "headers=\"report_DISCIPLINA_835\"")
        .replace(
            "headers=\"LISTA_EVALUATION\"",
            "headers=\"report_LISTA_EVALUATION_835\"",
        )
        .replace(
            "    <td headers=\"report_LISTA_EVALUATION_835\"><span title=\"25.10.2026\">25</span></td>\n    <td headers=\"MED_SEM\"></td>",
            "    <td headers=\"MED_SEM\">7,00</td>",
        );
    let subjects = Documents.report_rows(&html, Period::First).unwrap();
    assert_eq!(subjects.len(), 3);
    assert_eq!(subjects[0].marks.len(), 3);
    assert!(subjects[0].marks.iter().any(|mark| mark.thesis));
    assert_eq!(subjects[1].marks.len(), 2);
    assert_eq!(subjects[2].reported_average, Some(700));
    assert!(subjects[2].marks.is_empty());

    let averages_only = html
        .replace("LISTA_EVALUATION", "unrecognized")
        .replace("headers=\"TEZA\"", "headers=\"unrecognized\"");
    assert!(
        Documents
            .report_rows(&averages_only, Period::First)
            .is_err()
    );
}

#[test]
fn ajax_report_keeps_joined_grade_columns() {
    let html = include_str!("fixtures/report_ajax_joined_headers.html");
    let subjects = Documents.report_rows(html, Period::First).unwrap();
    assert_eq!(subjects.len(), 2);
    assert_eq!(subjects[0].label, "Disciplina A");
    assert_eq!(subjects[0].reported_average, Some(800));
    assert_eq!(
        subjects[0]
            .marks
            .iter()
            .map(|mark| (mark.label.as_str(), mark.period, mark.thesis))
            .collect::<Vec<_>>(),
        [
            ("8", Period::First, false),
            ("7", Period::First, false),
            ("9", Period::First, true)
        ]
    );
    assert_eq!(subjects[1].marks[0].label, "FB");

    let duplicate = html.replace(
        "<td headers=\"TEZASANITIZED\"></td>",
        "<td headers=\"LISTA_EVALUATIONEXTRA\">10</td>",
    );
    assert!(Documents.report_rows(&duplicate, Period::First).is_err());

    let second = html.replace("LISTA_EVALUATIONSANITIZED", "LISTA_EVALUATION2");
    assert!(Documents.report_rows(&second, Period::First).is_err());
}

#[test]
fn ajax_report_requires_a_report_marker_for_confirmed_empty() {
    let html = include_str!("fixtures/report_ajax_no_data.html");
    assert!(
        Documents
            .report_rows(html, Period::Second)
            .unwrap()
            .is_empty()
    );
    for incomplete in [
        "",
        "<!-- nodatafound -->",
        "<div>No data found</div>",
        "<table></table><span class=\"nodatafound\"></span>",
    ] {
        assert!(Documents.report_rows(incomplete, Period::Second).is_err());
    }
}

#[test]
fn report_does_not_guess_which_semester_a_numbered_header_belongs_to() {
    let html = fixture!("report_sem1_marks_theses_qualifiers.html")
        .replace("LISTA_EVALUATION", "report_LISTA_EVALUATION_2_835")
        .replace("TEZA", "TEZA_SEM2")
        .replace("MED_SEM", "MED_SEM2");
    assert!(Documents.report_rows(&html, Period::First).is_err());
    let subjects = Documents.report_rows(&html, Period::Second).unwrap();
    assert_eq!(subjects.len(), 3);
    assert_eq!(subjects[0].marks.len(), 3);
}

#[test]
fn grade_reports_keep_plain_groups_and_dates_embedded_in_thesis_titles() {
    let report = fixture!("report_sem1_marks_theses_qualifiers.html")
        .replace(
            r#"<span title="12.10.2026">8</span>, <span title="19.10.2026">10</span>"#,
            "7,50 8 10",
        )
        .replace(
            r#"title="15.11.2026" class="nota-teza""#,
            r#"title="Teză: 15.11.2026""#,
        );
    let subjects = Documents.report_rows(&report, Period::First).unwrap();
    let marks = &subjects[0].marks;
    assert_eq!(
        marks
            .iter()
            .map(|mark| mark.label.as_str())
            .collect::<Vec<_>>(),
        ["7,50", "8", "10", "9"]
    );
    assert!(matches!(marks[0].value, Grade::Numeric(750)));
    assert_eq!(marks[3].date, Some("2026-11-15".parse().unwrap()));
    assert!(marks[3].thesis);
}

#[test]
fn grades_keep_both_semesters_from_androids_combined_report_shape() {
    let html = fixture!("dashboard_student_a_sanitized.html")
        .replace("id=\"SEMESTER_REG_1\"", "id=\"combined-report\"")
        .replace("headers=\"LISTA_EVALUATION\"", "headers=\"LISTA_EVALUATION_1\"")
        .replace("<td headers=\"MED_SEM\">", "<td headers=\"LISTA_EVALUATION_2\"><span title=\"20.02.2027\">7</span></td><td headers=\"MED_SEM1\">");
    let html = html
        .replace("LISTA_EVALUATION_1", "report_SEM1_NOTE")
        .replace("LISTA_EVALUATION_2", "report_SEM2_NOTE");
    let expected = [
        (Period::First, &["8", "10"][..]),
        (Period::Second, &["7"][..]),
    ];
    for ((period, labels), source) in expected.into_iter().zip(Documents.semester_sources(&html)) {
        let Ok(ReportSource::Inline(subjects)) = source else {
            panic!("expected semester from the combined report");
        };
        let marks = &subjects[0].marks;
        assert_eq!(
            marks
                .iter()
                .map(|mark| mark.label.as_str())
                .collect::<Vec<_>>(),
            labels
        );
        assert!(marks.iter().all(|mark| mark.period == period));
        let ajax_subjects = Documents.report_rows(&html, period).unwrap();
        assert!(
            ajax_subjects[0]
                .marks
                .iter()
                .map(|mark| (mark.label.as_str(), mark.period))
                .eq(marks.iter().map(|mark| (mark.label.as_str(), mark.period)))
        );
    }
}

#[test]
fn dashboard_parsing_preserves_student_ownership_and_missing_reports() {
    let docs = Documents;
    let first = fixture!("dashboard_student_a_sanitized.html");
    let second = fixture!("dashboard_student_b_sanitized.html");
    assert_eq!(
        docs.dashboard(first).unwrap().current_navigation.as_deref(),
        Some("ID_501")
    );
    assert_eq!(
        docs.dashboard(second)
            .unwrap()
            .current_navigation
            .as_deref(),
        Some("ID_601")
    );
    assert_eq!(docs.calendar_fields(second).unwrap().raw_student, "ID_201");
    let first = docs.overview(first).unwrap();
    let second = docs.overview(second).unwrap();
    assert_eq!(first.data.profile.class_name.as_deref(), Some("10A"));
    assert_eq!(
        first.data.profile.enrollment_status.as_deref(),
        Some("Activ")
    );
    assert_eq!(
        first.data.profile.birth_date,
        Some("2010-01-01".parse().unwrap())
    );
    assert_eq!(
        second.data.profile.birth_date,
        Some("2013-01-01".parse().unwrap())
    );
    assert_ne!(
        first.data.profile.class_master,
        second.data.profile.class_master
    );
    assert!(first.data.profile.study_year.is_none());
    let a_grades = first.data.inline_grades[0].as_deref().unwrap();
    let b_grades = second.data.inline_grades[0].as_deref().unwrap();
    assert_eq!(a_grades[0].label, "Matematica");
    assert_eq!(a_grades[0].reported_average, Some(900));
    assert_eq!(b_grades[0].label, "Istoria");
    assert!(first.data.inline_grades[1].is_none());
    assert!(second.data.inline_grades[1].is_none());
    let recent = first.data.recent_grades.as_ref().unwrap();
    assert_eq!(recent.len(), 2);
    assert_eq!(recent[1].subject, "Educație fizică");
    assert!(matches!(recent[1].mark.value, Grade::Qualitative(_)));
    assert_eq!(recent[1].mark.date, Some("2026-10-19".parse().unwrap()));
    assert_eq!(
        first.data.homework.unwrap()[0].description,
        "Ex. 12 pag. 44"
    );
    let attendance = first.data.attendance.rows.unwrap();
    assert_eq!(attendance.len(), 2);
    assert_eq!(attendance[0].lesson_number, Some(2));
    assert_eq!(attendance[0].period, Period::First);
    assert_eq!(attendance[1].lesson_number, Some(3));
    assert!(second.data.attendance.rows.is_none());
}

#[test]
fn native_roster_ignores_unsafe_or_ambiguous_student_links() {
    let dashboard = fixture!("dashboard_student_a_sanitized.html");
    let child = "/ords/f?p=AGENDA:1:999999::NO::P1_ELEVE_ID:ID_601&amp;cs=CHECKSUM_SANITIZED";
    for invalid in [
        "https://example.invalid/ords/r/agenda/main/main-page?p1_eleve_id=ID_601&amp;cs=CHECKSUM_SANITIZED",
        "/ords/r/agenda/main/main-page?p1_eleve_id=ID_601",
        "/ords/r/agenda/main/main-page?p1_eleve_id=ID_601&amp;user_eleve_id=ID_701&amp;cs=CHECKSUM_SANITIZED",
    ] {
        assert!(dashboard.contains(child));
        let parsed = Documents
            .dashboard(&dashboard.replace(child, invalid))
            .unwrap();
        assert_eq!(parsed.current_navigation.as_deref(), Some("ID_501"));
        assert_eq!(parsed.navigation.len(), 1);
    }
}

#[test]
fn absence_details_do_not_assume_a_semester_from_the_calendar_date() {
    let raw = fixture!("dashboard_student_a_sanitized.html");
    // Keep both rows in October, but split the reported totals between terms.
    let body = raw
        .replace(
            "name=\"P1_TOTAL_ABSENCES1\" value=\"2\"",
            "name=\"P1_TOTAL_ABSENCES1\" value=\"1\"",
        )
        .replace(
            "name=\"P1_TOTAL_ABSENCES2\" value=\"0\"",
            "name=\"P1_TOTAL_ABSENCES2\" value=\"1\"",
        );
    let overview = Documents.overview(&body).unwrap().data;
    let rows = overview.attendance.rows.unwrap();
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|row| row.period == Period::Unknown));
}

#[test]
fn absence_details_stay_unassigned_when_reported_categories_disagree() {
    let raw = fixture!("dashboard_student_a_sanitized.html");
    let body = raw
        .replace(
            "name=\"P1_MOTIVATED\" value=\"1\"",
            "name=\"P1_MOTIVATED\" value=\"2\"",
        )
        .replace(
            "name=\"P1_UNMOTIVATED\" value=\"1\"",
            "name=\"P1_UNMOTIVATED\" value=\"0\"",
        );
    let overview = Documents.overview(&body).unwrap().data;
    let rows = overview.attendance.rows.unwrap();
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|row| row.period == Period::Unknown));
}

#[test]
fn attendance_preserves_rows_with_text_lesson_numbers() {
    let raw = fixture!("dashboard_student_a_sanitized.html");
    let body = raw.replace(
        "&quot;lessonOrderId&quot;:2",
        "&quot;lessonOrderId&quot;:&quot;2&quot;",
    );
    let overview = Documents.overview(&body).unwrap().data;
    let rows = overview.attendance.rows.unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].lesson_number, Some(2));
    assert_eq!(rows[0].period, Period::First);
}

#[test]
fn timetable_and_grade_fixtures_retain_details() {
    let docs = Documents;
    let calendar = docs
        .calendar_rows(fixture!("calendar_events_week_sanitized.json"))
        .unwrap();
    assert_eq!(calendar.len(), 3);
    assert!(calendar.iter().all(Option::is_some));
    assert_eq!(calendar[0].as_ref().unwrap().room.as_deref(), Some("101"));
    assert!(docs.calendar_rows("{}").is_err());
    assert!(docs.calendar_rows("[{}]").unwrap()[0].is_none());
    let marks = docs
        .report_rows(
            fixture!("report_sem1_marks_theses_qualifiers.html"),
            Period::First,
        )
        .unwrap();
    assert_eq!(marks.len(), 3);
    assert!(marks[0].marks[2].thesis);
    assert!(matches!(marks[1].marks[0].value, Grade::Qualitative(_)));
    assert!(matches!(marks[2].marks[0].value, Grade::Other));
    assert!(matches!(marks[2].scale, Scale::Descriptor));
    let [first, second] = docs.semester_sources(fixture!("dashboard_student_a_sanitized.html"));
    assert!(matches!(first, Ok(ReportSource::Inline(_))));
    assert!(matches!(second, Ok(ReportSource::Ajax(_))));
}

#[test]
fn personal_development_depends_on_the_students_class() {
    let dashboard = fixture!("dashboard_student_a_sanitized.html")
        .replace("Matematica", "Dezvoltare personală")
        .replace(">10</span>", ">1</span>");
    for class in ["9A", "12 B", "IX-a", "Clasa a XII-a"] {
        let page = dashboard.replace("10A", class);
        let overview = Documents.overview(&page).unwrap().data;
        let recent = overview.recent_grades.unwrap();
        assert!(matches!(recent[0].mark.value, Grade::Other));
        let [Ok(ReportSource::Inline(rows)), _] = Documents.semester_sources(&page) else {
            panic!("missing first semester");
        };
        for subjects in [&rows, overview.inline_grades[0].as_ref().unwrap()] {
            assert!(matches!(subjects[0].scale, Scale::Descriptor));
            assert!(
                subjects[0]
                    .marks
                    .iter()
                    .all(|m| matches!(m.value, Grade::Other))
            );
            assert!(subjects[0].marks.iter().any(|m| m.label == "1"));
            assert!(
                open_sime_desktop::subject::provisional_general_average(
                    Period::First,
                    [Some(subjects), None, None]
                )
                .is_none()
            );
        }
    }
    for class in ["8A", "10A", "11B", "19A", "XIII", ""] {
        let data = Documents
            .overview(&dashboard.replace("10A", class))
            .unwrap()
            .data;
        assert!(matches!(
            data.inline_grades[0].as_ref().unwrap()[0].scale,
            Scale::Numeric
        ));
    }
}

#[test]
fn descriptor_codes_stay_neutral_even_when_they_fit_the_numeric_scale() {
    let html = fixture!("report_sem1_marks_theses_qualifiers.html")
        .replace("Educație pentru societate", "EDUCAŢIA  PENTRU SOCIETATE")
        .replace(">25</span>", ">1,7,10,40</span>");
    let mut report = Documents.report_rows(&html, Period::First).unwrap();
    let descriptors = &report[2];
    assert!(matches!(descriptors.scale, Scale::Descriptor));
    assert_eq!(
        descriptors
            .marks
            .iter()
            .map(|mark| mark.label.as_str())
            .collect::<Vec<_>>(),
        ["1", "7", "10", "40"]
    );
    assert!(
        descriptors
            .marks
            .iter()
            .all(|mark| matches!(mark.value, Grade::Other))
    );
    assert!(matches!(report[0].marks[0].value, Grade::Numeric(800)));
    use open_sime_desktop::subject::{GeneralEstimate, provisional_general_average};
    // Older data may already carry an incorrect numeric scale and value.
    report[2].scale = Scale::Numeric;
    report[2].marks[0].value = Grade::Numeric(100);
    assert_eq!(
        provisional_general_average(Period::First, [Some(&report), None, None]),
        Some(GeneralEstimate {
            hundredths: 900,
            included_subjects: 1
        })
    );

    let dashboard = fixture!("dashboard_student_a_sanitized.html").replace(
        "Matematica:&lt;/span&gt;",
        "Educație pentru societate:&lt;/span&gt;",
    );
    let recent = Documents
        .overview(&dashboard)
        .unwrap()
        .data
        .recent_grades
        .unwrap();
    assert_eq!(recent[0].mark.label, "10");
    assert!(matches!(recent[0].mark.value, Grade::Other));
    assert!(matches!(recent[1].mark.value, Grade::Qualitative(_)));
}

#[test]
fn grade_wrappers_do_not_duplicate_marks_and_full_dates_order_the_report() {
    let fixture = fixture!("report_sem1_marks_theses_qualifiers.html");
    let original = r#"<span title="12.10.2026">8</span>, <span title="19.10.2026">10</span>"#;
    let wrapped = r#"<span title="19.10.2026"><span>10</span></span>, <span title="12.10.2026"><span>8</span></span>"#;
    assert!(fixture.contains(original));
    let fixture = fixture.replace(original, wrapped);
    let report = Documents.report_rows(&fixture, Period::First).unwrap();
    let marks = &report[0].marks;
    assert_eq!(
        marks
            .iter()
            .map(|mark| mark.label.as_str())
            .collect::<Vec<_>>(),
        ["8", "10", "9"]
    );
    assert_eq!(marks[0].date, Some("2026-10-12".parse().unwrap()));
    assert_eq!(marks[1].date, Some("2026-10-19".parse().unwrap()));
    assert!(marks[2].thesis);
}

#[test]
fn a_grade_cell_keeps_grouped_marks_and_unwrapped_decimal_marks() {
    let original = r#"<span title="12.10.2026">8</span>, <span title="19.10.2026">10</span>"#;
    let grouped = r#"7,50, <span title="19.10.2026">8, 10</span>"#;
    let fixture = fixture!("report_sem1_marks_theses_qualifiers.html");
    assert!(fixture.contains(original));
    let report = Documents
        .report_rows(&fixture.replace(original, grouped), Period::First)
        .unwrap();
    let marks = &report[0].marks;
    assert_eq!(
        marks
            .iter()
            .map(|mark| mark.label.as_str())
            .collect::<Vec<_>>(),
        ["7,50", "8", "10", "9"]
    );
    assert!(matches!(marks[0].value, Grade::Numeric(750)));
    assert_eq!(marks[0].date, None);
    assert_eq!(marks[1].date, Some("2026-10-19".parse().unwrap()));
    assert_eq!(marks[2].date, marks[1].date);
    assert!(marks[3].thesis);
}

#[test]
fn grade_placeholders_do_not_reuse_another_marks_identity() {
    let fixture = fixture!("report_sem1_marks_theses_qualifiers.html").replace(
        r#"<span title="12.10.2026">8</span>"#,
        r#"<span>—</span>, <span title="12.10.2026">8</span>"#,
    );
    let report = Documents.report_rows(&fixture, Period::First).unwrap();
    let marks = &report[0].marks;
    let ids: std::collections::HashSet<_> = marks.iter().map(|mark| &mark.id).collect();
    assert_eq!(marks.len(), 3);
    assert_eq!(ids.len(), marks.len());
}

#[test]
fn homework_uses_the_date_heading_for_each_group() {
    let raw = fixture!("dashboard_student_a_sanitized.html");
    let first = "&lt;b&gt;25.10.2026&lt;/b&gt;&lt;ul&gt;&lt;li&gt;&lt;span&gt;Matematica:&lt;/span&gt;&lt;span&gt;Ex. 12 pag. 44&lt;/span&gt;&lt;/li&gt;&lt;/ul&gt;";
    let second = first
        .replace("25.10.2026", "27.10.2026")
        .replace("Ex. 12 pag. 44", "Ex. 13 pag. 44");
    let undated = first
        .replace("25.10.2026", "Termen necunoscut")
        .replace("Ex. 12 pag. 44", "Ex. 14 pag. 44");
    assert!(raw.contains(first));
    let body = raw.replace(first, &format!("{first}{second}{undated}"));
    let overview = Documents.overview(&body).unwrap().data;
    let tasks = overview.homework.unwrap();
    assert_eq!(
        tasks.iter().map(|task| task.due).collect::<Vec<_>>(),
        [
            Some("2026-10-25".parse().unwrap()),
            Some("2026-10-27".parse().unwrap()),
            None,
        ]
    );
}

#[test]
fn attendance_calendar_requires_structured_absence_markers() {
    use open_sime_desktop::attendance::Status;
    let rows = Documents
        .calendar_absences(fixture!("calendar_events_week_sanitized.json"))
        .unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].subject, "Fizica");
    assert_eq!(rows[0].status, Status::Unexcused);
    assert_eq!(rows[0].lesson_time, Some((540, 585)));
    assert_eq!(rows[1].subject, "Biologie");
    assert_eq!(rows[1].status, Status::Excused);
    assert_eq!(rows[1].lesson_time, Some((600, 645)));
    assert!(rows.iter().all(|row| row.lesson_number.is_none()));

    let body = serde_json::json!([{
        "start": "2026-10-24T10:00:00",
        "end": "2026-10-24T10:45:00",
        "title": "<span class=\"lesson-text-wrap\">Sintetic</span><span>Text despre o absență nemotivată</span>",
    }]);
    assert!(
        Documents
            .calendar_absences(&body.to_string())
            .unwrap()
            .is_empty()
    );

    let body = serde_json::json!([{
        "start": "2026-10-24T20:30:00Z",
        "end": "2026-10-24T21:00:00Z",
        "className": "motivat",
        "title": "<span class=\"lesson-text-wrap\">Sintetic</span>",
    }]);
    let rows = Documents.calendar_absences(&body.to_string()).unwrap();
    assert_eq!(rows[0].date, "2026-10-24".parse().unwrap());
    assert_eq!(rows[0].lesson_time, Some((1410, 1440)));
}

#[test]
fn partial_dashboard_keeps_verified_sections_and_marks_refresh_incomplete() {
    use open_sime_desktop::{
        portal::{
            client::{PortalClient, PortalData},
            http::Https,
        },
        worker::AgendaTransport,
    };
    type Client = PortalClient<Https, Documents>;
    let raw = fixture!("dashboard_student_a_sanitized.html");
    let overview = |body| PortalData::Overview(Box::new(Documents.overview(body).unwrap().data));
    let initial = overview(raw);
    assert!(Client::fully_refreshed(&initial));

    let partial = raw
        .replace(
            "name=\"P1_TOTAL_ABSENCES1\" value=\"2\"",
            "name=\"P1_TOTAL_ABSENCES1\" value=\"3\"",
        )
        .replace(
            "19.10.2026 Educație fizică: FB",
            "unrecognized synthetic row",
        )
        .replace("id=\"P1_HOMEWORK\"", "id=\"synthetic_omitted_homework\"")
        .replace(
            "id=\"P1_JSON_ABSENCES\"",
            "id=\"synthetic_omitted_absences\"",
        );
    let partial = overview(&partial);
    assert!(!Client::fully_refreshed(&partial));
    let merged = Client::merge_verified(partial, Some(initial));
    assert!(!Client::fully_refreshed(&merged));
    let PortalData::Overview(merged) = merged else {
        unreachable!()
    };
    assert!(merged.has_cached_sections);
    assert_eq!(merged.recent_grades.as_ref().unwrap().len(), 2);
    assert_eq!(
        merged.homework.as_ref().unwrap()[0].description,
        "Ex. 12 pag. 44"
    );
    assert_eq!(merged.attendance.rows.as_ref().unwrap().len(), 2);
    assert!(
        merged
            .attendance
            .rows
            .as_ref()
            .unwrap()
            .iter()
            .all(|row| row.period == Period::Unknown)
    );

    let recovered = Client::merge_verified(overview(raw), Some(PortalData::Overview(merged)));
    assert!(Client::fully_refreshed(&recovered));
}

#[test]
fn matching_partial_absences_keep_the_previously_verified_details() {
    use open_sime_desktop::{
        attendance::Status,
        portal::{
            client::{PortalClient, PortalData},
            http::Https,
        },
        worker::AgendaTransport,
    };
    type Client = PortalClient<Https, Documents>;
    let raw = fixture!("dashboard_student_a_sanitized.html");
    let (prefix, rest) = raw.split_once("id=\"P1_JSON_ABSENCES\"").unwrap();
    let (attribute, suffix) = rest.split_once("\">").unwrap();
    let (first, _) = attribute.split_once("},{&quot;").unwrap();
    let missing_row = format!("{prefix}id=\"P1_JSON_ABSENCES\"{first}}}]\">{suffix}");
    let overview =
        |body: &str| PortalData::Overview(Box::new(Documents.overview(body).unwrap().data));
    let merge = |incoming: &str| {
        let merged = Client::merge_verified(overview(incoming), Some(overview(raw)));
        assert!(!Client::fully_refreshed(&merged));
        let PortalData::Overview(merged) = merged else {
            unreachable!()
        };
        merged
    };
    let cached = merge(&missing_row);
    assert!(cached.has_cached_sections);
    assert_eq!(cached.attendance.rows.as_ref().unwrap().len(), 2);

    let changed = missing_row.replace("&quot;nemotivat&quot;", "&quot;motivat&quot;");
    let fresh = merge(&changed);
    assert!(!fresh.has_cached_sections);
    let rows = fresh.attendance.rows.as_ref().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].status, Status::Excused);

    let changed_totals = missing_row.replace(
        "name=\"P1_TOTAL_ABSENCES1\" value=\"2\"",
        "name=\"P1_TOTAL_ABSENCES1\" value=\"3\"",
    );
    let fresh = merge(&changed_totals);
    assert!(!fresh.has_cached_sections);
    assert_eq!(fresh.attendance.rows.as_ref().unwrap().len(), 1);
}

#[test]
fn public_dialog_supports_the_current_portal_escape_format() {
    let public = r#"<a href="javascript:apex.theme42.dialog('\u002Fords\u002Fr\u002Fagenda\u002Fmain\u002Flogin_desktop?p101_user_type=1\u0026cs=SANITIZED',{},this)">Părinte</a>"#;
    assert_eq!(
        Documents.dialog_link(public, Role::Parent).unwrap(),
        "/ords/r/agenda/main/login_desktop?p101_user_type=1&cs=SANITIZED"
    );
}

#[test]
fn grade_reports_keep_dates_and_values_in_non_span_wrappers() {
    let html = fixture!("report_sem1_marks_theses_qualifiers.html").replace(
        r#"<span title="12.10.2026">8</span>, <span title="19.10.2026">10</span>"#,
        r#"<b title="12.10.2026">8</b>, <em data-date="19.10.2026">10</em>"#,
    );
    let subjects = Documents.report_rows(&html, Period::First).unwrap();
    let marks = &subjects[0].marks;
    assert_eq!(marks.len(), 3);
    assert_eq!(marks[0].label, "8");
    assert_eq!(marks[0].date, Some("2026-10-12".parse().unwrap()));
    assert_eq!(marks[1].label, "10");
    assert_eq!(marks[1].date, Some("2026-10-19".parse().unwrap()));
    assert!(marks[2].thesis);
}

#[test]
fn unassigned_report_requires_one_recognized_table() {
    let html = fixture!("report_sem1_marks_theses_qualifiers.html");
    let nested = format!("<table><tr><td>{html}</td></tr></table>");
    let subjects = Documents.unassigned_report(&nested).unwrap();
    assert_eq!(subjects.len(), 3);
    assert!(
        subjects
            .iter()
            .flat_map(|subject| &subject.marks)
            .all(|mark| mark.period == Period::Unknown)
    );
    let duplicate = format!("{html}{html}");
    assert!(Documents.unassigned_report(&duplicate).is_none());
}

#[test]
fn concrete_documents_load_reports_and_calendar_for_two_students() {
    for friendly in [false, true] {
        check_two_student_dashboards(friendly);
    }
}

fn check_two_student_dashboards(friendly: bool) {
    use open_sime_desktop::portal::{
        apex::AjaxRequest,
        client::{HttpError, PortalClient, PortalData, PortalHttp, PortalQuery, Response},
        destination::PortalUrl,
        login::{LoginForm, sign_in},
    };
    use open_sime_desktop::{timetable::CalendarRange, worker::AgendaTransport};
    use std::collections::VecDeque;

    struct Script(VecDeque<String>);
    impl PortalHttp for Script {
        fn get(&mut self, url: &PortalUrl) -> Result<Response, HttpError> {
            assert!(url.as_str().starts_with("https://agenda.sime.md/ords/"));
            Ok(Response {
                destination: PortalUrl::parse(url.as_str()).unwrap(),
                body: self.0.pop_front().expect("unexpected portal request"),
            })
        }
        fn post_login(
            &mut self,
            url: &PortalUrl,
            _: &PortalUrl,
            form: &LoginForm,
        ) -> Result<Response, HttpError> {
            assert!(url.as_str().ends_with("/wwv_flow.accept"));
            assert!(
                form.fields()
                    .iter()
                    .any(|(key, value)| *key == "p_request" && value == "LOGIN")
            );
            self.get(url)
        }
        fn post_ajax(
            &mut self,
            request: &AjaxRequest,
            referer: &PortalUrl,
        ) -> Result<Response, HttpError> {
            let payload = request.field("p_json").unwrap();
            if request.field("x01").is_none() {
                let expected_plugin = self.0.pop_front().expect("unexpected grade request");
                assert_eq!(request.field("p_request"), Some(expected_plugin.as_str()));
                let expected_item = if expected_plugin.ends_with("_1") {
                    assert!(referer.as_str().contains("ID_501"));
                    assert_eq!(request.field("p_flow_id"), Some("105"));
                    assert_eq!(request.field("p_flow_step_id"), Some("2"));
                    assert!(payload.contains(r#""protected":"""#));
                    r#""v":"ID_101","ck":"A_ITEM_CHECKSUM_SANITIZED""#
                } else {
                    assert!(referer.as_str().contains("ID_601"));
                    assert_eq!(request.field("p_flow_id"), Some("104"));
                    assert_eq!(request.field("p_flow_step_id"), Some("1"));
                    r#""v":"ID_201","ck":"ITEM_CHECKSUM_SANITIZED""#
                };
                assert!(payload.contains(expected_item));
                return self.get(request.endpoint());
            }
            if payload.contains(r#""v":"ID_201""#) {
                assert_eq!(
                    request.field("p_request"),
                    Some("PLUGIN=AJAX_CAL_SANITIZED_2")
                );
                if request.field("x02") == Some("20261017000000") {
                    assert_eq!(request.field("x03"), Some("20261107235959"));
                } else {
                    assert_eq!(request.field("x02"), Some("20260901000000"));
                    assert_eq!(request.field("x03"), Some("20261024235959"));
                }
                assert!(referer.as_str().contains("ID_601"));
                return self.get(request.endpoint());
            }
            assert_eq!(
                request.field("p_request"),
                Some("PLUGIN=AJAX_CAL_SANITIZED_1")
            );
            assert!(payload.contains(r#""v":"ID_101""#));
            assert_eq!(request.field("x02"), Some("20261019000000"));
            self.get(request.endpoint())
        }
    }
    let calendar = fixture!("calendar_events_week_sanitized.json");
    let events: serde_json::Value = serde_json::from_str(calendar).unwrap();
    let one_absence = serde_json::json!([events[1]]).to_string();
    let teachers_next_week = calendar.replace("2026-10-24", "2026-11-02");
    let a_dashboard = fixture!("dashboard_student_a_sanitized.html")
        .replace("10A", "12A")
        .replace(
            "id=\"pFlowId\" name=\"p_flow_id\" value=\"104\"",
            "name=\"p_flow_id\" value=\"105\"",
        )
        .replace(
            "id=\"pFlowStepId\" name=\"p_flow_step_id\" value=\"1\"",
            "name=\"p_flow_step_id\" value=\"2\"",
        )
        .replace("ITEM_CHECKSUM_SANITIZED", "A_ITEM_CHECKSUM_SANITIZED")
        .replace("headers=\"LISTA_EVALUATION\"", "headers=\"incomplete\"");
    let a_dashboard = a_dashboard
        .lines()
        .filter(|line| !line.contains("pPageItemsProtected"))
        .collect::<Vec<_>>()
        .join("\n");
    let semester_report = fixture!("report_sem1_marks_theses_qualifiers.html");
    let personal_report = semester_report
        .replace("Educație pentru societate", "DEZVOLTARE  PERSONALA")
        .replace(">25</span>", ">5</span>");
    let second_report = personal_report
        .replace("Fizica", "Matematica")
        .replace(">8</span>", ">7</span>")
        .replace("headers=\"DISCIPLINA\"", "headers=\"DISCIPLINA_835\"")
        .replace(
            "headers=\"LISTA_EVALUATION\"",
            "headers=\"LISTA_EVALUATION_835\"",
        );
    let b_report = personal_report
        .replace("Fizica", "Istoria")
        .replace(">8</span>", ">6</span>");
    let unassigned_dashboard = fixture!("dashboard_student_a_sanitized.html")
        .replace("id=\"SEMESTER_REG_1\"", "id=\"gradebook\"")
        .replace("apex.widget.report.init(", "unused_fixture_report_init(");
    let http = Script(
        [
            fixture!("public_entry_parent_and_student.html"),
            fixture!("login_dialog_valid.html"),
            fixture!("login_response_success.json"),
            fixture!("dashboard_student_a_sanitized.html"),
            calendar,
            fixture!("dashboard_student_b_sanitized.html"),
            &one_absence,
            fixture!("dashboard_student_b_sanitized.html"),
            "[]",
            fixture!("dashboard_student_b_sanitized.html"),
            calendar,
            fixture!("dashboard_student_a_sanitized.html"),
            fixture!("dashboard_student_b_sanitized.html"),
            &teachers_next_week,
            &a_dashboard,
            "PLUGIN=AJAX_SEM1_SANITIZED_1",
            semester_report,
            "PLUGIN=AJAX_SEM2_SANITIZED_1",
            &second_report,
            fixture!("dashboard_student_b_sanitized.html"),
            "PLUGIN=AJAX_SEM2_SANITIZED_2",
            &b_report,
            &unassigned_dashboard,
            &a_dashboard,
            "PLUGIN=AJAX_SEM1_SANITIZED_1",
            include_str!("fixtures/report_ajax_joined_headers.html"),
            "PLUGIN=AJAX_SEM2_SANITIZED_1",
            include_str!("fixtures/report_ajax_no_data.html"),
        ]
        .into_iter()
        .map(str::to_owned)
        .collect(),
    );
    // Exercise both legacy and friendly URLs recognized by the other clients.
    let http = Script(
        http.0
            .into_iter()
            .map(|body| {
                if friendly {
                    body.replace(
                        "/ords/f?p=AGENDA:1:999999::NO::P1_ELEVE_ID:",
                        "/ords/r/agenda/main/main-page?cs=CHECKSUM_SANITIZED&amp;P1_ELEVE_ID=",
                    )
                    .replace("ID_501&amp;cs=CHECKSUM_SANITIZED", "ID_501")
                    .replace("ID_601&amp;cs=CHECKSUM_SANITIZED", "ID_601")
                    .replace("P1_ELEVE_ID=ID_601", "user_eleve_id=ID_601")
                } else {
                    body.replace(r#"href="/ords/f?p=AGENDA:1:"#, r#"href="f?p=AGENDA:1:"#)
                }
            })
            .collect(),
    );
    let client = PortalClient::new(http, Documents);
    let mut signed = sign_in(client, Role::Parent, "synthetic-user", "synthetic-password").unwrap();
    assert_eq!(signed.students.len(), 2);
    let day = "2026-10-24".parse().unwrap();
    let week = CalendarRange::school_week(day).unwrap();
    let timetable = signed
        .session
        .read(&signed.initial_student, |portal, page| {
            portal.timetable(page, week)
        })
        .unwrap();
    assert_eq!(timetable.day(day).unwrap().len(), 3);
    let second = &signed.students[1].id;
    let mut read = |student| {
        signed
            .session
            .read(student, |portal, page| portal.overview(page, day))
            .unwrap()
    };
    let recovered = read(second);
    let rows = recovered.attendance.rows.unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].subject, "Fizica");
    assert_eq!(rows[0].period, Period::First);
    assert!(read(second).attendance.rows.is_none());
    assert!(read(second).attendance.rows.is_none());
    let first = read(&signed.initial_student);
    assert_eq!(first.attendance.rows.unwrap().len(), 2);
    let query = PortalQuery::teacher_calendar(day).unwrap();
    let teacher_data = signed
        .session
        .read(second, |portal, page| {
            assert!(
                portal
                    .load(page, PortalQuery::TeacherCalendar(week))
                    .is_err()
            );
            portal.load(page, query)
        })
        .unwrap();
    let PortalData::Timetable(teacher_data) = teacher_data else {
        unreachable!()
    };
    let outside_this_week = "2026-11-02".parse().unwrap();
    assert!(timetable.day(outside_this_week).is_none());
    assert_eq!(
        teacher_data.day(outside_this_week).unwrap()[0]
            .teacher
            .as_deref(),
        Some("Profesor 1")
    );
    let mut grades = |student| {
        signed
            .session
            .read(student, |portal, page| portal.grades(page))
            .unwrap()
    };
    let a = grades(&signed.initial_student);
    let first = a.first.unwrap();
    let second_term = a.second.unwrap();
    assert_eq!(first.len(), 3);
    assert_eq!(second_term.len(), 3);
    assert!(matches!(second_term[2].scale, Scale::Descriptor));
    assert!(matches!(second_term[2].marks[0].value, Grade::Other));
    assert_eq!(first[0].label, "Fizica");
    assert_eq!(first[0].marks.len(), 3);
    assert_eq!(second_term[0].label, "Matematica");
    assert_eq!(second_term[0].marks.len(), 3);
    assert_eq!(second_term[0].marks[0].label, "7");
    assert!(
        second_term[0]
            .marks
            .iter()
            .all(|mark| mark.period == Period::Second)
    );
    let b = grades(second);
    assert_eq!(b.first.unwrap()[0].label, "Istoria");
    let b_second = b.second.unwrap();
    assert_eq!(b_second[0].label, "Istoria");
    assert!(matches!(b_second[2].marks[0].value, Grade::Numeric(500)));
    assert_eq!(b_second[0].marks[0].label, "6");
    let unassigned = grades(&signed.initial_student);
    assert!(!unassigned.fresh());
    assert_eq!(unassigned.unassigned[0].label, "Matematica");
    assert_eq!(unassigned.unassigned[0].marks.len(), 2);
    assert!(
        unassigned.unassigned[0]
            .marks
            .iter()
            .all(|mark| mark.period == Period::Unknown)
    );
    let verified = grades(&signed.initial_student);
    assert!(verified.fresh());
    assert_eq!(verified.first.unwrap()[0].marks.len(), 3);
    assert!(verified.second.unwrap().is_empty());
}

#[test]
fn timetable_normalizes_offset_timestamps_before_checking_the_school_week() {
    let body = serde_json::json!([{
        "start": "2026-11-22T22:05:30.200Z",
        "end": "2026-11-22T23:15:30+00:00",
        "title": "<span class=\"lesson-text-wrap\">Synthetic lesson</span>"
    }, {
        "start": "2026-11-23 08:40",
        "end": "2026-11-23T10:25+0300",
        "title": "<span class=\"lesson-text-wrap\">Second synthetic lesson</span>"
    }]);
    let monday = "2026-11-23".parse().unwrap();
    let rows = Documents.calendar_rows(&body.to_string()).unwrap();
    let timetable = open_sime_desktop::timetable::Timetable::verify(
        CalendarRange::school_week(monday).unwrap(),
        rows,
    )
    .unwrap();
    let lessons = timetable.day(monday).unwrap();
    assert_eq!(lessons.len(), 2);
    assert_eq!((lessons[0].start_minute, lessons[0].end_minute), (5, 75));
    assert_eq!((lessons[1].start_minute, lessons[1].end_minute), (520, 565));
}

#[test]
fn malformed_calendar_offsets_are_unavailable_instead_of_empty() {
    let monday = "2026-11-23".parse().unwrap();
    let range = CalendarRange::school_week(monday).unwrap();
    for start in [
        "2026-11-23T08:30:00+01:60",
        "2026-11-23T08:30:00+24:00",
        "2026-11-23T08:30:00.00unknown",
        "2026-11-23",
    ] {
        let body = serde_json::json!([{
            "start": start,
            "end": "2026-11-23T09:15:00",
            "title": "<span class=\"lesson-text-wrap\">Synthetic lesson</span>"
        }]);
        let rows = Documents.calendar_rows(&body.to_string()).unwrap();
        assert!(open_sime_desktop::timetable::Timetable::verify(range, rows).is_err());
    }
}

#[test]
fn timetable_rejects_ambiguous_wall_times_and_reversed_instants() {
    for (start, end) in [
        // The local clock shows 03:15, then 03:40. In UTC the end still precedes the start.
        ("2026-10-25T01:15:00Z", "2026-10-25T00:40:00Z"),
        ("2026-10-25T03:15:00", "2026-10-25T04:00:00"),
        ("2026-03-29T03:15:00", "2026-03-29T04:00:00"),
    ] {
        let body = serde_json::json!([{
            "start": start,
            "end": end,
            "title": "<span class=\"lesson-text-wrap\">Synthetic lesson</span>"
        }]);
        let rows = Documents.calendar_rows(&body.to_string()).unwrap();
        assert!(rows[0].is_none());
    }
}

#[test]
fn a_lesson_ending_at_midnight_keeps_its_start_day() {
    let body = serde_json::json!([{
        "start": "2026-11-22T21:20:00Z",
        "end": "2026-11-22T22:00:00Z",
        "title": "<span class=\"lesson-text-wrap\">Synthetic lesson</span>"
    }]);
    let sunday = "2026-11-22".parse().unwrap();
    let rows = Documents.calendar_rows(&body.to_string()).unwrap();
    let timetable = open_sime_desktop::timetable::Timetable::verify(
        CalendarRange::school_week(sunday).unwrap(),
        rows,
    )
    .unwrap();
    let lesson = &timetable.day(sunday).unwrap()[0];
    assert_eq!(lesson.start_minute, 23 * 60 + 20);
    assert_eq!(lesson.end_minute, 24 * 60);
}
