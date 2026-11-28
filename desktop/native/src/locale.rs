//! User-facing Rust strings, using the web translations where they have an equivalent.

use eframe::egui;
use open_sime_native::timetable::LocalDate;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Locale {
    #[default]
    Ro,
    Ru,
    En,
}

impl Locale {
    pub fn current(ctx: &egui::Context) -> Self {
        ctx.data_mut(|data| data.get_temp(egui::Id::new("locale")).unwrap_or_default())
    }

    pub fn apply(self, ctx: &egui::Context) {
        ctx.data_mut(|data| data.insert_temp(egui::Id::new("locale"), self));
    }

    pub const fn index(self) -> usize {
        match self {
            Self::Ro => 0,
            Self::Ru => 1,
            Self::En => 2,
        }
    }

    pub fn format(self, text: Message, values: &[(&str, String)]) -> String {
        let mut output = String::new();
        let mut remaining = self.text(text);
        // Replace placeholders in the translation template only. Portal text stays literal.
        while let Some((prefix, after_brace)) = remaining.split_once('{') {
            let Some((name, suffix)) = after_brace.split_once('}') else {
                break;
            };
            output.push_str(prefix);
            if let Some((_, value)) = values.iter().find(|(key, _)| *key == name) {
                output.push_str(value);
            } else {
                output.push('{');
                output.push_str(name);
                output.push('}');
            }
            remaining = suffix;
        }
        output.push_str(remaining);
        output
    }

    pub fn plural(self, count: usize, [one, few, many]: [Message; 3]) -> String {
        let key = match self {
            Self::Ru if count % 10 == 1 && count % 100 != 11 => one,
            Self::Ru if (2..=4).contains(&(count % 10)) && !(12..=14).contains(&(count % 100)) => {
                few
            }
            Self::Ru => many,
            _ if count == 1 => one,
            _ => many,
        };
        self.format(key, &[("count", count.to_string())])
    }

    pub fn lesson_count(self, count: usize) -> String {
        self.plural(
            count,
            [
                Message::LessonCountOne,
                Message::LessonCountFew,
                Message::LessonCountMany,
            ],
        )
    }

    pub fn sync_age(self, seconds: u64) -> String {
        if seconds < 45 {
            return self.text(Message::SyncJustNow).to_owned();
        }
        let minutes = seconds / 60 + u64::from(seconds % 60 >= 30);
        match minutes {
            0..=59 => self.format(Message::SyncAgoMinutes, &[("count", minutes.to_string())]),
            60..=1439 => self.format(
                Message::SyncAgoHours,
                &[("count", (minutes / 60).to_string())],
            ),
            _ => self.plural(
                (minutes / 1440) as usize,
                [
                    Message::SyncAgoDaysOne,
                    Message::SyncAgoDaysFew,
                    Message::SyncAgoDaysMany,
                ],
            ),
        }
    }

    pub fn weekdays_short(self) -> [&'static str; 5] {
        SHORT_DAYS[self.index()]
    }

    pub fn short_month(self, day: LocalDate) -> &'static str {
        SHORT_MONTHS[self.index()][usize::from(day.month_and_day().0 - 1)]
    }

    pub fn short_date(self, day: LocalDate) -> String {
        let number = day.month_and_day().1;
        format!("{number} {}", self.short_month(day))
    }

    pub fn long_date(self, day: LocalDate) -> String {
        let (month, number) = day.month_and_day();
        format!(
            "{}, {number} {}",
            DAYS[self.index()][usize::try_from(day.days_since_monday()).unwrap()],
            MONTHS[self.index()][usize::from(month - 1)],
        )
    }

    pub fn relative_day(self, day: LocalDate, today: LocalDate) -> String {
        match day.days_since(today) {
            0 => self.text(Message::Today).to_owned(),
            1 => self.text(Message::Tomorrow).to_owned(),
            -1 => self.text(Message::Yesterday).to_owned(),
            days if days > 0 => self.plural(
                days as usize,
                [Message::InDaysOne, Message::InDaysFew, Message::InDaysMany],
            ),
            days => self.plural(
                days.unsigned_abs() as usize,
                [
                    Message::DaysAgoOne,
                    Message::DaysAgoFew,
                    Message::DaysAgoMany,
                ],
            ),
        }
    }

    pub fn minutes(self, total: u16) -> String {
        match (total / 60, total % 60) {
            (0, min) => self.format(Message::UnitMin, &[("mins", min.to_string())]),
            (hours, 0) => self.format(Message::UnitH, &[("hours", hours.to_string())]),
            (hours, min) => self.format(
                Message::UnitHMin,
                &[("hours", hours.to_string()), ("rest", min.to_string())],
            ),
        }
    }

    pub fn decimal(self, value: String) -> String {
        if self == Self::En {
            value
        } else {
            value.replace('.', ",")
        }
    }
}

