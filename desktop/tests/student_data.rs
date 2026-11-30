use open_sime_desktop::{LoadError, StudentData, View};

#[test]
fn delayed_data_cannot_cross_students_or_accounts() {
    let mut state = StudentData::default();
    state.select("student-a");
    let first = state.begin().unwrap();
    state.select("student-b");
    let second = state.begin().unwrap();
    assert!(!state.finish(first, "student-a", Ok(vec![8])));
    assert!(state.finish(second, "student-b", Ok(vec![10])));
    assert!(matches!(state.view(), View::Ready(grades) if grades == &[10]));

    let pending = state.begin().unwrap();
    state.clear_account();
    state.select("student-b");
    assert!(!state.finish(pending, "student-b", Ok(vec![6])));
    assert!(matches!(state.view(), View::Idle));
}

#[test]
fn a_mismatched_response_cannot_replace_verified_data() {
    let mut state = StudentData::default();
    state.select("student-a");
    let request = state.begin().unwrap();
    assert!(state.finish(request, "student-a", Ok(vec![9])));
    let verified_at = state.verified_at().expect("successful read has a time");

    let refresh = state.begin().unwrap();
    assert!(
        matches!(state.view(), View::Loading { previous: Some(grades), preview: None } if grades == &[9])
    );
    assert!(state.finish(refresh, "student-b", Ok(vec![3])));
    assert!(matches!(state.view(), View::Unavailable {
        error: LoadError::StudentMismatch, previous: Some(grades)
    } if grades == &[9]));
    assert_eq!(state.verified_at(), Some(verified_at));
    let failed = state.begin().unwrap();
    assert!(state.finish(failed, "student-a", Err(LoadError::Network)));
    assert_eq!(state.verified_at(), Some(verified_at));
    let late = state.begin().unwrap();
    state.select("student-b");
    assert!(!state.finish(late, "student-a", Ok(vec![10])));
    assert_eq!(state.verified_at(), None);
}

#[test]
fn partial_failure_and_confirmed_empty_data_remain_distinct() {
    let mut state = StudentData::<Vec<u8>>::default();
    state.select("student-a");
    let request = state.begin().unwrap();
    assert!(matches!(
        state.view(),
        View::Loading {
            previous: None,
            preview: None
        }
    ));
    assert!(state.finish(request, "student-a", Err(LoadError::Incomplete)));
    assert!(matches!(
        state.view(),
        View::Unavailable {
            error: LoadError::Incomplete,
            previous: None
        }
    ));
    let retry = state.begin().unwrap();
    assert!(state.finish(retry, "student-a", Ok(vec![])));
    assert!(matches!(state.view(), View::Ready(grades) if grades.is_empty()));
}

#[test]
fn an_older_refresh_cannot_replace_a_newer_refresh() {
    let mut state = StudentData::default();
    state.select("student-a");
    let old = state.begin().unwrap();
    let new = state.begin().unwrap();
    assert!(state.finish(new, "student-a", Ok(vec![10])));
    assert!(!state.finish(old, "student-a", Ok(vec![8])));
    assert!(matches!(state.view(), View::Ready(grades) if grades == &[10]));
}

#[test]
fn a_ticket_from_one_resource_cannot_complete_another_resource() {
    let mut grades = StudentData::<Vec<u8>>::default();
    let mut absences = StudentData::<Vec<u8>>::default();
    grades.select("student-a");
    absences.select("student-a");
    let grade_request = grades.begin().unwrap();
    let absence_request = absences.begin().unwrap();
    assert!(!absences.finish(grade_request, "student-a", Ok(vec![9])));
    assert!(absences.finish(absence_request, "student-a", Ok(vec![])));
}
