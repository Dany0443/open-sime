//! Extracts portal data using selectors covered by the sanitized fixtures.

use scraper::{ElementRef, Html, Selector};
use serde::Deserialize;

use crate::{
    attendance::{Absence, ReportedTotals, Status},
    grades::{Grade, Period, Scale, descriptor_subject, parse_token},
    overview::{AttendanceReport, Overview, Profile, RecentGrade},
    subject::{Homework, RecordedMark, Subject},
    timetable::{Lesson, LocalDate, school_time_at_utc, shift_minutes},
};

use super::{
    Role, SessionError,
    client::{
        AjaxFields, CalendarDocuments, GradeDocuments, NavigationLink, OverviewDocuments,
        ParsedDashboard, ParsedOverview, PortalDocuments, ReportSource,
    },
    destination::PortalUrl,
    login::{LoginError, LoginFields, LoginForm, Student},
};

pub struct Documents;

const INCOMPLETE: SessionError = SessionError::IncompleteDashboard;

fn selector(value: &str) -> Selector {
    Selector::parse(value).expect("fixed portal selector")
}

fn attr<'a>(doc: &'a Html, query: &str, name: &str) -> Option<&'a str> {
    doc.select(&selector(query)).next()?.value().attr(name)
}

fn input<'a>(doc: &'a Html, id: &str) -> Option<&'a str> {
    attr(doc, &format!("input#{id}"), "value")
}

fn text(node: ElementRef<'_>) -> String {
    node.text().collect::<String>().trim().to_owned()
}

fn label(value: &str) -> Option<String> {
    let value = value.trim();
    (!value.is_empty()).then(|| value.to_owned())
}

// Decode character escapes emitted by APEX in quoted navigation targets.
fn unescape_apex(value: &str) -> Option<String> {
    let mut chars = value.chars();
    let mut result = String::with_capacity(value.len());
    while let Some(character) = chars.next() {
        if character != '\\' {
            result.push(character);
            continue;
        }
        let count = match chars.next()? {
            'u' => 4,
            'x' => 2,
            _ => return None,
        };
        let mut code = 0;
        for _ in 0..count {
            code = code * 16 + chars.next()?.to_digit(16)?;
        }
        result.push(char::from_u32(code)?);
    }
    Some(result)
}

impl PortalDocuments for Documents {
    fn dialog_link(&self, body: &str, role: Role) -> Result<String, LoginError> {
        let role = match role {
            Role::Parent => "1",
            Role::Student => "2",
        };
        let doc = Html::parse_document(body);
        let mut links = doc
            .select(&selector("a[href]"))
            .filter_map(|a| {
                let raw = a.value().attr("href")?;
                let target = raw
                    .split_once("apex.navigation.dialog('")
                    .or_else(|| raw.split_once("apex.theme42.dialog('"))?
                    .1
                    .split_once('\'')?
                    .0;
                let target = unescape_apex(target)?;
                if !target.split_once('?')?.0.ends_with("/login_desktop") {
                    return None;
                }
                let query = target.split_once('?')?.1;
                query
                    .split('&')
                    .any(|part| part.strip_prefix("p101_user_type=") == Some(role))
                    .then_some(target)
            })
            .collect::<Vec<_>>();
        links.sort();
        links.dedup();
        if links.len() != 1 {
            return Err(LoginError::UnexpectedResponse);
        }
        Ok(links.remove(0))
    }

    fn login_form(
        &self,
        body: &str,
        role: Role,
        username: &str,
        password: &str,
    ) -> Result<(String, LoginForm), LoginError> {
        let doc = Html::parse_document(body);
        let required = |id| input(&doc, id).ok_or(LoginError::UnexpectedResponse);
        let checksum = |name| attr(&doc, &format!("input[data-for='{name}']"), "value");
        let action =
            attr(&doc, "form#wwvFlowForm", "action").ok_or(LoginError::UnexpectedResponse)?;
        let fields = LoginFields {
            flow: required("pFlowId")?,
            step: required("pFlowStepId")?,
            instance: required("pInstance")?,
            submission: required("pPageSubmissionId")?,
            salt: required("pSalt")?,
            protected: required("pPageItemsProtected")?,
            reload: input(&doc, "pReloadOnSubmit"),
            role_checksum: checksum("P101_USER_TYPE"),
            role_name_checksum: checksum("P101_USER_TYPE_NAME"),
        };
        Ok((action.to_owned(), fields.form(role, username, password)?))
    }

    fn redirect_field(&self, response: &str) -> Result<String, LoginError> {
        #[derive(Deserialize)]
        struct Redirect {
            #[serde(rename = "redirectURL")]
            url: String,
        }
        serde_json::from_str::<Redirect>(response)
            .map(|redirect| redirect.url)
            .map_err(|_| LoginError::UnexpectedResponse)
    }

