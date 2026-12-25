//! Direct portal request sequencing over a single authenticated HTTP client.

use std::{
    collections::HashMap,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use crate::{
    attendance::Absence,
    grades::Period,
    overview::Overview,
    subject::Subject,
    timetable::{CalendarRange, Lesson, LocalDate, Timetable, school_time_at_unix_seconds},
    worker::AgendaTransport,
};

use super::{
    Dashboard, PortalTransport, Role, SessionError,
    apex::{AjaxKind, AjaxRequest, DashboardFields},
    destination::PortalUrl,
    identity::StudentIdentity,
    login::{
        DashboardRedirect, Landing, LoginError, LoginForm, LoginTransport, Student, parse_redirect,
    },
};

pub struct Response {
    pub destination: PortalUrl,
    pub body: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HttpError {
    Unavailable,
    Unexpected,
    Expired,
    RateLimited(Duration),
}

/// Implementations own the cookie jar and validate every redirect. A POST
/// with credentials may never be replayed to a different destination.
pub trait PortalHttp {
    fn get(&mut self, url: &PortalUrl) -> Result<Response, HttpError>;
    fn post_login(
        &mut self,
        url: &PortalUrl,
        referer: &PortalUrl,
        form: &LoginForm,
    ) -> Result<Response, HttpError>;
    fn post_ajax(
        &mut self,
        request: &AjaxRequest,
        referer: &PortalUrl,
    ) -> Result<Response, HttpError>;
}

pub struct NavigationLink {
    pub student: Student,
    /// The checksummed link from the authenticated account's student menu.
    pub href: String,
}

pub struct ParsedDashboard {
    pub student: Student,
    pub current_navigation: Option<String>,
    pub navigation: Vec<NavigationLink>,
}

pub trait PortalDocuments {
    fn dialog_link(&self, public: &str, role: Role) -> Result<String, LoginError>;
    fn login_form(
        &self,
        dialog: &str,
        role: Role,
        username: &str,
        password: &str,
    ) -> Result<(String, LoginForm), LoginError>;
    fn redirect_field(&self, response: &str) -> Result<String, LoginError>;
    fn dashboard(&self, body: &str) -> Result<ParsedDashboard, SessionError>;
}

/// APEX request evidence parsed from the checked student dashboard.
pub struct AjaxFields {
    pub raw_student: String,
    pub checksum: String,
    pub salt: String,
    pub protected: String,
    pub flow: String,
    pub step: String,
    pub plugin: String,
}

pub trait CalendarDocuments {
    fn calendar_fields(&self, dashboard: &str) -> Result<AjaxFields, SessionError>;

    /// A recognized response array can be empty. Invalid rows stay present
    /// as `None` so a discarded row can never imply a verified empty day.
    fn calendar_rows(&self, body: &str) -> Result<Vec<Option<Lesson>>, SessionError>;
    fn calendar_absences(&self, body: &str) -> Result<Vec<Absence>, SessionError>;
}

pub enum ReportSource {
    Inline(Vec<Subject>),
    Ajax(AjaxFields),
    Unavailable,
}

pub trait GradeDocuments {
    /// Returns the first and second semester sources independently from one dashboard.
    fn semester_sources(&self, dashboard: &str) -> [Result<ReportSource, SessionError>; 2];
    fn unassigned_report(&self, dashboard: &str) -> Option<Vec<Subject>>;
    fn report_rows(&self, body: &str, period: Period) -> Result<Vec<Subject>, SessionError>;
}

pub struct ParsedOverview {
    pub raw_student: String,
    pub data: Overview,
}

pub trait OverviewDocuments {
    fn overview(&self, dashboard: &str) -> Result<ParsedOverview, SessionError>;
}

pub struct Gradebook {
    pub first: Result<Vec<Subject>, SessionError>,
    pub second: Result<Vec<Subject>, SessionError>,
    pub unassigned: Vec<Subject>,
    cached: [bool; 2],
}

impl Gradebook {
    pub fn new(
        first: Result<Vec<Subject>, SessionError>,
        second: Result<Vec<Subject>, SessionError>,
    ) -> Self {
        Self {
            first,
            second,
            unassigned: Vec::new(),
            cached: [false; 2],
        }
    }

    pub fn fresh(&self) -> bool {
        self.first.is_ok() && self.second.is_ok() && !self.cached.contains(&true)
    }

    pub fn subjects_by_period(&self) -> [Option<&[Subject]>; 3] {
        [
            self.first.as_deref().ok(),
            self.second.as_deref().ok(),
            Some(&self.unassigned),
        ]
    }

    pub fn semester_cached(&self, period: Period) -> bool {
        match period {
            Period::First => self.cached[0],
            Period::Second => self.cached[1],
            Period::Unknown => self.cached.contains(&true),
        }
    }

    fn preserve_verified(&mut self, previous: Gradebook) {
        for (index, (next, old)) in [
            (&mut self.first, previous.first),
            (&mut self.second, previous.second),
        ]
        .into_iter()
        .enumerate()
        {
            if next.is_err() && old.is_ok() {
                *next = old;
                self.cached[index] = true;
            }
        }
        if self.first.is_ok() || self.second.is_ok() {
            self.unassigned.clear();
        }
    }
}

#[derive(Clone, Copy, Hash, Eq, PartialEq)]
pub enum PortalQuery {
    Overview,
    Timetable(CalendarRange),
    Grades,
    TeacherCalendar(CalendarRange),
}

impl PortalQuery {
    pub fn teacher_calendar(today: LocalDate) -> Option<Self> {
        let range = CalendarRange::new(today.shift_days(-7)?, today.shift_days(14)?).ok()?;
        Some(Self::TeacherCalendar(range))
    }

    /// Refresh the dashboard and timetable before the background grade and
    /// teacher reports.
    pub fn for_sync(today: LocalDate, viewed_day: Option<LocalDate>) -> impl Iterator<Item = Self> {
        let current = CalendarRange::school_week(today).ok();
        let viewed = viewed_day
            .and_then(|day| CalendarRange::school_week(day).ok())
            .filter(|week| Some(*week) != current);
        std::iter::once(Self::Overview)
            .chain(current.into_iter().chain(viewed).map(Self::Timetable))
            .chain(std::iter::once(Self::Grades))
            .chain(Self::teacher_calendar(today))
    }
}

#[cfg(test)]
#[test]
fn sync_queries_include_only_distinct_relevant_weeks() {
    let date = |value: &str| value.parse().unwrap();
    let today = date("2026-11-25");
    let current = PortalQuery::Timetable(CalendarRange::school_week(today).unwrap());
    let historical_day = date("2026-10-14");
    let historical = PortalQuery::Timetable(CalendarRange::school_week(historical_day).unwrap());
    let teachers = PortalQuery::teacher_calendar(today).unwrap();
    let base = [
        PortalQuery::Overview,
        current,
        PortalQuery::Grades,
        teachers,
    ];
    assert!(PortalQuery::for_sync(today, None).eq(base));
    assert!(PortalQuery::for_sync(today, Some(date("2026-11-27"))).eq(base));
    assert!(PortalQuery::for_sync(today, Some(historical_day)).eq([
        PortalQuery::Overview,
        current,
        historical,
        PortalQuery::Grades,
        teachers
    ]));
}

#[cfg(test)]
#[test]
fn partial_grade_refreshes_keep_only_the_previously_verified_semester() {
    use crate::grades::Scale;
    use crate::portal::{documents::Documents, http::Https};

    type Client = PortalClient<Https, Documents>;
    let report = |label: &str| {
        Ok(vec![Subject {
            label: label.into(),
            teacher: None,
            scale: Scale::Numeric,
            reported_average: None,
            marks: Vec::new(),
        }])
    };
    let initial = PortalData::Grades(Gradebook::new(report("First"), report("Second")));
    let partial = || {
        PortalData::Grades(Gradebook::new(
            report("Updated first"),
            Err(SessionError::Unavailable),
        ))
    };
    assert!(!Client::fully_refreshed(&partial()));
    let merged = Client::merge_verified(partial(), Some(initial));
    assert!(!Client::fully_refreshed(&merged));
    let PortalData::Grades(book) = &merged else {
        unreachable!()
    };
    assert_eq!(book.first.as_ref().unwrap()[0].label, "Updated first");
    assert_eq!(book.second.as_ref().unwrap()[0].label, "Second");
    assert!(!book.semester_cached(Period::First));
    assert!(book.semester_cached(Period::Second));

    let recovered = Client::merge_verified(
        PortalData::Grades(Gradebook::new(report("Updated first"), Ok(Vec::new()))),
        Some(merged),
    );
    assert!(Client::fully_refreshed(&recovered));
    let PortalData::Grades(book) = recovered else {
        unreachable!()
    };
    assert!(book.second.as_ref().unwrap().is_empty());
    assert!(!book.semester_cached(Period::Second));
}

pub enum PortalData {
    Overview(Box<Overview>),
    Timetable(Timetable),
    Grades(Gradebook),
}

pub struct StudentPage {
    pub response: Response,
    pub student: String,
    pub raw_student: String,
}

pub struct PortalClient<H, D> {
    http: H,
    documents: D,
    active: Option<ActivePortal>,
}

struct ActivePortal {
    redirect: DashboardRedirect,
    identities: StudentIdentity,
    links: HashMap<String, PortalUrl>,
    current: Option<String>,
    landing_student: String,
    first_page: Option<StudentPage>,
}

fn student_targets(
    identities: &StudentIdentity,
    navigation: Vec<NavigationLink>,
) -> impl Iterator<Item = (Student, PortalUrl)> + '_ {
    navigation.into_iter().filter_map(|link| {
        let id = identities.canonical(&link.student.id)?.to_owned();
        let url = PortalUrl::student_link(&link.href).ok()?;
        Some((
            Student {
                id,
                name: link.student.name,
            },
            url,
        ))
    })
}

impl<H, D> PortalClient<H, D> {
    pub(super) fn session_material(&self) -> Option<(&H, &DashboardRedirect)> {
        self.active
            .as_ref()
            .map(|active| (&self.http, &active.redirect))
    }

    pub(super) fn matches_landing_student(&self, student: &str) -> bool {
        self.active.as_ref().is_some_and(|active| {
            active.identities.canonical(student) == Some(active.landing_student.as_str())
        })
    }
}

impl<H, D> PortalClient<H, D> {
    pub fn new(http: H, documents: D) -> Self {
        Self {
            http,
            documents,
            active: None,
        }
    }
}

impl<H: PortalHttp, D: PortalDocuments> LoginTransport for PortalClient<H, D> {
    type Dialog = PortalUrl;
    type Form = Response;
    type Redirect = DashboardRedirect;

    fn public_entry(&mut self, role: Role) -> Result<PortalUrl, LoginError> {
        let url = PortalUrl::parse("/ords/r/agenda/main/public")
            .map_err(|_| LoginError::UnexpectedResponse)?;
        let response = self.http.get(&url).map_err(login_error)?;
        let dialog = self.documents.dialog_link(&response.body, role)?;
        PortalUrl::parse(&dialog).map_err(|_| LoginError::UnexpectedResponse)
    }

    fn login_form(&mut self, dialog: PortalUrl) -> Result<Response, LoginError> {
        self.http.get(&dialog).map_err(login_error)
    }

    fn submit(
        &mut self,
        dialog: Response,
        role: Role,
        username: &str,
        password: &str,
    ) -> Result<DashboardRedirect, LoginError> {
        let (action, form) = self
            .documents
            .login_form(&dialog.body, role, username, password)?;
        let action = PortalUrl::form_action(&action).map_err(|_| LoginError::UnexpectedResponse)?;
        let response = self
            .http
            .post_login(&action, &dialog.destination, &form)
            .map_err(login_error)?;
        parse_redirect(&self.documents.redirect_field(&response.body)?)
    }

    fn landing(&mut self, redirect: DashboardRedirect) -> Result<Landing, LoginError> {
        self.load_landing(redirect, false)
    }
}

impl<H: PortalHttp, D: PortalDocuments> PortalClient<H, D> {
    pub(super) fn load_landing(
        &mut self,
        redirect: DashboardRedirect,
        restoring: bool,
    ) -> Result<Landing, LoginError> {
        let response = self
            .http
            .get(redirect.endpoint())
            .map_err(|error| match error {
                HttpError::Expired => LoginError::SavedSessionExpired,
                error => login_error(error),
            })?;
        let path = response
            .destination
            .as_str()
            .split('?')
            .next()
            .unwrap_or_default();
        if path.ends_with("/public") || path.ends_with("/login_desktop") {
            return Err(LoginError::SavedSessionExpired);
        }
        let parsed = self
            .documents
            .dashboard(&response.body)
            .map_err(|error| match error {
                SessionError::RateLimited { retry_after } => {
                    LoginError::RateLimited { retry_after }
                }
                SessionError::Expired => LoginError::SavedSessionExpired,
                SessionError::IncompleteDashboard | SessionError::Unavailable if restoring => {
                    LoginError::SavedSessionUnreachable
                }
                _ => LoginError::UnverifiedDashboard,
            })?;
        let identities = StudentIdentity::from_landing(
            &parsed.student.id,
            parsed.current_navigation.as_deref(),
            parsed
                .navigation
                .iter()
                .map(|link| link.student.id.as_str()),
        )
        .map_err(|_| LoginError::UnverifiedDashboard)?;
        let current = identities
            .canonical(&parsed.student.id)
            .ok_or(LoginError::UnverifiedDashboard)?
            .to_owned();
        let mut links = HashMap::new();
        let mut parent_links = Vec::new();
        for (student, url) in student_targets(&identities, parsed.navigation) {
            if let std::collections::hash_map::Entry::Vacant(slot) = links.entry(student.id.clone())
            {
                slot.insert(url);
                if student.id != current {
                    parent_links.push(student);
                }
            }
        }
        let raw_student = parsed.student.id;
        let first_page = StudentPage {
            response,
            student: current.clone(),
            raw_student,
        };
        let student = Student {
            id: current.clone(),
            name: parsed.student.name,
        };
        self.active = Some(ActivePortal {
            redirect,
            identities,
            links,
            landing_student: current.clone(),
            current: Some(current),
            first_page: Some(first_page),
        });
        Ok(Landing {
            student: Some(student),
            parent_links,
        })
    }
}

impl<H: PortalHttp, D: PortalDocuments> PortalTransport for PortalClient<H, D> {
    type Page = StudentPage;

    fn dashboard(&mut self, student: &str) -> Result<Dashboard<StudentPage>, SessionError> {
        let active = self.active.as_mut().ok_or(SessionError::Expired)?;
        let Some(requested) = active.identities.canonical(student).map(str::to_owned) else {
            return Err(SessionError::UnauthorizedStudent);
        };
        if let Some(page) = active.first_page.take()
            && page.student == requested
        {
            return Ok(Dashboard {
                student: Some(requested),
                page,
            });
        }
        let is_current = active.current.as_deref() == Some(&requested);
        let url = if let Some(link) = active.links.get(&requested) {
            link
        } else if is_current || (requested == active.landing_student && active.links.is_empty()) {
            // Some landing pages omit a checksummed link for their own student.
            active.redirect.endpoint()
        } else {
            return Err(SessionError::UnauthorizedStudent);
        };
        active.current = None;
        let response = self.http.get(url).map_err(session_error)?;
        let path = response
            .destination
            .as_str()
            .split('?')
            .next()
            .unwrap_or_default();
        if path.ends_with("/public") || path.ends_with("/login_desktop") {
            return Err(SessionError::Expired);
        }
        let parsed = self.documents.dashboard(&response.body)?;
        let owner = active.identities.verify(
            &requested,
            &parsed.student.id,
            parsed.current_navigation.as_deref(),
        )?;
        // Only a verified dashboard can refresh navigation for the known students.
        let mut refreshed_links = HashMap::new();
        for (student, url) in student_targets(&active.identities, parsed.navigation) {
            refreshed_links.entry(student.id).or_insert(url);
        }
        active.links.extend(refreshed_links);
        active.current = Some(owner.clone());
        let page = StudentPage {
            response,
            student: owner.clone(),
            raw_student: parsed.student.id,
        };
        Ok(Dashboard {
            student: Some(owner),
            page,
        })
    }
}

impl<H: PortalHttp, D> PortalClient<H, D> {
    fn ajax(
        &mut self,
        page: &StudentPage,
        fields: &AjaxFields,
        kind: AjaxKind,
    ) -> Result<Response, SessionError> {
        let active = self.active.as_ref().ok_or(SessionError::Expired)?;
        if active.current.as_deref() != Some(page.student.as_str())
            || fields.raw_student != page.raw_student
        {
            return Err(SessionError::StudentMismatch);
        }
        let request = DashboardFields {
            owner: &page.student,
            raw_id: &fields.raw_student,
            checksum: &fields.checksum,
            salt: &fields.salt,
            protected: &fields.protected,
            flow: &fields.flow,
            step: &fields.step,
        }
        .ajax(
            &page.student,
            active.redirect.session(),
            &fields.plugin,
            kind,
        )?;
        self.http
            .post_ajax(&request, &page.response.destination)
            .map_err(session_error)
    }
}

impl<H: PortalHttp, D: CalendarDocuments> PortalClient<H, D> {
    pub fn timetable(
        &mut self,
        page: &StudentPage,
        week: CalendarRange,
    ) -> Result<Timetable, SessionError> {
        if CalendarRange::school_week(week.bounds().0) != Ok(week) {
            return Err(SessionError::IncompleteDashboard);
        }
        self.calendar(page, week)
    }

    fn calendar(
        &mut self,
        page: &StudentPage,
        range: CalendarRange,
    ) -> Result<Timetable, SessionError> {
        let fields = self.documents.calendar_fields(&page.response.body)?;
        let response = self.ajax(page, &fields, AjaxKind::Calendar(range))?;
        let rows = self.documents.calendar_rows(&response.body)?;
        Timetable::verify(range, rows).map_err(|_| SessionError::IncompleteDashboard)
    }
}

impl<H: PortalHttp, D: GradeDocuments> PortalClient<H, D> {
    pub fn grades(&mut self, page: &StudentPage) -> Result<Gradebook, SessionError> {
        self.grades_with_preview(page, |_| {})
    }

    fn grades_with_preview(
        &mut self,
        page: &StudentPage,
        preview: impl FnOnce(Gradebook),
    ) -> Result<Gradebook, SessionError> {
        if self
            .active
            .as_ref()
            .and_then(|active| active.current.as_deref())
            != Some(page.student.as_str())
        {
            return Err(SessionError::StudentMismatch);
        }
        let [first, second] = self.documents.semester_sources(&page.response.body);
        let pending = || Err(SessionError::IncompleteDashboard);
        let (first, second) = if matches!(&first, Ok(ReportSource::Ajax(_)))
            && matches!(&second, Ok(ReportSource::Inline(_)))
        {
            let second = keep_report(self.semester_report(page, Period::Second, second))?;
            if let Ok(rows) = &second
                && !rows.is_empty()
            {
                preview(Gradebook::new(pending(), Ok(rows.clone())));
            }
            let first = keep_report(self.semester_report(page, Period::First, first))?;
            (first, second)
        } else {
            let first = keep_report(self.semester_report(page, Period::First, first))?;
            if let Ok(rows) = &first
                && !rows.is_empty()
            {
                preview(Gradebook::new(Ok(rows.clone()), pending()));
            }
            let second = keep_report(self.semester_report(page, Period::Second, second))?;
            (first, second)
        };
        let mut book = Gradebook::new(first, second);
        if let (Err(error), Err(_)) = (&book.first, &book.second) {
            book.unassigned = self
                .documents
                .unassigned_report(&page.response.body)
                .filter(|rows| !rows.is_empty())
                .ok_or(*error)?;
        }
        Ok(book)
    }

    fn semester_report(
        &mut self,
        page: &StudentPage,
        period: Period,
        source: Result<ReportSource, SessionError>,
    ) -> Result<Vec<Subject>, SessionError> {
        let rows = match source? {
            ReportSource::Inline(rows) => rows,
            ReportSource::Ajax(fields) => {
                let response = self.ajax(page, &fields, AjaxKind::Report)?;
                let mut rows = self.documents.report_rows(&response.body, period)?;
                super::documents::classify_ajax_subjects(&page.response.body, &mut rows);
                rows
            }
            ReportSource::Unavailable => return Err(SessionError::IncompleteDashboard),
        };
        if rows.iter().any(|subject| {
            subject.label.trim().is_empty()
                || subject
                    .marks
                    .iter()
                    .any(|mark| mark.period != period && mark.period != Period::Unknown)
        }) {
            return Err(SessionError::IncompleteDashboard);
        }
        Ok(rows)
    }
}

impl<H: PortalHttp, D: OverviewDocuments + CalendarDocuments> PortalClient<H, D> {
    pub fn overview(
        &mut self,
        page: &StudentPage,
        today: LocalDate,
    ) -> Result<Overview, SessionError> {
        self.overview_with_preview(page, today, |_| {})
    }

    fn overview_with_preview(
        &mut self,
        page: &StudentPage,
        today: LocalDate,
        preview: impl FnOnce(&Overview),
    ) -> Result<Overview, SessionError> {
        let active = self.active.as_ref().ok_or(SessionError::Expired)?;
        if active.current.as_deref() != Some(page.student.as_str()) {
            return Err(SessionError::StudentMismatch);
        }
        let parsed = self.documents.overview(&page.response.body)?;
        if parsed.raw_student != page.raw_student {
            return Err(SessionError::StudentMismatch);
        }
        let mut overview = parsed.data;
        if overview.attendance.needs_calendar_details() {
            // Use one school-year calendar read when the dashboard rows don't
            // account for its totals. Keep available rows if it can't fill the gap.
            if overview.attendance.rows.as_ref().is_some_and(Vec::is_empty) {
                overview.attendance.rows = None;
            }
            preview(&overview);
            let rows = keep_report(self.attendance_calendar(page, today))?;
            if let Ok(rows) = rows {
                overview.attendance.accept_calendar_details(rows);
            }
        }
        Ok(overview)
    }

    fn attendance_calendar(
        &mut self,
        page: &StudentPage,
        today: LocalDate,
    ) -> Result<Vec<Absence>, SessionError> {
        let range =
            CalendarRange::school_year_to(today).map_err(|_| SessionError::IncompleteDashboard)?;
        let fields = self.documents.calendar_fields(&page.response.body)?;
        let response = self.ajax(page, &fields, AjaxKind::Calendar(range))?;
        let rows = self.documents.calendar_absences(&response.body)?;
        if rows.is_empty() || rows.iter().any(|row| !range.contains(row.date)) {
            return Err(SessionError::IncompleteDashboard);
        }
        Ok(rows)
    }

    fn load_current_overview(
        &mut self,
        page: &StudentPage,
        preview: impl FnOnce(&Overview),
    ) -> Result<PortalData, SessionError> {
        let seconds = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let (today, _) =
            school_time_at_unix_seconds(seconds).ok_or(SessionError::IncompleteDashboard)?;
        self.overview_with_preview(page, today, preview)
            .map(Box::new)
            .map(PortalData::Overview)
    }
}

fn keep_report<T>(
    report: Result<T, SessionError>,
) -> Result<Result<T, SessionError>, SessionError> {
    match report {
        Err(
            error @ (SessionError::Expired
            | SessionError::StudentMismatch
            | SessionError::UnauthorizedStudent
            | SessionError::RateLimited { .. }),
        ) => Err(error),
        report => Ok(report),
    }
}

impl<H: PortalHttp, D: PortalDocuments + CalendarDocuments + GradeDocuments + OverviewDocuments>
    AgendaTransport for PortalClient<H, D>
{
    type Query = PortalQuery;
    type Data = PortalData;

    fn merge_verified(mut fresh: PortalData, previous: Option<PortalData>) -> PortalData {
        match (&mut fresh, previous) {
            (PortalData::Grades(current), Some(PortalData::Grades(previous))) => {
                current.preserve_verified(previous);
            }
            (PortalData::Overview(current), Some(PortalData::Overview(previous))) => {
                current.preserve_verified(*previous);
            }
            _ => {}
        }
        fresh
    }

    fn fully_refreshed(data: &PortalData) -> bool {
        match data {
            PortalData::Overview(overview) => overview.fully_refreshed(),
            PortalData::Grades(book) => book.fresh(),
            PortalData::Timetable(_) => true,
        }
    }

    fn load(&mut self, page: &StudentPage, query: PortalQuery) -> Result<PortalData, SessionError> {
        match query {
            PortalQuery::Overview => self.load_current_overview(page, |_| {}),
            PortalQuery::Timetable(week) => self.timetable(page, week).map(PortalData::Timetable),
            PortalQuery::Grades => self.grades(page).map(PortalData::Grades),
            PortalQuery::TeacherCalendar(range) => {
                let (start, end) = range.bounds();
                if end.days_since(start) != 21 {
                    return Err(SessionError::IncompleteDashboard);
                }
                self.calendar(page, range).map(PortalData::Timetable)
            }
        }
    }

    fn load_with_preview(
        &mut self,
        page: &StudentPage,
        query: PortalQuery,
        preview: impl FnOnce(PortalData),
    ) -> Result<PortalData, SessionError> {
        match query {
            PortalQuery::Overview => self.load_current_overview(page, |overview| {
                preview(PortalData::Overview(Box::new(overview.clone())))
            }),
            PortalQuery::Grades => self
                .grades_with_preview(page, |book| preview(PortalData::Grades(book)))
                .map(PortalData::Grades),
            _ => self.load(page, query),
        }
    }
}

fn login_error(error: HttpError) -> LoginError {
    match error {
        HttpError::Unavailable => LoginError::Unavailable,
        HttpError::Expired | HttpError::Unexpected => LoginError::UnexpectedResponse,
        HttpError::RateLimited(retry_after) => LoginError::RateLimited { retry_after },
    }
}

fn session_error(error: HttpError) -> SessionError {
    match error {
        HttpError::Unavailable => SessionError::Unavailable,
        HttpError::Expired => SessionError::Expired,
        HttpError::Unexpected => SessionError::IncompleteDashboard,
        HttpError::RateLimited(retry_after) => SessionError::RateLimited { retry_after },
    }
}