const SHORT_DAYS: [[&str; 5]; 3] = [
    ["Lu", "Ma", "Mi", "Jo", "Vi"],
    ["Пн", "Вт", "Ср", "Чт", "Пт"],
    ["Mon", "Tue", "Wed", "Thu", "Fri"],
];
const DAYS: [[&str; 7]; 3] = [
    [
        "Luni",
        "Marți",
        "Miercuri",
        "Joi",
        "Vineri",
        "Sâmbătă",
        "Duminică",
    ],
    [
        "Понедельник",
        "Вторник",
        "Среда",
        "Четверг",
        "Пятница",
        "Суббота",
        "Воскресенье",
    ],
    [
        "Monday",
        "Tuesday",
        "Wednesday",
        "Thursday",
        "Friday",
        "Saturday",
        "Sunday",
    ],
];
const MONTHS: [[&str; 12]; 3] = [
    [
        "ianuarie",
        "februarie",
        "martie",
        "aprilie",
        "mai",
        "iunie",
        "iulie",
        "august",
        "septembrie",
        "octombrie",
        "noiembrie",
        "decembrie",
    ],
    [
        "января",
        "февраля",
        "марта",
        "апреля",
        "мая",
        "июня",
        "июля",
        "августа",
        "сентября",
        "октября",
        "ноября",
        "декабря",
    ],
    [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ],
];
const SHORT_MONTHS: [[&str; 12]; 3] = [
    [
        "ian", "feb", "mar", "apr", "mai", "iun", "iul", "aug", "sep", "oct", "nov", "dec",
    ],
    [
        "янв", "фев", "мар", "апр", "май", "июн", "июл", "авг", "сен", "окт", "ноя", "дек",
    ],
    [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ],
];

macro_rules! strings {
    ($($key:ident => [$ro:literal, $ru:literal, $en:literal]),+ $(,)?) => {
        #[derive(Clone, Copy, Eq, PartialEq)]
        pub enum Message { $($key),+ }
        #[cfg(test)]
        const ALL: &[Message] = &[$(Message::$key),+];
        impl Locale {
            pub const fn text(self, key: Message) -> &'static str {
                let translations = match key { $(Message::$key => [$ro, $ru, $en]),+ };
                translations[self.index()]
            }
        }
    };
}