    fn dashboard(&self, body: &str) -> Result<ParsedDashboard, SessionError> {
        let doc = Html::parse_document(body);
        let id = input(&doc, "P1_ELEVE_ID").and_then(label).ok_or({
            if doc
                .select(&selector("input#P101_PASSWORD"))
                .next()
                .is_some()
            {
                SessionError::Expired
            } else {
                INCOMPLETE
            }
        })?;
        let mut current_navigation = None;
        let mut navigation = Vec::new();
        for li in doc.select(&selector("#t_TreeNav li")) {
            let Some(link) = li.select(&selector("a[href]")).next() else {
                continue;
            };
            let Some(href) = link.value().attr("href") else {
                continue;
            };
            let Some(student) = student_link_id(href) else {
                continue;
            };
            if li.value().attr("data-current") == Some("true")
                && current_navigation.replace(student.to_owned()).is_some()
            {
                return Err(INCOMPLETE);
            }
            navigation.push(NavigationLink {
                student: Student {
                    id: student,
                    name: label(&text(link)),
                },
                href: href.to_owned(),
            });
        }
        Ok(ParsedDashboard {
            student: Student {
                id,
                name: input(&doc, "P1_ELEVE").and_then(label),
            },
            current_navigation,
            navigation,
        })
    }
}

fn student_link_id(href: &str) -> Option<String> {
    let target = PortalUrl::student_link(href).ok()?;
    let url = reqwest::Url::parse(target.as_str()).ok()?;
    let mut student = None;
    let mut checksum = None;
    // The web and Android clients recognize both friendly ORDS parameters
    // as well as the legacy f?p argument.
    for (key, value) in url.query_pairs() {
        if key.eq_ignore_ascii_case("cs") {
            if checksum.replace(!value.is_empty()).is_some() {
                return None;
            }
        } else if key.eq_ignore_ascii_case("p1_eleve_id")
            || key.eq_ignore_ascii_case("user_eleve_id")
        {
            if student.replace(value.into_owned()).is_some() {
                return None;
            }
        } else if key.eq_ignore_ascii_case("p") && url.path() == "/ords/f" {
            let Some((prefix, id)) = value.rsplit_once(':') else {
                continue;
            };
            if prefix
                .rsplit(':')
                .next()
                .is_some_and(|item| item.eq_ignore_ascii_case("P1_ELEVE_ID"))
                && student.replace(id.to_owned()).is_some()
            {
                return None;
            }
        }
    }
    student.filter(|id| {
        checksum == Some(true)
            && !id.is_empty()
            && id
                .bytes()
                .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, b'_' | b'-'))
    })
}

fn ajax_fields(doc: &Html, plugin: &str) -> Result<AjaxFields, SessionError> {
    let field = |id| input(doc, id).or_else(|| attr(doc, &format!("input[name='{id}']"), "value"));
    let required = |id| field(id).map(str::to_owned).ok_or(INCOMPLETE);
    let flow_item = |query, default| {
        attr(doc, query, "value")
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .unwrap_or(default)
            .to_owned()
    };
    Ok(AjaxFields {
        raw_student: required("P1_ELEVE_ID")?,
        checksum: attr(doc, "input[data-for='P1_ELEVE_ID']", "value")
            .ok_or(INCOMPLETE)?
            .to_owned(),
        salt: required("pSalt")?,
        // Android and the web client accept an omitted page-level field.
        // The per-student checksum remains mandatory in the AJAX request.
        protected: field("pPageItemsProtected").unwrap_or_default().to_owned(),
        flow: flow_item("input#pFlowId, input[name='p_flow_id']", "104"),
        step: flow_item("input#pFlowStepId, input[name='p_flow_step_id']", "1"),
        plugin: plugin.to_owned(),
    })
}

fn calendar_plugin(doc: &Html) -> Option<String> {
    let mut plugin = None;
    for script in doc.select(&selector("script")) {
        let raw = script.text().collect::<String>();
        for call in raw.split("apex.widget.fullCalendar(").skip(1) {
            // Other APEX widgets can have their own ajaxIdentifier.
            let options = call.trim_start().strip_prefix('{')?.split_once(");")?.0;
            let (_, value) = options.split_once("\"ajaxIdentifier\"")?;
            let value = value.trim_start().strip_prefix(':')?.trim_start();
            let (value, _) = value.strip_prefix('"')?.split_once('"')?;
            if value.trim().is_empty() || plugin.is_some() {
                return None;
            }
            plugin = Some(unescape_apex(value)?);
        }
    }
    plugin
}

impl CalendarDocuments for Documents {
    fn calendar_fields(&self, body: &str) -> Result<AjaxFields, SessionError> {
        let doc = Html::parse_document(body);
        let plugin = calendar_plugin(&doc).ok_or(INCOMPLETE)?;
        ajax_fields(&doc, &plugin)
    }

    fn calendar_rows(&self, body: &str) -> Result<Vec<Option<Lesson>>, SessionError> {
        #[derive(Deserialize)]
        struct Event {
            start: String,
            end: String,
            title: String,
        }
        let events =
            serde_json::from_str::<Vec<serde_json::Value>>(body).map_err(|_| INCOMPLETE)?;
        // UNVERIFIED in the live capture. Use the same topic classes and
        // preference order as the web and Android calendar parsers.
        let topic_selectors = [selector(".lesson-homework"), selector(".lesson-line3")];
        Ok(events
            .into_iter()
            .map(|value| {
                let event = serde_json::from_value::<Event>(value).ok()?;
                let start = calendar_timestamp(&event.start)?;
                let end = calendar_timestamp(&event.end)?;
                if start.utc >= end.utc {
                    return None;
                }
                let (day, start_minute) = start.school;
                let end_minute = lesson_end_minute(day, end.school)?;
                let doc = Html::parse_fragment(&event.title);
                let field = |query| {
                    doc.select(&selector(query))
                        .next()
                        .and_then(|node| label(&text(node)))
                };
                let topic = topic_selectors.iter().find_map(|selector| {
                    let node = doc.select(selector).next()?;
                    let text = node
                        .text()
                        .flat_map(str::split_whitespace)
                        .collect::<Vec<_>>()
                        .join(" ");
                    (!text.is_empty()).then_some(text)
                });
                Some(Lesson {
                    day,
                    start_minute,
                    end_minute,
                    subject: field(".lesson-text-wrap")?,
                    room: field(".lesson-room"),
                    teacher: field(".lesson-teacher"),
                    topic,
                })
            })
            .collect())
    }

    fn calendar_absences(&self, body: &str) -> Result<Vec<Absence>, SessionError> {
        let events =
            serde_json::from_str::<Vec<serde_json::Value>>(body).map_err(|_| INCOMPLETE)?;
        let mut rows = std::collections::BTreeMap::new();
        let subject_selector = selector(".lesson-text-wrap");
        for event in events {
            let title = event
                .get("title")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default();
            let doc = Html::parse_fragment(title);
            let subject_element = doc.select(&subject_selector).next();
            let mut status = None;
            let classes = event
                .get("className")
                .into_iter()
                .chain(event.get("classNames"))
                .flat_map(|field| {
                    field
                        .as_array()
                        .map_or_else(|| std::slice::from_ref(field), Vec::as_slice)
                })
                .filter_map(serde_json::Value::as_str)
                .flat_map(str::split_whitespace)
                .chain(
                    subject_element
                        .into_iter()
                        .flat_map(|element| element.value().classes()),
                );
            for class in classes {
                let parsed = match class {
                    "motivat" | "absen-motivat" => Status::Excused,
                    "nemotivat" | "absen-nemotivat" | "absent-nemotivat" => Status::Unexcused,
                    _ => continue,
                };
                if status.is_some_and(|existing| existing != parsed) {
                    return Err(INCOMPLETE);
                }
                status = Some(parsed);
            }
            let Some(status) = status else {
                continue;
            };
            let subject = subject_element
                .and_then(|element| label(&text(element)))
                .ok_or(INCOMPLETE)?;
            let timestamp = |key| calendar_timestamp(event.get(key)?.as_str()?);
            let start = timestamp("start").ok_or(INCOMPLETE)?;
            let end = timestamp("end").ok_or(INCOMPLETE)?;
            if start.utc >= end.utc {
                return Err(INCOMPLETE);
            }
            let (date, minute) = start.school;
            let id = format!("{date}:{minute:04}:{subject}");
            if rows
                .get(&id)
                .is_some_and(|row: &Absence| row.status != status)
            {
                return Err(INCOMPLETE);
            }
            rows.insert(
                id.clone(),
                Absence {
                    id,
                    subject,
                    date,
                    lesson_number: None,
                    lesson_time: lesson_end_minute(date, end.school)
                        .filter(|&end_minute| end_minute > minute)
                        .map(|end_minute| (minute, end_minute)),
                    period: Period::Unknown,
                    status,
                },
            );
        }
        Ok(rows.into_values().collect())
    }
}

struct CalendarTimestamp {
    school: (LocalDate, u16),
    utc: (LocalDate, u16),
}

fn lesson_end_minute(day: LocalDate, (end_day, minute): (LocalDate, u16)) -> Option<u16> {
    if end_day == day {
        Some(minute)
    } else if minute == 0 && day.shift_days(1) == Some(end_day) {
        Some(24 * 60)
    } else {
        None
    }
}