strings! {
    AbsExcused => ["Motivate", "Уважительные", "Excused"],
    AbsStatusExcused => ["Motivată", "Уважительная", "Excused"],
    AbsStatusUnexcused => ["Nemotivată", "Неуважительная", "Unexcused"],
    AbsStatusUnknown => ["Neclasificată", "Не классифицировано", "Unclassified"],
    AbsUnexcused => ["Nemotivate", "Неуважительные", "Unexcused"],
    AccountMenuAria => ["Cont utilizator", "Профиль пользователя", "User account"],
    AllHomework => ["Toate temele", "Все задания", "All homework"],
    AllMarks => ["Toate notele", "Все оценки", "All grades"],
    AttendanceCounts => ["Motivate: {excused} · Nemotivate: {unexcused}", "Уважительные: {excused} · Неуважительные: {unexcused}", "Excused: {excused} · Unexcused: {unexcused}"],
    SubjectKnownAbsences => ["Absențe din înregistrările disponibile", "Пропуски из доступных записей", "Absences in available records"],
    SubjectKnownAbsenceCounts => ["Motivate: {excused} · Nemotivate: {unexcused} · Neclasificate: {unknown}", "Уважительные: {excused} · Неуважительные: {unexcused} · Не классифицированы: {unknown}", "Excused: {excused} · Unexcused: {unexcused} · Unclassified: {unknown}"],
    AttendanceIncomplete => ["Detaliile absențelor sunt incomplete sau indisponibile.", "Данные о пропусках неполные или недоступны.", "Attendance details are incomplete or unavailable."],
    AuthFailed => ["Autentificarea nu a reușit. Încearcă din nou.", "Не удалось войти. Попробуйте ещё раз.", "Sign-in failed. Try again."],
    AuthLead => ["Folosește contul tău de pe agenda.sime.md.", "Используйте свою учётную запись agenda.sime.md.", "Use your agenda.sime.md account."],
    AuthMissing => ["Completează numele de utilizator și parola.", "Введите имя пользователя и пароль.", "Enter your username and password."],
    AuthForgetFailed => ["Sesiunea salvată nu a putut fi ștearsă de pe acest dispozitiv.", "Не удалось удалить сохранённый сеанс с этого устройства.", "Could not remove the saved session from this device."],
    AuthRemember => ["Păstrează sesiunea pe acest dispozitiv", "Сохранить сеанс на этом устройстве", "Keep me signed in on this device"],
    AuthRememberFailed => ["Te-ai autentificat, dar sesiunea nu a putut fi salvată pe dispozitiv.", "Вход выполнен, но сохранить сеанс на устройстве не удалось.", "You signed in, but the session could not be saved on this device."],
    AuthRestoring => ["Se restabilește sesiunea…", "Восстанавливаем сеанс…", "Restoring session…"],
    AuthRestoreFailed => ["Sesiunea salvată nu a putut fi restabilită. Încearcă să te autentifici.", "Не удалось восстановить сеанс. Попробуйте войти.", "Could not restore your saved session. Try signing in."],
    AuthStartFailed => ["Autentificarea nu a putut porni.", "Не удалось начать вход.", "Could not start sign-in."],
    AuthTitle => ["Autentificare", "Вход в аккаунт", "Sign in"],
    BandGood => ["Bine", "Хорошо", "Good"],
    BandLow => ["Insuficient", "Неудовлетворительно", "Insufficient"],
    BandOk => ["Suficient", "Удовлетворительно", "Sufficient"],
    BandTop => ["Excelent", "Отлично", "Excellent"],
    BreakBadge => ["Pauză", "Перемена", "Break"],
    BreakText => ["Pauză {time}", "Перемена {time}", "Break {time}"],
    ClassMasterLabel => ["Diriginte", "Классный руководитель", "Class master"],
    CloseBtn => ["Închide", "Закрыть", "Close"],
    ContrastDesc => ["Borduri accentuate și contrast ridicat", "Чёткие границы и повышенная контрастность текста", "Stronger borders and increased text contrast"],
    ContrastTitle => ["Contrast sporit", "Высокий контраст", "High contrast"],
    DataUnavailable => ["Date indisponibile.", "Данные недоступны.", "Data unavailable."],
    DeviceSession => ["Poți păstra o sesiune validă pe acest dispozitiv din ecranul de autentificare.", "Сохранить действующий сеанс на этом устройстве можно при входе.", "You can keep a valid session on this device from the sign-in screen."],
    Discipline => ["Disciplină", "Предмет", "Subject"],
    EndedBadge => ["Încheiat", "Завершено", "Ended"],
    ErrInvalidCredentials => ["Numele de utilizator sau parola sunt incorecte.", "Неверное имя пользователя или пароль.", "Incorrect username or password."],
    ErrSessionExpired => ["Sesiunea a expirat. Autentifică-te din nou.", "Сессия истекла. Войдите снова.", "Your session has expired. Please sign in again."],
    FetchFailed => ["Date indisponibile. Încearcă să actualizezi.", "Данные недоступны. Попробуйте обновить.", "Data unavailable. Try refreshing."],
    FirstLessonStartsIn => ["Prima oră începe în {time}", "Первый урок начнётся через {time}", "First lesson starts in {time}"],
    FreeDayBadge => ["Liber", "Свободный день", "Day off"],
    GeneralAverageEstimated => ["Media generală (estimată)", "Средний балл (расчётный)", "General GPA (estimated)"],
    HidePassword => ["Ascunde parola", "Скрыть пароль", "Hide password"],
    HomeworkPreview => ["Teme și termene", "Задания и сроки", "Homework & Deadlines"],
    HomeworkUnavailable => ["Temele sunt indisponibile.", "Задания недоступны.", "Homework is unavailable."],
    InThisSchoolYear => ["în acest an școlar", "в этом учебном году", "this school year"],
    LastGrade => ["Ultima notă", "Последняя оценка", "Latest grade"],
    LastGradeUnavailable => ["Nota este indisponibilă.", "Последняя оценка недоступна.", "The latest grade is unavailable."],
    LastLessonInfo => ["Ultima oră: {subject}, până la {end}", "Последний урок: {subject}, до {end}", "Last lesson: {subject}, until {end}"],
    LessonCountFew => ["{count} ore", "{count} урока", "{count} lessons"],
    LessonCountMany => ["{count} ore", "{count} уроков", "{count} lessons"],
    LessonCountOne => ["{count} oră", "{count} урок", "{count} lesson"],
    LessonPeriod => ["Ora {period}", "Урок {period}", "Period {period}"],
    LessonsFinishedToday => ["Orele de azi s-au terminat", "Уроки на сегодня закончились", "Today's lessons have ended"],
    LiveBadge => ["În desfășurare", "Идёт урок", "In progress"],
    LoginChecking => ["Se verifică datele", "Проверка данных...", "Verifying credentials..."],
    LoginSubmit => ["Intră în cont", "Войти в аккаунт", "Sign in"],
    Logout => ["Deconectare", "Выйти", "Log out"],
    NextBadge => ["Urmează", "Следующий", "Next"],
    NextDay => ["Ziua următoare", "Следующий день", "Next day"],
    NextLessonStartsIn => ["Următoarea oră începe în {time}", "Следующий урок начнётся через {time}", "Next lesson starts in {time}"],
    NoAbsencesThisYear => ["Nicio absență în acest an", "Нет пропусков в этом году", "No absences this year"],
    NoDisciplinesTitle => ["Nicio disciplină încă", "Пока нет предметов", "No subjects yet"],
    NoDisciplinesSub => ["Notele apar aici după sincronizarea cu portalul.", "Оценки появятся после синхронизации с порталом.", "Grades appear here after syncing with the portal."],
    NoMarksYet => ["Încă nu sunt note", "Оценок пока нет", "No marks yet"],
    NoQualifiersYet => ["Încă nu sunt calificative", "Квалификаторов пока нет", "No qualifiers yet"],
    NoDescriptorsYet => ["Încă nu sunt descriptori", "Дескрипторов пока нет", "No descriptors yet"],
    ScaleQualifiers => ["Calificative", "Квалификаторы", "Qualifiers"],
    ScaleQualifiersAria => ["Sistem de evaluare: Calificative", "Система оценивания: Квалификаторы", "Grading scale: Qualifiers"],
    ScaleDescriptors => ["Descriptori", "Дескрипторы", "Descriptors"],
    ScaleDescriptorsAria => ["Sistem de evaluare: Descriptori", "Система оценивания: Дескрипторы", "Grading scale: Descriptors"],
    QualifierVeryGood => ["Foarte bine", "Отлично", "Very Good"],
    QualifierGood => ["Bine", "Хорошо", "Good"],
    QualifierSufficient => ["Suficient", "Удовлетворительно", "Sufficient"],
    QualifierInsufficient => ["Insuficient", "Неудовлетворительно", "Insufficient"],
    NoGradesSub => ["Notele noi apar aici după sincronizare.", "Новые оценки появятся здесь после синхронизации.", "New grades will appear here after sync."],
    NoGradesTitle => ["Nicio notă încă", "Пока нет оценок", "No grades yet"],
    NoGradesYetShort => ["Încă nu există note.", "Оценок пока нет.", "No grades yet."],
    NoHomeworkSub => ["Nu ai teme de făcut acum.", "На данный момент домашних заданий нет.", "You have no homework right now."],
    NoHomeworkTitle => ["Nicio temă", "Нет заданий", "No homework"],
    NoLessonsSub => ["Pentru această zi nu există lecții programate.", "На этот день уроков не запланировано.", "There are no lessons scheduled for this day."],
    NoLessonsTitle => ["Nicio oră în orar", "Нет уроков в расписании", "No lessons scheduled"],
    NoLessonsTodaySub => ["Pentru astăzi nu sunt lecții programate.", "На сегодняшний день уроков не запланировано.", "There are no lessons scheduled for today."],
    NoLessonsTodayTitle => ["Nicio oră în orar azi", "Сегодня нет уроков", "No lessons scheduled today"],
    Password => ["Parolă", "Пароль", "Password"],
    PastBadge => ["Încheiată", "Завершён", "Finished"],
    PreferencesSaveFailed => ["Setările nu au putut fi salvate pe acest dispozitiv.", "Не удалось сохранить настройки на этом устройстве.", "Could not save settings on this device."],
    PrevDay => ["Ziua anterioară", "Предыдущий день", "Previous day"],
    RecentGrades => ["Note recente", "Последние оценки", "Recent grades"],
    DashboardGradeReports => ["Sunt afișate rapoartele incluse în pagina Acasă.", "Показаны отчёты с главной страницы.", "Showing the reports included in the Home dashboard."],
    DashboardRecentGrades => ["Sunt afișate doar notele recente de pe pagina Acasă.", "Показаны только последние оценки с главной страницы.", "Showing only recent grades from the Home dashboard."],
    RecentUnavailable => ["Notele recente sunt indisponibile.", "Последние оценки недоступны.", "Recent grades are unavailable."],
    ReduceMotionDesc => ["Dezactivează animațiile și efectele de tranziție", "Отключить плавные переходы и декоративную анимацию", "Disable decorative animations and transition effects"],
    ReduceMotionTitle => ["Reducere animații", "Уменьшить анимацию", "Reduce motion"],
    RefreshIn => ["Sincronizarea va fi disponibilă peste {count} s", "Синхронизация будет доступна через {count} с", "Sync available in {count} s"],
    PortalBusy => ["Portalul a limitat temporar cererile.", "Портал временно ограничил запросы.", "The portal has temporarily limited requests."],
    ReportFirstUnavailable => ["Raportul pentru semestrul I este indisponibil.", "Отчёт за первый семестр недоступен.", "The first semester report is unavailable."],
    ReportSecondUnavailable => ["Raportul pentru semestrul II este indisponibil.", "Отчёт за второй семестр недоступен.", "The second semester report is unavailable."],
    ReportFirstCached => ["Se afișează notele verificate anterior pentru semestrul I.", "Показаны ранее проверенные оценки за первый семестр.", "Showing previously verified grades for the first semester."],
    ReportSecondCached => ["Se afișează notele verificate anterior pentru semestrul II.", "Показаны ранее проверенные оценки за второй семестр.", "Showing previously verified grades for the second semester."],
    RetryIn => ["Încearcă din nou peste {count} s.", "Повторите попытку через {count} с.", "Try again in {count} s."],
    RoleParent => ["Părinte", "Родитель", "Parent"],
    RoleStudent => ["Elev", "Ученик", "Student"],
    RoomPrefix => ["Sala {room}", "Каб. {room}", "Room {room}"],
    ScheduleCached => ["Orar verificat anterior. Actualizarea nu este încă disponibilă.", "Ранее проверенное расписание. Обновление пока недоступно.", "Previously verified timetable. An update is not yet available."],
    ScheduleFailed => ["Orarul nu a putut fi actualizat. Încearcă sincronizarea din nou.", "Не удалось обновить расписание. Повторите синхронизацию.", "Timetable could not be refreshed. Try syncing again."],
    ScheduleIncomplete => ["Orarul primit este incomplet sau nu poate fi verificat. Încearcă sincronizarea din nou.", "Расписание неполное или не может быть проверено. Повторите синхронизацию.", "The timetable is incomplete or cannot be verified. Try syncing again."],
    ScheduleLoading => ["Se încarcă orarul…", "Загрузка расписания…", "Loading timetable…"],
    SchoolLabel => ["Școala", "Школа", "School"],
    Sem1Short => ["Sem. 1: {avg}", "Сем. 1: {avg}", "Sem. 1: {avg}"],
    Sem2Short => ["Sem. 2: {avg}", "Сем. 2: {avg}", "Sem. 2: {avg}"],
    Semester1 => ["Semestrul 1", "Семестр 1", "Semester 1"],
    Semester1Marks => ["Semestrul 1: Note", "Семестр 1: Оценки", "Semester 1: Grades"],
    Semester2 => ["Semestrul 2", "Семестр 2", "Semester 2"],
    Semester2Marks => ["Semestrul 2: Note", "Семестр 2: Оценки", "Semester 2: Grades"],
    SettingsA11yTitle => ["Opțiuni accesibilitate", "Доступность", "Accessibility options"],
    SettingsDeviceTitle => ["Dispozitiv", "Устройство", "Device"],
    SettingsLangTitle => ["Limbă", "Язык", "Language"],
    SettingsTextSizeTitle => ["Mărime text", "Размер текста", "Text size"],
    SettingsThemeTitle => ["Temă", "Тема", "Theme"],
    SettingsTitle => ["Setări", "Настройки", "Settings"],
    ShowPassword => ["Arată parola", "Показать пароль", "Show password"],
    SimpleModeDescription => ["Mai puține detalii și butoane mai mari.", "Меньше деталей и более крупные кнопки.", "Fewer details and larger buttons."],
    SimpleModeTitle => ["Mod simplificat", "Упрощённый режим", "Simple mode"],
    StartsAtIn => ["{start}, în {time}", "{start}, через {time}", "{start}, in {time}"],
    StudentNumber => ["Elev {count}", "Ученик {count}", "Student {count}"],
    SubjectClose => ["Închide detaliile", "Закрыть подробности", "Close subject details"],
    SubjectCoverage => ["Sunt afișate doar datele disponibile. Rapoartele pot fi incomplete; lipsa înregistrărilor nu confirmă lipsa notelor, absențelor sau temelor.", "Показаны только доступные данные. Отчёты могут быть неполными; отсутствие записей не подтверждает отсутствие оценок, пропусков или заданий.", "Only available data is shown. Reports may be incomplete; missing records do not confirm there are no grades, absences or assignments."],
    SubjectDetails => ["Detalii despre disciplină", "Предмет подробно", "Subject details"],
    SubjectEligible => ["{count} note numerice eligibile în semestrul curent", "{count} подходящих числовых оценок за текущий семестр", "{count} eligible numeric grades in the current semester"],
    SubjectEstimateNote => ["Estimare din notele cunoscute ale semestrului curent, fără teze. Nu este o medie oficială.", "Расчёт по известным оценкам текущего семестра без экзаменов. Это не официальный средний балл.", "Estimate from known current-semester grades, excluding theses. This is not an official average."],
    SubjectProvisional => ["Media provizorie", "Предварительный средний балл", "Provisional average"],
    SubjectUnavailable => ["Date indisponibile sau neconfirmate.", "Данные недоступны или не подтверждены.", "Data unavailable or unconfirmed."],
    SubjectCached => ["Date de la ultima sincronizare disponibilă.", "Данные последней доступной синхронизации.", "Data from the last available synchronization."],
    SubjectHomeworkEmpty => ["Nu sunt teme pentru această disciplină în lista disponibilă.", "В доступном списке нет заданий по этому предмету.", "The available list contains no assignments for this subject."],
    SubjectWeekCoverage => ["Orar verificat: {start} – {end}", "Проверенное расписание: {start} – {end}", "Verified timetable: {start} – {end}"],
    SubjectWeekEmpty => ["Nicio oră pentru această disciplină în perioada verificată.", "За проверенный период уроков по этому предмету нет.", "No lessons for this subject in the verified period."],
    SubjectUnknownPeriod => ["Perioadă neidentificată", "Период не определён", "Unidentified period"],
    SyncCached => ["Actualizare eșuată. Se afișează datele verificate anterior.", "Не удалось синхронизировать данные. Показаны ранее проверенные данные.", "Sync failed. Showing previously verified data."],
    OverviewCachedSections => ["Unele date afișate provin dintr-o actualizare anterioară.", "Часть данных отображается из предыдущего обновления.", "Some of the displayed data is from an earlier refresh."],
    SyncFailed => ["Sincronizarea datelor de pe pagina Acasă a eșuat.", "Не удалось синхронизировать данные главной страницы.", "Could not sync the Home dashboard."],
    SyncNow => ["Sincronizează acum", "Синхронизировать сейчас", "Sync now"],
    SyncSyncing => ["Se sincronizează", "Синхронизация...", "Syncing..."],
    SyncIncomplete => ["Nu toate datele au putut fi actualizate.", "Не все данные удалось обновить.", "Some data could not be refreshed."],
    SyncLastSynced => ["Ultima sincronizare: {time}", "Последняя синхронизация: {time}", "Last synced: {time}"],
    SyncUnsynced => ["Nesincronizat", "Не синхронизировано", "Not synced"],
    SyncJustNow => ["chiar acum", "только что", "just now"],
    SyncAgoMinutes => ["acum {count} min", "{count} мин назад", "{count} min ago"],
    SyncAgoHours => ["acum {count} h", "{count} ч назад", "{count} h ago"],
    SyncAgoDaysOne => ["acum {count} zi", "{count} день назад", "{count} day ago"],
    SyncAgoDaysFew => ["acum {count} zile", "{count} дня назад", "{count} days ago"],
    SyncAgoDaysMany => ["acum {count} zile", "{count} дней назад", "{count} days ago"],
    SimpleTabTimetable => ["Orarul meu", "Моё расписание", "My Schedule"],
    SimpleTabGrades => ["Notele mele", "Мои оценки", "My Grades"],
    SimpleTabAttendance => ["Cât am lipsit", "Мои пропуски", "My Attendance"],
    SimpleTabHomework => ["Ce am de învățat", "Что задали", "My Homework"],
    SimpleTabProfile => ["Despre mine", "Обо мне", "About Me"],
    TabAbsences => ["Absențe", "Пропуски", "Absences"],
    TabHome => ["Acasă", "Главная", "Home"],
    TabHomework => ["Teme", "Домашние задания", "Homework"],
    TabMarks => ["Reușita", "Успеваемость", "Grades"],
    TabProfile => ["Profil și profesori", "Профиль и учителя", "Profile & Teachers"],
    TabProfileShort => ["Profil", "Профиль", "Profile"],
    TabTimetable => ["Orar", "Расписание", "Timetable"],
    TextSizeL => ["Mare (L)", "Крупный (L)", "Large (L)"],
    TextSizeM => ["Normală (M)", "Обычный (M)", "Medium (M)"],
    TextSizeS => ["Mică (S)", "Мал. (S)", "Small (S)"],
    TextSizeXl => ["Foarte mare (XL)", "Оч. крупный (XL)", "Extra large (XL)"],
    ThemeToLight => ["Comută la tema luminoasă", "Переключить на светлую тему", "Switch to light theme"],
    ThemeToDark => ["Comută la tema întunecată", "Переключить на тёмную тему", "Switch to dark theme"],
    OfflineBadge => ["Offline", "Офлайн", "Offline"],
    ThemeOptionDark => ["Întunecată", "Тёмная", "Dark"],
    ThemeOptionLight => ["Luminoasă", "Светлая", "Light"],
    ThesisBadge => ["Teză", "Теза", "Thesis"],
    ThesisMark => ["Teză: {mark}", "Теза: {mark}", "Thesis: {mark}"],
    NumericMark => ["Nota {mark}", "Оценка {mark}", "Grade {mark}"],
    TimeLeft => ["Mai sunt {time}", "Осталось {time}", "{time} left"],
    Today => ["Astăzi", "Сегодня", "Today"],
    TodaysLessons => ["Orele de azi", "Уроки сегодня", "Today's lessons"],
    Tomorrow => ["Mâine", "Завтра", "Tomorrow"],
    UnitH => ["{hours} h", "{hours} ч", "{hours} h"],
    UnitHMin => ["{hours} h {rest} min", "{hours} ч {rest} мин", "{hours} h {rest} min"],
    UnitMin => ["{mins} min", "{mins} мин", "{mins} min"],
    UnverifiedData => ["Date neconfirmate.", "Данные не подтверждены.", "Data is unverified."],
    Username => ["Nume de utilizator", "Имя пользователя", "Username"],
    WeekendBadge => ["Weekend", "Выходной", "Weekend"],
    YearAttendanceUnavailable => ["Total anual indisponibil", "Итог за год недоступен", "Yearly total unavailable"],
    TabGradesCompact => ["Reușita", "Оценки", "Grades"],
    TabHomeworkCompact => ["Teme", "Задания", "Homework"],
    AbsTotal => ["Total", "Всего", "Total"],
    AbsBySubject => ["Pe discipline", "По предметам", "By subject"],
    AbsChronological => ["Cronologic", "Хронология", "Chronological"],
    AbsencesNoDetailsTitle => ["Detaliile nu sunt disponibile", "Детали недоступны", "Details unavailable"],
    AbsencesNoDetailsSub => ["Portalul raportează {total} absențe în acest semestru, dar fără detalii pe ore.", "Портал сообщает о {total} пропусках, но без деталей по урокам.", "The portal reports {total} absences, but without lesson breakdown."],
    NoAbsencesTitle => ["Nicio absență", "Нет пропусков", "No absences"],
    NoAbsencesSub => ["Nu sunt absențe înregistrate în Semestrul {sem}.", "В {sem} семестре пропусков нет.", "No absences recorded in Semester {sem}."],
    AbsCountOne => ["{count} absență", "{count} пропуск", "{count} absence"],
    AbsCountFew => ["{count} absențe", "{count} пропуска", "{count} absences"],
    AbsCountMany => ["{count} absențe", "{count} пропусков", "{count} absences"],
    NoDueDate => ["Fără termen", "Без срока сдачи", "No due date"],
    NoHomeworkListSub => ["Temele noi apar aici după sincronizare.", "Новые домашние задания появятся здесь после синхронизации.", "New homework assignments will appear here after sync."],
    Yesterday => ["Ieri", "Вчера", "Yesterday"],
    InDaysOne => ["Peste {count} zi", "Через {count} день", "In {count} day"],
    InDaysFew => ["Peste {count} zile", "Через {count} дня", "In {count} days"],
    InDaysMany => ["Peste {count} zile", "Через {count} дней", "In {count} days"],
    DaysAgoOne => ["Acum {count} zi", "{count} день назад", "{count} day ago"],
    DaysAgoFew => ["Acum {count} zile", "{count} дня назад", "{count} days ago"],
    DaysAgoMany => ["Acum {count} zile", "{count} дней назад", "{count} days ago"],
    AttendanceUnassigned => ["Portalul nu precizează semestrul pentru aceste înregistrări.", "Портал не указывает семестр для этих записей.", "The portal does not identify the semester for these records."],
    AttendanceLoading => ["Se încarcă detaliile absențelor…", "Загрузка сведений о пропусках…", "Loading attendance details…"],
    AttendanceKnownDetails => ["Înregistrări disponibile: {details} din {total} raportate.", "Доступно записей: {details} из {total} по отчёту.", "Available records: {details} of {total} reported."],
    StudyYearLabel => ["Anul de studiu", "Учебный год", "Study year"],
    BirthDateLabel => ["Data nașterii", "Дата рождения", "Date of birth"],
    TeachersSection => ["Profesori", "Учителя", "Teachers"],
    NoTeachersTitle => ["Lista profesorilor nu este disponibilă", "Список учителей недоступен", "Teacher list unavailable"],
    NoTeachersSub => ["Profesorii apar după ce orarul și notele sunt încărcate.", "Учителя появятся после загрузки расписания и оценок.", "Teachers will appear after schedule and grades are loaded."],
    ClassPrefix => ["Clasa ", "Класс ", "Class "],
    TeacherListPartial => ["Lista profesorilor poate fi incompletă.", "Список учителей может быть неполным.", "The teacher list may be incomplete."],
    AveragePartial => ["Estimare din rapoartele disponibile.", "Расчёт по доступным отчётам.", "Estimated from available reports."],
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translations_keep_interpolation_parameters() {
        let parameters = |value: &'static str| {
            let mut names = value
                .split('{')
                .skip(1)
                .map(|part| part.split_once('}').unwrap().0)
                .collect::<Vec<_>>();
            names.sort_unstable();
            names
        };
        for &key in ALL {
            let romanian = Locale::Ro.text(key);
            for language in [Locale::Ro, Locale::Ru, Locale::En] {
                let value = language.text(key);
                assert!(!value.trim().is_empty());
                assert_eq!(parameters(value), parameters(romanian), "{value}");
            }
        }
    }

    #[test]
    fn dates_durations_and_plurals_follow_the_selected_language() {
        let day = "2026-11-27".parse().unwrap();
        assert_eq!(Locale::Ro.long_date(day), "Vineri, 27 noiembrie");
        assert_eq!(Locale::Ru.long_date(day), "Пятница, 27 ноября");
        assert_eq!(Locale::En.long_date(day), "Friday, 27 November");
        assert_eq!(Locale::Ru.minutes(85), "1 ч 25 мин");
        assert_eq!(Locale::Ru.lesson_count(1), "1 урок");
        assert_eq!(Locale::Ru.lesson_count(4), "4 урока");
        assert_eq!(Locale::Ru.lesson_count(12), "12 уроков");
        assert_eq!(Locale::Ru.lesson_count(21), "21 урок");
        assert_eq!(Locale::En.lesson_count(2), "2 lessons");
        let december = "2026-12-01".parse().unwrap();
        assert_eq!(Locale::En.relative_day(december, day), "In 4 days");
        assert_eq!(Locale::Ru.relative_day(day, december), "4 дня назад");
    }

    #[test]
    fn interpolated_portal_text_is_rendered_literally() {
        let text = Locale::En.format(
            Message::LastLessonInfo,
            &[("subject", "Course {end}".into()), ("end", "09:40".into())],
        );
        assert_eq!(text, "Last lesson: Course {end}, until 09:40");
    }
}