fn calendar_timestamp(value: &str) -> Option<CalendarTimestamp> {
    let (day, time) = value.trim().split_once(['T', ' '])?;
    let day = day.parse().ok()?;
    let (clock, zone) = match time.find(['Z', '+', '-']) {
        Some(index) => {
            let (clock, zone) = time.split_at(index);
            (clock, Some(zone))
        }
        None => (time, None),
    };
    let (hour, rest) = clock.split_once(':')?;
    let (minute, seconds) = match rest.split_once(':') {
        Some((minute, seconds)) => (minute, Some(seconds)),
        None => (rest, None),
    };
    let (hour, minute) = (two_digits(hour)?, two_digits(minute)?);
    if hour >= 24 || minute >= 60 {
        return None;
    }
    if let Some(seconds) = seconds {
        let seconds = match seconds.split_once('.') {
            Some((seconds, fraction))
                if !fraction.is_empty() && fraction.bytes().all(|b| b.is_ascii_digit()) =>
            {
                seconds
            }
            Some(_) => return None,
            None => seconds,
        };
        if two_digits(seconds)? >= 60 {
            return None;
        }
    }
    let clock = hour * 60 + minute;
    if let Some(zone) = zone {
        let utc = shift_minutes(day, i32::from(clock) - utc_offset(zone)?)?;
        let school = school_time_at_utc(utc.0, utc.1)?;
        return Some(CalendarTimestamp { school, utc });
    }

    // Offsetless calendar values are school-local wall times. Neither a
    // skipped minute nor a repeated hour uniquely identifies an instant.
    let school = (day, clock);
    let mut utc = [120, 180].into_iter().filter_map(|offset| {
        let utc = shift_minutes(day, i32::from(clock) - offset)?;
        (school_time_at_utc(utc.0, utc.1) == Some(school)).then_some(utc)
    });
    let first = utc.next()?;
    utc.next()
        .is_none()
        .then_some(CalendarTimestamp { school, utc: first })
}

fn two_digits(value: &str) -> Option<u16> {
    if value.len() != 2 || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    value.parse().ok()
}

fn utc_offset(zone: &str) -> Option<i32> {
    if zone == "Z" {
        return Some(0);
    }
    let (sign, digits) = zone.split_at_checked(1)?;
    let sign = match sign {
        "+" => 1,
        "-" => -1,
        _ => return None,
    };
    let (hours, tail) = digits.split_at_checked(2)?;
    let hours = two_digits(hours)?;
    let minutes = if tail.is_empty() {
        0
    } else {
        two_digits(tail.strip_prefix(':').unwrap_or(tail))?
    };
    (hours < 24 && minutes < 60).then_some(sign * i32::from(hours * 60 + minutes))
}

fn portal_date(value: &str) -> Option<LocalDate> {
    if let Ok(date) = value.parse() {
        return Some(date);
    }
    let [day, month, year] = value.split('.').collect::<Vec<_>>().try_into().ok()?;
    format!("{year}-{month}-{day}").parse().ok()
}

fn thesis_label(value: &str) -> bool {
    value
        .split(|character: char| !character.is_alphanumeric())
        .any(|word| matches!(word.to_lowercase().as_str(), "teza" | "teză"))
}

fn marks(
    cell: ElementRef<'_>,
    period: Period,
    thesis: bool,
    offset: usize,
    descriptor: bool,
) -> Vec<RecordedMark> {
    // Read a leaf element once and retain plain text alongside wrapped marks.
    let sources = cell.descendants().filter_map(|node| {
        let (value, enclosing) = if let Some(element) = ElementRef::wrap(node) {
            if element == cell || element.child_elements().next().is_some() {
                return None;
            }
            (text(element), element)
        } else {
            let value = node.value().as_text()?;
            let parent = ElementRef::wrap(node.parent()?)?;
            if parent != cell && parent.child_elements().next().is_none() {
                return None;
            }
            (value.to_string(), parent)
        };
        let mut title = None;
        let mut is_thesis = thesis;
        for element in std::iter::once(enclosing)
            .chain(enclosing.ancestors().filter_map(ElementRef::wrap))
            .take_while(|element| *element != cell)
        {
            let tag = element.value();
            if matches!(tag.name(), "script" | "style" | "template") {
                return None;
            }
            // UNVERIFIED alternate metadata attributes mirror Android.
            title = title.or_else(|| {
                ["title", "data-date", "data-title", "aria-label"]
                    .into_iter()
                    .find_map(|name| tag.attr(name).filter(|value| !value.is_empty()))
            });
            is_thesis |= tag.classes().any(thesis_label);
        }
        Some((value, title, is_thesis))
    });
    let mut parsed = Vec::new();
    for (raw, title, thesis) in sources {
        let raw = raw.trim().trim_matches(',');
        let Some(whole) = parse_token(raw) else {
            continue;
        };
        let mut tokens = vec![whole];
        if descriptor {
            let group: Vec<_> = raw.split(',').map(str::trim).collect();
            if group.len() > 1
                && group
                    .iter()
                    .all(|code| !code.is_empty() && code.bytes().all(|byte| byte.is_ascii_digit()))
            {
                tokens = group.into_iter().filter_map(parse_token).collect();
            }
        } else if matches!(tokens[0].value, Grade::Other) {
            // Split only if every part is a known mark. Try separators that
            // preserve a decimal comma before checking a compact list.
            for separator in [", ", " ", ","] {
                let group: Vec<_> = raw.split(separator).filter_map(parse_token).collect();
                if group.len() > 1
                    && group
                        .iter()
                        .all(|token| !matches!(token.value, Grade::Other))
                {
                    tokens = group;
                    break;
                }
            }
        }
        let date = title.and_then(|title| {
            title
                .split(|character: char| {
                    !character.is_ascii_digit() && character != '.' && character != '-'
                })
                .find_map(|part| portal_date(part.trim_matches('.')))
        });
        let thesis = thesis || title.is_some_and(thesis_label);
        for token in tokens {
            parsed.push(RecordedMark {
                id: (offset + parsed.len()).to_string(),
                value: if descriptor {
                    Grade::Other
                } else {
                    token.value
                },
                label: token.label.to_owned(),
                date,
                period,
                thesis,
                assessment: title.filter(|_| date.is_none()).and_then(label),
            });
        }
    }
    parsed
}

fn report_header_matches(token: &str, name: &str) -> bool {
    let boundary = |index| matches!(token.as_bytes().get(index), None | Some(b'_' | b'-'));
    token.match_indices(name).any(|(start, matched)| {
        (start == 0 || boundary(start - 1)) && boundary(start + matched.len())
    })
}

struct ReportColumns {
    marks: &'static [&'static str],
    thesis: &'static [&'static str],
    average: &'static [&'static str],
    joined: bool,
}

// UNVERIFIED aliases and decorated headers mirror Android's report lookup.
const SEMESTER_COLUMNS: ReportColumns = ReportColumns {
    marks: &["LISTA_EVALUATION", "EVALUATION", "NOTE", "MARKS"],
    thesis: &["TEZA", "NOTA_TEZA", "THESIS"],
    average: &["MED_SEM", "MEDIA_SEM", "MEDIA"],
    joined: false,
};

// These columns appeared with joined decorations in the live AJAX report.
// The verified AJAX region supplies the semester, even without an ID suffix.
const AJAX_JOINED_COLUMNS: ReportColumns = ReportColumns {
    marks: &["LISTA_EVALUATION"],
    thesis: &["TEZA"],
    average: &["MED_SEM"],
    joined: true,
};

// UNVERIFIED combined-report aliases require an explicit semester number.
// An ordinary column cannot identify a term.
const COMBINED_COLUMNS: [ReportColumns; 2] = [
    ReportColumns {
        marks: &[
            "LISTA_EVALUATION_1",
            "LISTA_EVALUATION1",
            "EVAL_SEM1",
            "NOTE_SEM1",
            "SEM1_NOTE",
        ],
        thesis: &["TEZA_SEM1", "TEZA1", "NOTA_TEZA1"],
        average: &["MED_SEM1", "MED_SEM_1", "MEDIA_SEM1", "SEM1_MED"],
        joined: false,
    },
    ReportColumns {
        marks: &[
            "LISTA_EVALUATION_2",
            "LISTA_EVALUATION2",
            "EVAL_SEM2",
            "NOTE_SEM2",
            "SEM2_NOTE",
        ],
        thesis: &["TEZA_SEM2", "TEZA2", "NOTA_TEZA2"],
        average: &["MED_SEM2", "MED_SEM_2", "MEDIA_SEM2", "SEM2_MED"],
        joined: false,
    },
];

fn report_column_matches(token: &str, names: &[&str], joined_period: Option<Period>) -> bool {
    names.iter().any(|name| {
        report_header_matches(token, name) || (joined_period.is_some() && token.contains(name))
    }) && !COMBINED_COLUMNS
        .iter()
        .zip([Period::First, Period::Second])
        .filter(|(_, period)| Some(*period) != joined_period)
        .flat_map(|(columns, _)| {
            columns
                .marks
                .iter()
                .chain(columns.thesis)
                .chain(columns.average)
        })
        .any(|name| !names.contains(name) && report_header_matches(token, name))
}

fn report(
    scope: ElementRef<'_>,
    period: Period,
    columns: &ReportColumns,
) -> Result<Vec<Subject>, SessionError> {
    let mut subjects = Vec::new();
    let mut has_evaluations = false;
    for row in scope.select(&selector("tr")) {
        if scope.value().name() == "table"
            && row
                .ancestors()
                .filter_map(ElementRef::wrap)
                .find(|element| element.value().name() == "table")
                != Some(scope)
        {
            continue;
        }
        let cell = |names: &[&str], joined_period| {
            let mut matches = row.child_elements().filter(|cell| {
                cell.value().name() == "td"
                    && cell.value().attr("headers").is_some_and(|headers| {
                        headers.split_ascii_whitespace().any(|token| {
                            report_column_matches(&token.to_ascii_uppercase(), names, joined_period)
                        })
                    })
            });
            let value = matches.next();
            if matches.next().is_some() {
                return Err(INCOMPLETE);
            }
            Ok(value)
        };
        // UNVERIFIED alternate subject and teacher headings mirror Android.
        let Some(subject) = cell(&["DISCIPLINA", "DISCIPLINE", "MATERIA", "OBIECT"], None)?
            .and_then(|cell| label(&text(cell)))
        else {
            continue;
        };
        let descriptor = descriptor_subject(&subject);
        let joined = columns.joined.then_some(period);
        let evaluations = cell(columns.marks, joined)?;
        let average = cell(columns.average, joined)?;
        let mut grades =
            evaluations.map_or_else(Vec::new, |cell| marks(cell, period, false, 0, descriptor));
        if let Some(thesis) = cell(columns.thesis, joined)? {
            grades.extend(marks(thesis, period, true, grades.len(), descriptor));
        }
        // An average-only row is valid within a grade report. An average-only
        // table cannot establish that the semester's marks were supplied.
        if evaluations.is_none() && grades.is_empty() {
            if average.is_none() {
                continue;
            }
        } else if evaluations.is_some() || !columns.joined {
            // The joined-header fallback must find the semester's main grade
            // column. A thesis alone cannot establish that it found the report.
            has_evaluations = true;
        }
        // The web view shows undated marks first, followed by ascending dates.
        grades.sort_by_key(|mark| mark.date);
        let scale = if descriptor {
            Scale::Descriptor
        } else if !grades.is_empty()
            && grades
                .iter()
                .all(|mark| matches!(mark.value, Grade::Qualitative(_)))
        {
            Scale::Qualitative
        } else {
            Scale::Numeric
        };
        subjects.push(Subject {
            label: subject,
            teacher: cell(&["PROFESOR", "CADRU", "TEACHER"], None)?
                .and_then(|cell| label(&text(cell))),
            scale,
            reported_average: average.and_then(|cell| {
                let value = text(cell);
                match parse_token(&value)?.value {
                    Grade::Numeric(average) => Some(average),
                    _ => None,
                }
            }),
            marks: grades,
        });
    }
    if has_evaluations {
        Ok(subjects)
    } else {
        Err(INCOMPLETE)
    }
}

fn personal_development(subject: &str) -> bool {
    let label = subject.trim().trim_end_matches(':').to_lowercase();
    let mut words = label.split_whitespace();
    matches!(words.next(), Some("dezvoltare" | "dezvoltarea"))
        && matches!(words.next(), Some("personală" | "personala"))
        && words.next().is_none()
}

fn uses_personal_descriptors(doc: &Html) -> bool {
    let Some(class) = input(doc, "P1_CLASS_NAME") else {
        return false;
    };
    let class = class.trim().to_ascii_lowercase();
    let class = class.strip_prefix("clasa ").unwrap_or(&class).trim_start();
    let class = class.strip_prefix("a ").unwrap_or(class).trim_start();
    let numeric = class.split(|c: char| !c.is_ascii_digit()).next();
    let roman = class
        .split(|c: char| !matches!(c, 'i' | 'v' | 'x' | '0'..='9'))
        .next();
    matches!(numeric, Some("9" | "12")) || matches!(roman, Some("ix" | "xii"))
}

fn classify_subjects(doc: &Html, rows: &mut [Subject]) {
    if !uses_personal_descriptors(doc) {
        return;
    }
    for subject in rows.iter_mut().filter(|s| personal_development(&s.label)) {
        subject.scale = Scale::Descriptor;
        subject.reported_average = None;
        for mark in &mut subject.marks {
            mark.value = Grade::Other;
        }
    }
}

// AJAX rows carry no class. Use the verified dashboard that supplied this report.
pub(super) fn classify_ajax_subjects(dashboard: &str, rows: &mut [Subject]) {
    if rows.iter().any(|s| personal_development(&s.label)) {
        classify_subjects(&Html::parse_document(dashboard), rows);
    }
}

fn inline_report(doc: &Html, period: Period, number: u8) -> Option<Vec<Subject>> {
    // UNVERIFIED alternate IDs match the explicit semester regions in Android.
    for id in [
        format!("sem{number}"),
        format!("SEMESTER_REG_{number}"),
        format!("R_SEM{number}"),
    ] {
        let region = selector(&format!("[id='{id}' i]"));
        let mut regions = doc.select(&region);
        if let Some(scope) = regions.next() {
            if regions.next().is_some() {
                return None;
            }
            if let Ok(rows) = report(scope, period, &SEMESTER_COLUMNS) {
                return Some(rows);
            }
        }
    }
    // UNVERIFIED scoped region IDs also appear in Android's fallback list.
    for alias in [format!("semester_reg_{number}"), format!("sem_{number}")] {
        let selector = selector(&format!("[id*='{alias}' i]"));
        let mut reports = doc.select(&selector).filter_map(|scope| {
            let id = scope.value().attr("id")?.to_ascii_lowercase();
            let matches = id.match_indices(&alias).any(|(start, value)| {
                (start == 0 || matches!(id.as_bytes()[start - 1], b'_' | b'-'))
                    && matches!(
                        id.as_bytes().get(start + value.len()),
                        None | Some(b'_' | b'-')
                    )
            });
            if !matches {
                return None;
            }
            report(scope, period, &SEMESTER_COLUMNS).ok()
        });
        if let Some(rows) = reports.next() {
            return reports.next().is_none().then_some(rows);
        }
    }
    None
}

fn unique_report(doc: &Html, period: Period, columns: &ReportColumns) -> Option<Vec<Subject>> {
    let table = selector("table");
    let mut tables = doc
        .select(&table)
        .filter_map(|table| report(table, period, columns).ok());
    let rows = tables.next()?;
    tables.next().is_none().then_some(rows)
}

fn report_plugin(doc: &Html, number: u8) -> Option<String> {
    let region = format!("\"sem{number}\"");
    let mut found = None;
    for script in doc.select(&selector("script")) {
        let body = script.text().collect::<String>();
        for arguments in body.split("apex.widget.report.init(").skip(1) {
            let Some(plugin_arg) = arguments
                .trim_start()
                .strip_prefix(&region)
                .and_then(|rest| rest.trim_start().strip_prefix(','))
            else {
                continue;
            };
            let (plugin, _) = plugin_arg.trim_start().strip_prefix('"')?.split_once('"')?;
            if plugin.trim().is_empty() || found.is_some() {
                return None;
            }
            found = Some(unescape_apex(plugin)?);
        }
    }
    found
}

impl GradeDocuments for Documents {
    fn semester_sources(&self, body: &str) -> [Result<ReportSource, SessionError>; 2] {
        let doc = Html::parse_document(body);
        [(Period::First, 1), (Period::Second, 2)].map(|(period, number)| {
            if let Some(mut rows) = inline_report(&doc, period, number)
                .or_else(|| unique_report(&doc, period, &COMBINED_COLUMNS[usize::from(number - 1)]))
            {
                classify_subjects(&doc, &mut rows);
                return Ok(ReportSource::Inline(rows));
            }
            match report_plugin(&doc, number) {
                Some(plugin) => ajax_fields(&doc, &plugin).map(ReportSource::Ajax),
                None => Ok(ReportSource::Unavailable),
            }
        })
    }

    fn unassigned_report(&self, body: &str) -> Option<Vec<Subject>> {
        let doc = Html::parse_document(body);
        // A unique grade table without period evidence can still supply marks.
        let mut rows = unique_report(&doc, Period::Unknown, &SEMESTER_COLUMNS)?;
        classify_subjects(&doc, &mut rows);
        Some(rows)
    }

    fn report_rows(&self, body: &str, period: Period) -> Result<Vec<Subject>, SessionError> {
        let doc = Html::parse_fragment(body);
        report(doc.root_element(), period, &SEMESTER_COLUMNS).or_else(|error| {
            let columns = match period {
                Period::First => &COMBINED_COLUMNS[0],
                Period::Second => &COMBINED_COLUMNS[1],
                Period::Unknown => return Err(error),
            };
            if doc.select(&selector("table")).next().is_none()
                && doc.select(&selector(".nodatafound")).next().is_some()
            {
                return Ok(Vec::new());
            }
            unique_report(&doc, period, columns)
                .or_else(|| unique_report(&doc, period, &AJAX_JOINED_COLUMNS))
                .ok_or(error)
        })
    }
}

impl OverviewDocuments for Documents {
    fn overview(&self, body: &str) -> Result<ParsedOverview, SessionError> {
        let doc = Html::parse_document(body);
        let field = |id| input(&doc, id).and_then(label);
        let period =
            match input(&doc, "P1_SEMESTER_ID").or_else(|| input(&doc, "P1_SEMESTER_NUMBER")) {
                Some("1") => Period::First,
                Some("2") => Period::Second,
                _ => Period::Unknown,
            };
        let totals = |total, excused, unexcused| {
            Some(ReportedTotals {
                total: input(&doc, total)?.parse().ok()?,
                excused: input(&doc, excused).and_then(|x| x.parse().ok()),
                unexcused: input(&doc, unexcused).and_then(|x| x.parse().ok()),
            })
        };
        let mut attendance = AttendanceReport {
            first: totals("P1_TOTAL_ABSENCES1", "P1_MOTIVATED", "P1_UNMOTIVATED"),
            second: totals("P1_TOTAL_ABSENCES2", "P1_MOTIVATED2", "P1_UNMOTIVATED2"),
            rows: input(&doc, "P1_JSON_ABSENCES").and_then(absences),
        };
        attendance.assign_unambiguous_period();
        let mut inline_grades = [
            inline_report(&doc, Period::First, 1),
            inline_report(&doc, Period::Second, 2),
        ];
        for rows in inline_grades.iter_mut().flatten() {
            classify_subjects(&doc, rows);
        }
        Ok(ParsedOverview {
            raw_student: field("P1_ELEVE_ID").ok_or(INCOMPLETE)?,
            data: Overview {
                profile: Profile {
                    name: field("P1_ELEVE"),
                    class_name: field("P1_CLASS_NAME"),
                    school_name: field("P1_INSTITUTION_NAME"),
                    class_master: field("P1_DIRIGINTE"),
                    // UNVERIFIED in the sanitized fixtures. The web and Android
                    // parsers already recognize this optional dashboard item.
                    study_year: field("P1_STUDY_YEAR"),
                    birth_date: input(&doc, "P1_BIRTH_DATE")
                        .and_then(|value| portal_date(value.trim())),
                    // UNVERIFIED alternate item retained from the web parser.
                    enrollment_status: field("P1_STATUS").or_else(|| field("P1_ELEVE_STATUS")),
                },
                current_period: period,
                inline_grades,
                recent_grades: input(&doc, "P1_LAST_3_EVAL_LIST")
                    .and_then(|raw| recent(raw, uses_personal_descriptors(&doc))),
                homework: input(&doc, "P1_HOMEWORK").and_then(homework),
                attendance,
                has_cached_sections: false,
            },
        })
    }
}

fn homework(raw: &str) -> Option<Vec<Homework>> {
    let doc = Html::parse_fragment(raw);
    let spans = selector("span");
    let mut due = None;
    let mut rows = Vec::new();
    for item in doc.select(&selector("b, ul > li")) {
        if item
            .ancestors()
            .filter_map(ElementRef::wrap)
            .any(|element| element.value().name() == "li")
        {
            continue;
        }
        if item.value().name() == "b" {
            due = portal_date(&text(item));
            continue;
        }
        let mut fields = item.select(&spans);
        let subject = text(fields.next()?);
        let description = fields
            .next()?
            .text()
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        rows.push(Homework {
            subject: label(subject.trim_end_matches(':'))?,
            description: label(&description)?,
            due,
        });
    }
    (!rows.is_empty()).then_some(rows)
}

fn recent(raw: &str, personal_descriptors: bool) -> Option<Vec<RecentGrade>> {
    let doc = Html::parse_fragment(raw);
    let rows = doc
        .select(&selector("li"))
        .enumerate()
        .map(|(index, row)| {
            let field = |query| row.select(&selector(query)).next().map(text);
            let (subject, date, value) = match (
                field(".eval-discipline"),
                field(".eval-date"),
                field(".grade"),
            ) {
                (Some(subject), date, Some(value)) => {
                    let subject = label(subject.trim_end_matches(':'))?;
                    (subject, date.as_deref().and_then(portal_date), value)
                }
                _ => {
                    // The portal also includes plain-text rows in the same list.
                    let plain = row.text().collect::<Vec<_>>().join(" ");
                    let (date, rest) = plain.trim().split_once(char::is_whitespace)?;
                    let (subject, value) = rest.rsplit_once(':')?;
                    (
                        label(subject)?,
                        Some(portal_date(date)?),
                        value.trim().to_owned(),
                    )
                }
            };
            let token = parse_token(&value)?;
            let value = if descriptor_subject(&subject)
                || (personal_descriptors && personal_development(&subject))
            {
                Grade::Other
            } else {
                token.value
            };
            Some(RecentGrade {
                subject,
                mark: RecordedMark {
                    id: index.to_string(),
                    value,
                    label: token.label.to_owned(),
                    date,
                    period: Period::Unknown,
                    thesis: false,
                    assessment: None,
                },
            })
        })
        .collect::<Option<Vec<_>>>()?;
    (!rows.is_empty()).then_some(rows)
}

fn absences(raw: &str) -> Option<Vec<Absence>> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum LessonOrder {
        Number(u32),
        Text(String),
    }
    #[derive(Deserialize)]
    struct Row {
        #[serde(rename = "lessonDate")]
        date: String,
        #[serde(rename = "lessonOrderId")]
        order: LessonOrder,
        discipliny: String,
        #[serde(rename = "absenceName")]
        status: String,
    }
    serde_json::from_str::<Vec<Row>>(raw)
        .ok()?
        .into_iter()
        .map(|row| {
            let date = portal_date(&row.date)?;
            let subject = label(&row.discipliny)?;
            let order = match row.order {
                LessonOrder::Number(order) => order,
                LessonOrder::Text(order) => order.trim().parse().ok()?,
            };
            let status = match row.status.as_str() {
                "motivat" => Status::Excused,
                "nemotivat" => Status::Unexcused,
                _ => Status::Unknown,
            };
            Some(Absence {
                id: format!("{date}:{order}:{subject}"),
                subject,
                date,
                lesson_number: (order != 0).then_some(order),
                lesson_time: None,
                period: Period::Unknown,
                status,
            })
        })
        .collect()
}
