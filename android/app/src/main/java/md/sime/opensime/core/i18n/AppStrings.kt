package md.sime.opensime.core.i18n

import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf
import md.sime.opensime.core.model.GradeBand
import md.sime.opensime.core.model.QualifierCode
import md.sime.opensime.core.model.StudentMismatchException
import md.sime.opensime.core.model.SubjectScale
import md.sime.opensime.core.portal.SimeErrorCode
import md.sime.opensime.core.portal.SimeCredentialRestoreError
import md.sime.opensime.core.portal.SimeCredentialStorageError
import md.sime.opensime.core.portal.SimeLoginRejectedError
import md.sime.opensime.core.portal.SimeNetworkError
import md.sime.opensime.core.portal.SimeServerError
import md.sime.opensime.core.portal.SimeMaintenanceError
import md.sime.opensime.core.portal.SimeParseError
import md.sime.opensime.core.portal.SimeUnexpectedPageError
import md.sime.opensime.core.portal.SimePortalError
import md.sime.opensime.core.portal.SimeRateLimitError
import md.sime.opensime.core.portal.SimeSessionExpiredError
import md.sime.opensime.core.portal.SimeStudentMismatchError
import java.time.LocalDate
import java.time.temporal.ChronoUnit
import java.util.Locale
import kotlin.math.abs

/**
 * Supported languages in Open SIME.
 * Romanian ([RO]) is the default and the source of truth.
 */
enum class AppLanguage(val code: String, val nativeLabel: String, val localeTag: String) {
    RO("ro", "Română", "ro-RO"),
    RU("ru", "Русский", "ru-RU"),
    EN("en", "English", "en-US"),
}

@Immutable
data class AppStrings(
    val language: AppLanguage,
    val appTitle: String,
    val samplePreviewBadge: String,
    // Primary & secondary navigation
    val tabHome: String,
    val tabMarks: String,
    val tabMarksSimple: String,
    val tabTimetable: String,
    val tabTimetableSimple: String,
    val tabAbsences: String,
    val tabAbsencesSimple: String,
    val tabHomework: String,
    val tabHomeworkSimple: String,
    val tabProfile: String,
    val tabProfileShort: String,
    val tabProfileSimple: String,
    val actionSettings: String,
    val actionClose: String,
    val actionRetry: String,
    val themeToLight: String,
    val themeToDark: String,
    // Home / Overview
    val refreshAction: String,
    val refreshing: String,
    val timetableStale: String,
    val timetableUnknown: String,
    val timetableDayUnavailable: String,
    val timetableDayUnavailableDesc: String,
    val tomorrowUnknown: String,
    val tomorrowFree: String,
    val betweenLessons: String,
    val todaysLessons: String,
    val liveBadge: String,
    val nextBadge: String,
    val pastBadge: String,
    val endedBadge: String,
    val breakBadge: String,
    val weekendBadge: String,
    val freeDayBadge: String,
    val lessonFallback: String,
    val timeLeftTemplate: String,
    val startsAtInTemplate: String,
    val nextLessonStartsInTemplate: String,
    val firstLessonStartsInTemplate: String,
    val lessonsFinishedToday: String,
    val lastLessonInfoTemplate: String,
    val noLessonsTodayTitle: String,
    val noLessonsTodaySub: String,
    val allMarks: String,
    val allHomework: String,
    val recentGrades: String,
    val homeworkPreview: String,
    val generalAverageEstimated: String,
    val generalAverage: String,
    val generalAverageUnavailable: String,
    val generalAverageSubjectsTemplate: String,
    val expandDetails: String,
    val collapseDetails: String,
    val sem1ShortTemplate: String,
    val sem2ShortTemplate: String,
    val noAbsencesThisYear: String,
    val inThisSchoolYear: String,
    val lastGrade: String,
    val noGradesYetShort: String,
    val bandTop: String,
    val bandGood: String,
    val bandOk: String,
    val bandLow: String,
    val bandNone: String,
    // Empty & Error states
    val dataLoadErrorTitle: String,
    val noGradesTitle: String,
    val noGradesSub: String,
    val noDisciplinesTitle: String,
    val noDisciplinesSub: String,
    val noHomeworkTitle: String,
    val noHomeworkSub: String,
    val noHomeworkListSub: String,
    val noDueDate: String,
    val noLessonsTitle: String,
    val noLessonsSub: String,
    val noAbsencesTitle: String,
    val noAbsencesSubTemplate: String,
    val absencesNoDetailsTitle: String,
    val absencesNoDetailsSubTemplate: String,
    val noTeachersTitle: String,
    val noTeachersSub: String,
    // Reușita / Marks
    val discipline: String,
    val marksLabelText: String,
    val semester1Marks: String,
    val unknownSemesterMarks: String,
    val semester2Marks: String,
    val semester1: String,
    val semester2: String,
    val thesisBadge: String,
    val scaleQualifiers: String,
    val scaleDescriptors: String,
    val noQualifiersYet: String,
    val noDescriptorsYet: String,
    val noMarksYet: String,
    val qualFb: String,
    val qualB: String,
    val qualS: String,
    val qualI: String,
    val gradePrefix: String,
    val thesisPrefix: String,
    // Absences
    val absTotal: String,
    val absExcused: String,
    val absUnexcused: String,
    val absExcusedCountTemplate: String,
    val absUnexcusedCountTemplate: String,
    val absBySubject: String,
    val absChronological: String,
    val absStatusExcused: String,
    val absStatusUnexcused: String,
    val absCountOneTemplate: String,
    val absCountFewTemplate: String,
    val absCountManyTemplate: String,
    val absExcusedBadgeTemplate: String,
    val absUnexcusedBadgeTemplate: String,
    val roomPrefixTemplate: String,
    // Timetable
    val today: String,
    val tomorrow: String,
    val yesterday: String,
    val inDaysOneTemplate: String,
    val inDaysFewTemplate: String,
    val inDaysManyTemplate: String,
    val daysAgoOneTemplate: String,
    val daysAgoFewTemplate: String,
    val daysAgoManyTemplate: String,
    val prevDay: String,
    val nextDay: String,
    val breakTextTemplate: String,
    val lessonPeriodTemplate: String,
    val lessonCountOneTemplate: String,
    val lessonCountFewTemplate: String,
    val lessonCountManyTemplate: String,
    val unitMinTemplate: String,
    val unitHTemplate: String,
    val unitHMinTemplate: String,
    // Profile
    val studentLabel: String,
    val schoolLabel: String,
    val classMasterLabel: String,
    val studyYearLabel: String,
    val birthDateLabel: String,
    val classPrefix: String,
    val teachersSection: String,
    val classMasterBadge: String,
    // Settings
    val settingsTitle: String,
    val settingsLangTitle: String,
    val settingsThemeTitle: String,
    val settingsThemeSystem: String,
    val settingsThemeLight: String,
    val settingsThemeDark: String,
    val settingsA11yTitle: String,
    val simpleModeTitle: String,
    val simpleModeDesc: String,
    val contrastTitle: String,
    val contrastDesc: String,
    val reduceMotionTitle: String,
    val reduceMotionDesc: String,
    // Auth & Live SIME
    val authTitle: String,
    val authLead: String,
    val roleStudent: String,
    val roleParent: String,
    val usernameLabel: String,
    val passwordLabel: String,
    val showPassword: String,
    val hidePassword: String,
    val loginSubmit: String,
    val loginChecking: String,
    val loginRequired: String,
    val credentialStorageFailed: String,
    val credentialRestoreFailed: String,
    val cachedSessionNotice: String,
    val cachedSessionRestoring: String,
    val logoutAction: String,
    val logoutInProgress: String,
    val logoutCleanupFailed: String,
    val logoutCleanupFailedDesc: String,
    val logoutUnknownCacheDesc: String,
    val logoutRecoverAccount: String,
    val logoutContinueUnknown: String,
    val connectToSime: String,
    val liveConnectedBadge: String,
    val switchToDemo: String,
    val errInvalidCredentials: String,
    val errSessionExpired: String,
    val errNetwork: String,
    val errRateLimited: String,
    val errStudentMismatch: String,
    val errGeneric: String,
    // Onboarding & Signed-out UX
    val onboardingBadge: String,
    val onboardingTitle: String,
    val onboardingSubtitle: String,
    val onboardingFeatureDirectTitle: String,
    val onboardingFeatureDirectDesc: String,
    val onboardingFeaturePrivacyTitle: String,
    val onboardingFeaturePrivacyDesc: String,
    val onboardingFeatureCleanTitle: String,
    val onboardingFeatureCleanDesc: String,
    val onboardingActionContinue: String,
    val onboardingActionSettings: String,
    val onboardingActionStart: String,
    val onboardingPointAgenda: String,
    val onboardingPointPortal: String,
    val onboardingPointSecurity: String,
    val onboardingActionNext: String,
    val onboardingPage2Title: String,
    val onboardingPage2Subtitle: String,
    val onboardingGithubLabel: String,
    /** Template with {page} and {total} placeholders. */
    val onboardingPageIndicator: String,
    val rememberMeLabel: String,
    val rememberMeDesc: String,
    val sessionRestoring: String,
    val sessionRestoreFailed: String,
    val signedOutHeroTitle: String,
    val signedOutHeroSubtitle: String,
    val signedOutNoticeTitle: String,
    val signedOutNoticeDesc: String,
    val signedOutActionSignIn: String,
    // Calendar names
    val monthsLong: List<String>,
    val monthsShort: List<String>,
    val weekdaysLong: List<String>,
    val weekdaysShort: List<String>,
) {
    val updateLabels get() = when (language) {
        AppLanguage.RO -> listOf("Actualizări", "Verifică actualizările", "Se verifică…", "Nu există actualizări Android compatibile.", "Verificarea a eșuat. Încearcă mai târziu.", "Actualizare disponibilă", "Versiunea instalată", "Versiune nouă", "Vezi versiunea", "Mai târziu")
        AppLanguage.RU -> listOf("Обновления", "Проверить обновления", "Проверка…", "Совместимых обновлений Android нет.", "Не удалось проверить обновления. Попробуйте позже.", "Доступно обновление", "Установленная версия", "Новая версия", "Открыть выпуск", "Позже")
        AppLanguage.EN -> listOf("Updates", "Check for updates", "Checking…", "No compatible Android update found.", "Couldn't check for updates. Try again later.", "Update available", "Installed version", "New version", "View release", "Later")
    }
    val updateWhatsNew get() = when (language) {
        AppLanguage.RO -> "Ce e nou"
        AppLanguage.RU -> "Что нового"
        AppLanguage.EN -> "What’s new"
    }
    val updateLatestInstalled get() = when (language) {
        AppLanguage.RO -> "Ai cea mai recentă versiune instalată."
        AppLanguage.RU -> "У вас установлена последняя версия."
        AppLanguage.EN -> "You have the latest version installed."
    }
    val subjectTeacherLabel get() = when (language) { AppLanguage.RO -> "Profesor"; AppLanguage.RU -> "Учитель"; AppLanguage.EN -> "Teacher" }
    val subjectClassLabel get() = when (language) { AppLanguage.RO -> "Clasa"; AppLanguage.RU -> "Класс"; AppLanguage.EN -> "Class" }
    val subjectOverviewLabel get() = when (language) { AppLanguage.RO -> "Pe scurt"; AppLanguage.RU -> "Кратко"; AppLanguage.EN -> "Overview" }
    val compactOnboardingSubtitle get() = when (language) {
        AppLanguage.RO -> "Orarul, notele și absențele, toate\nîntr-un singur loc."
        AppLanguage.RU -> "Расписание, оценки и пропуски\nв одном месте."
        AppLanguage.EN -> "Timetable, grades and absences,\nall in one place."
    }
    val subjectAverageTitle get() = when (language) {
        AppLanguage.RO -> "Media"
        AppLanguage.RU -> "Средний балл"
        AppLanguage.EN -> "Average"
    }
    val compactRememberMe get() = when (language) {
        AppLanguage.RO -> "Ține-mă minte"
        AppLanguage.RU -> "Запомнить меня"
        AppLanguage.EN -> "Remember me"
    }
    val subjectAverageEstimate get() = when (language) { AppLanguage.RO -> "Estimare"; AppLanguage.RU -> "Оценка"; AppLanguage.EN -> "Estimate" }
    val subjectAverageUnavailable get() = when (language) { AppLanguage.RO -> "Media estimată nu este disponibilă"; AppLanguage.RU -> "Предварительная оценка недоступна"; AppLanguage.EN -> "Estimated average unavailable" }
    val subjectNumericMarks get() = when (language) { AppLanguage.RO -> "Note numerice eligibile"; AppLanguage.RU -> "Подходящие числовые оценки"; AppLanguage.EN -> "Eligible numeric marks" }
    val subjectAbsencesLabel get() = when (language) { AppLanguage.RO -> "Absențe"; AppLanguage.RU -> "Пропуски"; AppLanguage.EN -> "Absences" }
    val subjectAbsencesUnavailable get() = when (language) { AppLanguage.RO -> "Detaliile absențelor nu sunt disponibile"; AppLanguage.RU -> "Сведения о пропусках недоступны"; AppLanguage.EN -> "Absence details unavailable" }
    val subjectHomeworkLabel get() = when (language) { AppLanguage.RO -> "Teme"; AppLanguage.RU -> "Домашние задания"; AppLanguage.EN -> "Homework" }
    val subjectScheduleLabel get() = when (language) { AppLanguage.RO -> "În orar"; AppLanguage.RU -> "В расписании"; AppLanguage.EN -> "Timetable" }
    val subjectNoRelatedData get() = when (language) { AppLanguage.RO -> "Nu există date asociate."; AppLanguage.RU -> "Нет связанных данных."; AppLanguage.EN -> "No related items." }
    val subjectDataUnavailable get() = when (language) { AppLanguage.RO -> "Datele nu sunt disponibile până la sincronizare."; AppLanguage.RU -> "Данные недоступны до синхронизации."; AppLanguage.EN -> "Data is unavailable until sync." }
    val subjectSavedDataStale get() = when (language) { AppLanguage.RO -> "Datele salvate pot fi învechite."; AppLanguage.RU -> "Сохранённые данные могут быть устаревшими."; AppLanguage.EN -> "Saved data may be out of date." }
    val subjectUnknownStatus get() = when (language) { AppLanguage.RO -> "Statut necunoscut"; AppLanguage.RU -> "Статус неизвестен"; AppLanguage.EN -> "Status unknown" }
    val subjectAbsExcused get() = when (language) { AppLanguage.RO -> "Motivate"; AppLanguage.RU -> "По уважительной причине"; AppLanguage.EN -> "Excused" }
    val subjectAbsUnexcused get() = when (language) { AppLanguage.RO -> "Nemotivate"; AppLanguage.RU -> "Без уважительной причины"; AppLanguage.EN -> "Unexcused" }
    val subjectLessonPeriod get() = when (language) { AppLanguage.RO -> "Ora"; AppLanguage.RU -> "Урок"; AppLanguage.EN -> "Period" }
    val subjectUnknownPeriod get() = when (language) { AppLanguage.RO -> "Perioadă neidentificată"; AppLanguage.RU -> "Период не определён"; AppLanguage.EN -> "Unidentified period" }
    val subjectAssessmentDetails get() = when (language) { AppLanguage.RO -> "Detalii evaluare"; AppLanguage.RU -> "Детали оценки"; AppLanguage.EN -> "Assessment details" }

    fun marksLabel(simpleMode: Boolean): String = if (simpleMode) tabMarksSimple else tabMarks
    fun timetableLabel(simpleMode: Boolean): String = if (simpleMode) tabTimetableSimple else tabTimetable
    fun absencesLabel(simpleMode: Boolean): String = if (simpleMode) tabAbsencesSimple else tabAbsences
    fun homeworkLabel(simpleMode: Boolean): String = if (simpleMode) tabHomeworkSimple else tabHomework
    fun profileLabel(simpleMode: Boolean): String = if (simpleMode) tabProfileSimple else tabProfileShort
    fun profilePageTitle(simpleMode: Boolean): String = if (simpleMode) tabProfileSimple else tabProfile

    fun qualifierFullWord(code: QualifierCode): String = when (code) {
        QualifierCode.FB -> qualFb
        QualifierCode.B -> qualB
        QualifierCode.S -> qualS
        QualifierCode.I -> qualI
    }

    fun bandLabel(band: GradeBand): String = when (band) {
        GradeBand.TOP -> bandTop
        GradeBand.GOOD -> bandGood
        GradeBand.OK -> bandOk
        GradeBand.LOW -> bandLow
        GradeBand.NONE -> bandNone
    }

    fun emptyMarkText(scale: SubjectScale): String = when (scale) {
        SubjectScale.QUALIFIER -> noQualifiersYet
        SubjectScale.DESCRIPTOR -> noDescriptorsYet
        SubjectScale.NUMERIC -> noMarksYet
    }

    fun formatAverage(value: Double?): String {
        if (value == null || value.isNaN()) return "-"
        val locale = Locale.forLanguageTag(language.localeTag)
        return String.format(locale, "%.2f", value)
    }

    fun formatShortDate(isoDate: String): String {
        val date = runCatching { LocalDate.parse(isoDate) }.getOrNull() ?: return isoDate
        val monthIdx = date.monthValue - 1
        val monthName = monthsShort.getOrElse(monthIdx) { "" }
        return "${date.dayOfMonth} $monthName".trim()
    }

    fun formatDayNumber(isoDate: String): String {
        val date = runCatching { LocalDate.parse(isoDate) }.getOrNull() ?: return "-"
        return date.dayOfMonth.toString()
    }

    fun formatShortMonth(isoDate: String): String {
        val date = runCatching { LocalDate.parse(isoDate) }.getOrNull() ?: return ""
        return monthsShort.getOrElse(date.monthValue - 1) { "" }
    }

    fun formatLongDate(isoDate: String): String {
        val date = runCatching { LocalDate.parse(isoDate) }.getOrNull() ?: return isoDate
        val weekdayIdx = date.dayOfWeek.value - 1 // 0 = Monday .. 6 = Sunday
        val weekdayName = weekdaysLong.getOrElse(weekdayIdx) { "" }
        val monthName = monthsLong.getOrElse(date.monthValue - 1) { "" }
        return "$weekdayName, ${date.dayOfMonth} $monthName".trim()
    }

    fun formatRelativeDay(isoDate: String, referenceIsoDate: String): String {
        val target = runCatching { LocalDate.parse(isoDate) }.getOrNull() ?: return isoDate
        val ref = runCatching { LocalDate.parse(referenceIsoDate) }.getOrNull() ?: return formatShortDate(isoDate)
        val diff = ChronoUnit.DAYS.between(ref, target).toInt()
        return when {
            diff == 0 -> today
            diff == 1 -> tomorrow
            diff == -1 -> yesterday
            diff > 1 -> formatPlural(diff, inDaysOneTemplate, inDaysFewTemplate, inDaysManyTemplate)
            else -> formatPlural(abs(diff), daysAgoOneTemplate, daysAgoFewTemplate, daysAgoManyTemplate)
        }
    }

    fun formatMinutes(mins: Int): String {
        if (mins < 60) return unitMinTemplate.replace("{mins}", mins.toString())
        val hours = mins / 60
        val rest = mins % 60
        return if (rest > 0) {
            unitHMinTemplate
                .replace("{hours}", hours.toString())
                .replace("{rest}", rest.toString())
        } else {
            unitHTemplate.replace("{hours}", hours.toString())
        }
    }

    fun formatLessonCount(count: Int): String =
        formatPlural(count, lessonCountOneTemplate, lessonCountFewTemplate, lessonCountManyTemplate)

    fun formatAbsenceCount(count: Int): String =
        formatPlural(count, absCountOneTemplate, absCountFewTemplate, absCountManyTemplate)

    fun formatLessonPeriod(period: Int): String =
        lessonPeriodTemplate.replace("{period}", period.toString())

    fun formatBreak(minutes: Int): String =
        breakTextTemplate.replace("{time}", formatMinutes(minutes))

    private fun formatPlural(count: Int, one: String, few: String, many: String): String {
        val n = abs(count)
        val template = if (language == AppLanguage.RU) {
            val mod10 = n % 10
            val mod100 = n % 100
            when {
                mod10 == 1 && mod100 != 11 -> one
                mod10 in 2..4 && (mod100 < 10 || mod100 >= 20) -> few
                else -> many
            }
        } else {
            if (n == 1) one else many
        }
        return template.replace("{count}", count.toString())
    }
}

object AppStringCatalog {

    val ro = AppStrings(
        language = AppLanguage.RO,
        appTitle = "Open SIME",
        samplePreviewBadge = "Demo",
        tabHome = "Acasă",
        tabMarks = "Reușita",
        tabMarksSimple = "Notele mele",
        tabTimetable = "Orar",
        tabTimetableSimple = "Orarul meu",
        tabAbsences = "Absențe",
        tabAbsencesSimple = "Cât am lipsit",
        tabHomework = "Teme",
        tabHomeworkSimple = "Ce am de învățat",
        tabProfile = "Profil și profesori",
        tabProfileShort = "Profil",
        tabProfileSimple = "Despre mine",
        actionSettings = "Setări",
        actionClose = "Închide",
        actionRetry = "Încearcă din nou",
        themeToLight = "Treci la tema luminoasă",
        themeToDark = "Treci la tema întunecată",
        refreshAction = "Actualizează",
        refreshing = "Se actualizează",
        timetableStale = "Orarul salvat poate fi neactualizat.",
        timetableUnknown = "Orarul de azi nu poate fi verificat.",
        timetableDayUnavailable = "Orarul pentru această zi nu este disponibil.",
        timetableDayUnavailableDesc = "Reîncearcă actualizarea pentru a verifica orarul.",
        tomorrowUnknown = "Orarul de mâine nu poate fi verificat momentan.",
        tomorrowFree = "Mâine ai liber!",
        betweenLessons = "Între ore",
        todaysLessons = "Orele de azi",
        liveBadge = "În desfășurare",
        nextBadge = "Urmează",
        pastBadge = "Încheiat",
        endedBadge = "Încheiat",
        breakBadge = "Pauză",
        weekendBadge = "Weekend",
        freeDayBadge = "Liber",
        lessonFallback = "Lecție",
        timeLeftTemplate = "Mai sunt {time}",
        startsAtInTemplate = "{start}, peste {time}",
        nextLessonStartsInTemplate = "Următoarea oră începe peste {time}",
        firstLessonStartsInTemplate = "Prima oră începe peste {time}",
        lessonsFinishedToday = "Orele de azi s-au încheiat",
        lastLessonInfoTemplate = "Ultima oră: {subject}, până la {end}",
        noLessonsTodayTitle = "Astăzi nu sunt ore în orar",
        noLessonsTodaySub = "Nu sunt lecții programate pentru azi.",
        allMarks = "Toate notele",
        allHomework = "Toate temele",
        recentGrades = "Note recente",
        homeworkPreview = "Teme și termene",
        generalAverageEstimated = "Media generală (estimată)",
        generalAverage = "Media generală",
        generalAverageUnavailable = "Media generală nu este disponibilă: date incomplete",
        generalAverageSubjectsTemplate = "Calculată din {count} discipline",
        expandDetails = "Extinde detaliile",
        collapseDetails = "Restrânge detaliile",
        sem1ShortTemplate = "Sem. 1: {avg}",
        sem2ShortTemplate = "Sem. 2: {avg}",
        noAbsencesThisYear = "Nicio absență în acest an",
        inThisSchoolYear = "în acest an școlar",
        lastGrade = "Ultima notă",
        noGradesYetShort = "Încă nu sunt note.",
        bandTop = "Excelent",
        bandGood = "Bine",
        bandOk = "Suficient",
        bandLow = "Insuficient",
        bandNone = "Fără medie",
        dataLoadErrorTitle = "Nu am putut încărca datele",
        noGradesTitle = "Încă nu sunt note",
        noGradesSub = "Notele noi vor apărea aici după sincronizare.",
        noDisciplinesTitle = "Încă nu sunt discipline",
        noDisciplinesSub = "Notele apar aici după sincronizarea cu portalul.",
        noHomeworkTitle = "Nicio temă",
        noHomeworkSub = "Nu ai teme în acest moment.",
        noHomeworkListSub = "Temele noi vor apărea aici după sincronizare.",
        noDueDate = "Fără termen",
        noLessonsTitle = "Nicio oră în orar",
        noLessonsSub = "Nu sunt lecții programate pentru această zi.",
        noAbsencesTitle = "Nicio absență",
        noAbsencesSubTemplate = "Nu sunt absențe înregistrate în Semestrul {sem}.",
        absencesNoDetailsTitle = "Detaliile nu sunt disponibile pe portal",
        absencesNoDetailsSubTemplate = "Portalul raportează {total} absențe în acest semestru, dar fără detalii pe ore.",
        noTeachersTitle = "Lista profesorilor nu este disponibilă",
        noTeachersSub = "Profesorii vor apărea după încărcarea orarului și a notelor.",
        discipline = "Disciplina",
        marksLabelText = "Note",
        semester1Marks = "Semestrul 1: Note",
        unknownSemesterMarks = "Semestru necunoscut",
        semester2Marks = "Semestrul 2: Note",
        semester1 = "Semestrul 1",
        semester2 = "Semestrul 2",
        thesisBadge = "Teză",
        scaleQualifiers = "Calificative",
        scaleDescriptors = "Descriptori",
        noQualifiersYet = "Încă nu sunt calificative",
        noDescriptorsYet = "Încă nu sunt descriptori",
        noMarksYet = "Încă nu sunt note",
        qualFb = "Foarte bine",
        qualB = "Bine",
        qualS = "Suficient",
        qualI = "Insuficient",
        gradePrefix = "Nota ",
        thesisPrefix = "Teza: ",
        absTotal = "Total",
        absExcused = "Motivate",
        absUnexcused = "Nemotivate",
        absExcusedCountTemplate = "Motivate {count}",
        absUnexcusedCountTemplate = "Nemotivate {count}",
        absBySubject = "Pe discipline",
        absChronological = "Cronologic",
        absStatusExcused = "Motivată",
        absStatusUnexcused = "Nemotivată",
        absCountOneTemplate = "{count} absență",
        absCountFewTemplate = "{count} absențe",
        absCountManyTemplate = "{count} absențe",
        absExcusedBadgeTemplate = "{count} motivate",
        absUnexcusedBadgeTemplate = "{count} nemotivate",
        roomPrefixTemplate = "Sala {room}",
        today = "Astăzi",
        tomorrow = "Mâine",
        yesterday = "Ieri",
        inDaysOneTemplate = "Peste {count} zi",
        inDaysFewTemplate = "Peste {count} zile",
        inDaysManyTemplate = "Peste {count} zile",
        daysAgoOneTemplate = "Acum {count} zi",
        daysAgoFewTemplate = "Acum {count} zile",
        daysAgoManyTemplate = "Acum {count} zile",
        prevDay = "Ziua precedentă",
        nextDay = "Ziua următoare",
        breakTextTemplate = "Pauză {time}",
        lessonPeriodTemplate = "Ora {period}",
        lessonCountOneTemplate = "{count} oră",
        lessonCountFewTemplate = "{count} ore",
        lessonCountManyTemplate = "{count} ore",
        unitMinTemplate = "{mins} min",
        unitHTemplate = "{hours} h",
        unitHMinTemplate = "{hours} h {rest} min",
        studentLabel = "Elev",
        schoolLabel = "Școala",
        classMasterLabel = "Diriginte",
        studyYearLabel = "Anul de studiu",
        birthDateLabel = "Data nașterii",
        classPrefix = "Clasa ",
        teachersSection = "Profesori",
        classMasterBadge = "Diriginte",
        settingsTitle = "Setări",
        settingsLangTitle = "Limbă",
        settingsThemeTitle = "Temă",
        settingsThemeSystem = "Sistem",
        settingsThemeLight = "Luminoasă",
        settingsThemeDark = "Întunecată",
        settingsA11yTitle = "Opțiuni accesibilitate",
        simpleModeTitle = "Mod simplificat",
        simpleModeDesc = "Etichete prietenoase și butoane mai mari pentru elevii mici",
        contrastTitle = "Contrast sporit",
        contrastDesc = "Contururi mai clare și contrast mărit pentru text",
        reduceMotionTitle = "Reducere animații",
        reduceMotionDesc = "Dezactivează efectele decorative de tranziție",
        authTitle = "Autentificare",
        authLead = "Folosește contul tău de pe agenda.sime.md.",
        roleStudent = "Elev",
        roleParent = "Părinte",
        usernameLabel = "Nume de utilizator",
        passwordLabel = "Parolă",
        showPassword = "Arată parola",
        hidePassword = "Ascunde parola",
        loginSubmit = "Intră în cont",
        loginChecking = "Se verifică datele...",
        loginRequired = "Introdu numele de utilizator și parola.",
        logoutAction = "Deconectare",
        logoutInProgress = "Se închid sesiunea și datele locale…",
        logoutCleanupFailed = "Deconectare incompletă",
        logoutCleanupFailedDesc = "Sesiunea locală a fost închisă. Nu am putut finaliza curățarea datelor de pe dispozitiv. Reîncearcă.",
        logoutUnknownCacheDesc = "Unele date criptate nu pot fi asociate unui cont. Autentifică-te pentru a șterge datele acelui cont. Alte date neidentificate pot rămâne. Conectarea automată nu este disponibilă până la rezolvare.",
        logoutRecoverAccount = "Autentifică-te pentru curățare",
        logoutContinueUnknown = "Am înțeles, continuă manual",
        connectToSime = "Conectare la SIME",
        liveConnectedBadge = "SIME Live",
        switchToDemo = "Treci la modul Demo",
        errInvalidCredentials = "Numele de utilizator sau parola sunt incorecte.",
        errSessionExpired = "Sesiunea a expirat. Autentifică-te din nou.",
        errNetwork = "Serverul nu răspunde. Verifică conexiunea.",
        errRateLimited = "Prea multe încercări. Așteaptă câteva minute.",
        errStudentMismatch = "Datele primite nu corespund elevului selectat.",
        errGeneric = "A apărut o eroare neașteptată.",
        onboardingBadge = "Bun venit la Open SIME",
        onboardingTitle = "Agenda ta școlară, mai simplă și mai clară",
        onboardingSubtitle = "O aplicație gratuită și neoficială pentru agenda.sime.md, construită pentru elevi și părinți.",
        onboardingFeatureDirectTitle = "Conexiune directă cu agenda.sime.md",
        onboardingFeatureDirectDesc = "Te conectezi cu contul tău existent SIME. Aplicația comunică direct cu portalul oficial, fără servere intermediare.",
        onboardingFeaturePrivacyTitle = "Confidențialitate strictă în memorie",
        onboardingFeaturePrivacyDesc = "Parola și datele tale rămân doar pe dispozitivul tău în memoria temporară. Nu salvăm parole pe disc și nu folosim urmărire sau statistici.",
        onboardingFeatureCleanTitle = "Design prietenos și accesibil",
        onboardingFeatureCleanDesc = "Interfață curată, adaptată pentru toate vârstele, cu mod simplu pentru elevii mai mici și suport complet pentru teme întunecate și contrast ridicat.",
        onboardingActionContinue = "Continuă spre conectare",
        onboardingActionSettings = "Personalizare și accesibilitate",
        onboardingActionStart = "Începe acum",
        onboardingPointAgenda = "Agenda, notele și absențele tale într-un singur loc",
        onboardingPointPortal = "Conexiune directă cu portalul oficial agenda.sime.md",
        onboardingPointSecurity = "Datele tale sunt protejate; salvarea lor este opțională",
        onboardingActionNext = "Continuă",
        onboardingPage2Title = "Ziua ta școlară, simplificată",
        onboardingPage2Subtitle = "Orarul, notele și absențele — toate într-un singur loc.",
        onboardingGithubLabel = "Open SIME pe GitHub",
        onboardingPageIndicator = "Pagina {page} din {total}",
        credentialStorageFailed = "Nu am putut salva în siguranță datele de conectare. Dezactivează salvarea și încearcă din nou.",
        credentialRestoreFailed = "Nu am putut folosi datele de conectare salvate. Autentifică-te din nou.",
        cachedSessionNotice = "Date salvate pe dispozitiv. Nu au fost verificate acum la SIME.",
        cachedSessionRestoring = "Date salvate pe dispozitiv · Se verifică sesiunea SIME…",
        rememberMeLabel = "Salvează datele de conectare pe acest dispozitiv",
        rememberMeDesc = "Parola este criptată pe dispozitiv pentru conectarea automată. Deconectarea șterge datele salvate.",
        sessionRestoring = "Se conectează automat la agenda.sime.md...",
        sessionRestoreFailed = "Conectarea automată a eșuat. Te rugăm să te autentifici din nou.",
        signedOutHeroTitle = "Open SIME",
        signedOutHeroSubtitle = "Client neoficial și sigur pentru registrul electronic școlar agenda.sime.md",
        signedOutNoticeTitle = "Securitate și confidențialitate",
        signedOutNoticeDesc = "Conectează-te cu datele contului de elev sau părinte. Sesiunea este păstrată doar în memoria aplicației și este ștearsă la ieșire sau la închiderea aplicației.",
        signedOutActionSignIn = "Intră în cont",
        monthsLong = listOf(
            "ianuarie", "februarie", "martie", "aprilie", "mai", "iunie",
            "iulie", "august", "septembrie", "octombrie", "noiembrie", "decembrie",
        ),
        monthsShort = listOf(
            "ian", "feb", "mar", "apr", "mai", "iun",
            "iul", "aug", "sep", "oct", "nov", "dec",
        ),
        weekdaysLong = listOf("Luni", "Marți", "Miercuri", "Joi", "Vineri", "Sâmbătă", "Duminică"),
        weekdaysShort = listOf("Lu", "Ma", "Mi", "Jo", "Vi"),
    )

    val ru = AppStrings(
        language = AppLanguage.RU,
        appTitle = "Open SIME",
        samplePreviewBadge = "Демо",
        tabHome = "Главная",
        tabMarks = "Успеваемость",
        tabMarksSimple = "Мои оценки",
        tabTimetable = "Расписание",
        tabTimetableSimple = "Моё расписание",
        tabAbsences = "Пропуски",
        tabAbsencesSimple = "Мои пропуски",
        tabHomework = "Домашние задания",
        tabHomeworkSimple = "Что задали",
        tabProfile = "Профиль и учителя",
        tabProfileShort = "Профиль",
        tabProfileSimple = "Обо мне",
        actionSettings = "Настройки",
        actionClose = "Закрыть",
        actionRetry = "Повторить",
        themeToLight = "Переключить на светлую тему",
        themeToDark = "Переключить на тёмную тему",
        refreshAction = "Обновить",
        refreshing = "Обновление",
        timetableStale = "Сохранённое расписание может быть устаревшим.",
        timetableUnknown = "Не удалось проверить расписание на сегодня.",
        timetableDayUnavailable = "Расписание на этот день недоступно.",
        timetableDayUnavailableDesc = "Обновите данные, чтобы проверить расписание.",
        tomorrowUnknown = "Пока не удалось проверить расписание на завтра.",
        tomorrowFree = "Завтра занятий нет!",
        betweenLessons = "Между уроками",
        todaysLessons = "Уроки сегодня",
        liveBadge = "Идёт урок",
        nextBadge = "Далее",
        pastBadge = "Завершён",
        endedBadge = "Завершено",
        breakBadge = "Перемена",
        weekendBadge = "Выходной",
        freeDayBadge = "Свободно",
        lessonFallback = "Урок",
        timeLeftTemplate = "Осталось {time}",
        startsAtInTemplate = "{start}, через {time}",
        nextLessonStartsInTemplate = "Следующий урок через {time}",
        firstLessonStartsInTemplate = "Первый урок через {time}",
        lessonsFinishedToday = "Уроки на сегодня закончились",
        lastLessonInfoTemplate = "Последний урок: {subject}, до {end}",
        noLessonsTodayTitle = "Сегодня уроков по расписанию нет",
        noLessonsTodaySub = "На сегодня уроки не запланированы.",
        allMarks = "Все оценки",
        allHomework = "Все задания",
        recentGrades = "Последние оценки",
        homeworkPreview = "Задания и сроки",
        generalAverageEstimated = "Общий средний балл (расчётный)",
        generalAverage = "Общий средний балл",
        generalAverageUnavailable = "Общий средний балл недоступен: недостаточно данных",
        generalAverageSubjectsTemplate = "Рассчитано по предметам: {count}",
        expandDetails = "Развернуть детали",
        collapseDetails = "Свернуть детали",
        sem1ShortTemplate = "Сем. 1: {avg}",
        sem2ShortTemplate = "Сем. 2: {avg}",
        noAbsencesThisYear = "Нет пропусков в этом году",
        inThisSchoolYear = "в этом учебном году",
        lastGrade = "Последняя оценка",
        noGradesYetShort = "Оценок пока нет.",
        bandTop = "Отлично",
        bandGood = "Хорошо",
        bandOk = "Удовлетворительно",
        bandLow = "Неудовлетворительно",
        bandNone = "Без среднего",
        dataLoadErrorTitle = "Не удалось загрузить данные",
        noGradesTitle = "Оценок пока нет",
        noGradesSub = "Новые оценки появятся здесь после синхронизации.",
        noDisciplinesTitle = "Предметов пока нет",
        noDisciplinesSub = "Оценки появятся здесь после синхронизации с порталом.",
        noHomeworkTitle = "Нет заданий",
        noHomeworkSub = "На данный момент домашних заданий нет.",
        noHomeworkListSub = "Новые задания появятся здесь после синхронизации.",
        noDueDate = "Без срока",
        noLessonsTitle = "Нет уроков в расписании",
        noLessonsSub = "На этот день уроки не запланированы.",
        noAbsencesTitle = "Нет пропусков",
        noAbsencesSubTemplate = "В Семестре {sem} пропусков не зарегистрировано.",
        absencesNoDetailsTitle = "Детали недоступны на портале",
        absencesNoDetailsSubTemplate = "Портал сообщает о {total} пропусках в этом семестре, но без деталей по урокам.",
        noTeachersTitle = "Список учителей недоступен",
        noTeachersSub = "Учителя появятся после загрузки расписания и оценок.",
        discipline = "Предмет",
        marksLabelText = "Оценки",
        semester1Marks = "Семестр 1: Оценки",
        unknownSemesterMarks = "Семестр неизвестен",
        semester2Marks = "Семестр 2: Оценки",
        semester1 = "Семестр 1",
        semester2 = "Семестр 2",
        thesisBadge = "Тезис",
        scaleQualifiers = "Квалификативы",
        scaleDescriptors = "Дескрипторы",
        noQualifiersYet = "Квалификативов пока нет",
        noDescriptorsYet = "Дескрипторов пока нет",
        noMarksYet = "Оценок пока нет",
        qualFb = "Очень хорошо",
        qualB = "Хорошо",
        qualS = "Удовлетворительно",
        qualI = "Неудовлетворительно",
        gradePrefix = "Оценка ",
        thesisPrefix = "Тезис: ",
        absTotal = "Всего",
        absExcused = "Уважительные",
        absUnexcused = "Неуважительные",
        absExcusedCountTemplate = "Уважительных {count}",
        absUnexcusedCountTemplate = "Неуважительных {count}",
        absBySubject = "По предметам",
        absChronological = "Хронологически",
        absStatusExcused = "Уважительный",
        absStatusUnexcused = "Неуважительный",
        absCountOneTemplate = "{count} пропуск",
        absCountFewTemplate = "{count} пропуска",
        absCountManyTemplate = "{count} пропусков",
        absExcusedBadgeTemplate = "{count} уваж.",
        absUnexcusedBadgeTemplate = "{count} неуваж.",
        roomPrefixTemplate = "Каб. {room}",
        today = "Сегодня",
        tomorrow = "Завтра",
        yesterday = "Вчера",
        inDaysOneTemplate = "Через {count} день",
        inDaysFewTemplate = "Через {count} дня",
        inDaysManyTemplate = "Через {count} дней",
        daysAgoOneTemplate = "{count} день назад",
        daysAgoFewTemplate = "{count} дня назад",
        daysAgoManyTemplate = "{count} дней назад",
        prevDay = "Предыдущий день",
        nextDay = "Следующий день",
        breakTextTemplate = "Перемена {time}",
        lessonPeriodTemplate = "Урок {period}",
        lessonCountOneTemplate = "{count} урок",
        lessonCountFewTemplate = "{count} урока",
        lessonCountManyTemplate = "{count} уроков",
        unitMinTemplate = "{mins} мин",
        unitHTemplate = "{hours} ч",
        unitHMinTemplate = "{hours} ч {rest} мин",
        studentLabel = "Ученик",
        schoolLabel = "Школа",
        classMasterLabel = "Классный руководитель",
        studyYearLabel = "Учебный год",
        birthDateLabel = "Дата рождения",
        classPrefix = "Класс ",
        teachersSection = "Учителя",
        classMasterBadge = "Кл. руководитель",
        settingsTitle = "Настройки",
        settingsLangTitle = "Язык",
        settingsThemeTitle = "Тема",
        settingsThemeSystem = "Системная",
        settingsThemeLight = "Светлая",
        settingsThemeDark = "Тёмная",
        settingsA11yTitle = "Специальные возможности",
        simpleModeTitle = "Упрощённый режим",
        simpleModeDesc = "Понятные подписи и крупные кнопки для младших школьников",
        contrastTitle = "Повышенный контраст",
        contrastDesc = "Более чёткие границы и усиленный контраст текста",
        reduceMotionTitle = "Уменьшение анимации",
        reduceMotionDesc = "Отключить декоративные анимации и эффекты переходов",
        authTitle = "Вход в аккаунт",
        authLead = "Используйте свою учётную запись agenda.sime.md.",
        roleStudent = "Ученик",
        roleParent = "Родитель",
        usernameLabel = "Имя пользователя",
        passwordLabel = "Пароль",
        showPassword = "Показать пароль",
        hidePassword = "Скрыть пароль",
        loginSubmit = "Войти в аккаунт",
        loginChecking = "Проверка данных...",
        loginRequired = "Введите имя пользователя и пароль.",
        logoutAction = "Выйти",
        logoutInProgress = "Закрываем сеанс и удаляем локальные данные…",
        logoutCleanupFailed = "Выход не завершён",
        logoutCleanupFailedDesc = "Локальный сеанс закрыт. Не удалось завершить удаление данных с устройства. Попробуйте снова.",
        logoutUnknownCacheDesc = "Некоторые зашифрованные данные невозможно связать с аккаунтом. Войдите, чтобы удалить данные этого аккаунта. Другие неопознанные данные могут остаться. Автоматический вход недоступен до завершения очистки.",
        logoutRecoverAccount = "Войти для очистки",
        logoutContinueUnknown = "Понятно, продолжить вручную",
        connectToSime = "Подключиться к SIME",
        liveConnectedBadge = "SIME Live",
        switchToDemo = "Перейти в демо-режим",
        errInvalidCredentials = "Неверное имя пользователя или пароль.",
        errSessionExpired = "Сессия истекла. Войдите снова.",
        errNetwork = "Сервер не отвечает. Проверьте подключение.",
        errRateLimited = "Слишком много попыток. Подождите несколько минут.",
        errStudentMismatch = "Полученные данные не соответствуют выбранному ученику.",
        errGeneric = "Произошла непредвиденная ошибка.",
        onboardingBadge = "Добро пожаловать в Open SIME",
        onboardingTitle = "Ваш школьный дневник, проще и понятнее",
        onboardingSubtitle = "Бесплатное и неофициальное приложение для agenda.sime.md, созданное для учеников и родителей.",
        onboardingFeatureDirectTitle = "Прямое подключение к agenda.sime.md",
        onboardingFeatureDirectDesc = "Входите с существующей учётной записью SIME. Приложение связывается напрямую с официальным порталом без промежуточных серверов.",
        onboardingFeaturePrivacyTitle = "Строгая конфиденциальность в памяти",
        onboardingFeaturePrivacyDesc = "Пароль и данные остаются только на вашем устройстве во временной памяти. Мы не сохраняем пароли на диск и не используем аналитику.",
        onboardingFeatureCleanTitle = "Удобный и доступный дизайн",
        onboardingFeatureCleanDesc = "Понятный интерфейс для всех возрастов, простой режим для младших классов и полная поддержка тёмной темы и высокого контраста.",
        onboardingActionContinue = "Продолжить ко входу",
        onboardingActionSettings = "Настройки и доступность",
        onboardingActionStart = "Начать",
        onboardingPointAgenda = "Ваш дневник, оценки и пропуски в одном месте",
        onboardingPointPortal = "Прямое подключение к официальному порталу agenda.sime.md",
        onboardingPointSecurity = "Ваши данные защищены; их сохранение необязательно",
        onboardingActionNext = "Далее",
        onboardingPage2Title = "Ваш школьный день, проще",
        onboardingPage2Subtitle = "Расписание, оценки и пропуски — всё в одном месте.",
        onboardingGithubLabel = "Open SIME на GitHub",
        onboardingPageIndicator = "Страница {page} из {total}",
        credentialStorageFailed = "Не удалось безопасно сохранить данные для входа. Отключите сохранение и попробуйте снова.",
        credentialRestoreFailed = "Не удалось использовать сохранённые данные для входа. Войдите снова.",
        cachedSessionNotice = "Данные сохранены на устройстве. Сейчас они не проверены в SIME.",
        cachedSessionRestoring = "Сохранённые данные · Проверяем сеанс SIME…",
        rememberMeLabel = "Сохранить данные для входа на этом устройстве",
        rememberMeDesc = "Пароль зашифрован на устройстве для автоматического входа. При выходе сохранённые данные удаляются.",
        sessionRestoring = "Автоматическое подключение к agenda.sime.md...",
        sessionRestoreFailed = "Не удалось войти автоматически. Пожалуйста, войдите снова.",
        signedOutHeroTitle = "Open SIME",
        signedOutHeroSubtitle = "Неофициальный и безопасный клиент для школьного электронного журнала agenda.sime.md",
        signedOutNoticeTitle = "Безопасность и конфиденциальность",
        signedOutNoticeDesc = "Войдите с данными аккаунта ученика или родителя. Сессия хранится только в памяти приложения и удаляется при выходе или закрытии приложения.",
        signedOutActionSignIn = "Войти в аккаунт",
        monthsLong = listOf(
            "января", "февраля", "марта", "апреля", "мая", "июня",
            "июля", "августа", "сентября", "октября", "ноября", "декабря",
        ),
        monthsShort = listOf(
            "янв", "фев", "мар", "апр", "май", "июн",
            "июл", "авг", "сен", "окт", "ноя", "дек",
        ),
        weekdaysLong = listOf("Понедельник", "Вторник", "Среда", "Четверг", "Пятница", "Суббота", "Воскресенье"),
        weekdaysShort = listOf("Пн", "Вт", "Ср", "Чт", "Пт"),
    )

    val en = AppStrings(
        language = AppLanguage.EN,
        appTitle = "Open SIME",
        samplePreviewBadge = "Demo",
        tabHome = "Home",
        tabMarks = "Grades",
        tabMarksSimple = "My Grades",
        tabTimetable = "Timetable",
        tabTimetableSimple = "My Schedule",
        tabAbsences = "Absences",
        tabAbsencesSimple = "My Attendance",
        tabHomework = "Homework",
        tabHomeworkSimple = "My Homework",
        tabProfile = "Profile & Teachers",
        tabProfileShort = "Profile",
        tabProfileSimple = "About Me",
        actionSettings = "Settings",
        actionClose = "Close",
        actionRetry = "Try again",
        themeToLight = "Switch to light theme",
        themeToDark = "Switch to dark theme",
        refreshAction = "Refresh",
        refreshing = "Refreshing",
        timetableStale = "The saved timetable may be out of date.",
        timetableUnknown = "Today’s timetable cannot be verified.",
        timetableDayUnavailable = "The timetable for this day is unavailable.",
        timetableDayUnavailableDesc = "Refresh to check the timetable.",
        tomorrowUnknown = "Tomorrow’s timetable cannot currently be verified.",
        tomorrowFree = "No lessons tomorrow!",
        betweenLessons = "Between lessons",
        todaysLessons = "Today's lessons",
        liveBadge = "In progress",
        nextBadge = "Next",
        pastBadge = "Finished",
        endedBadge = "Ended",
        breakBadge = "Break",
        weekendBadge = "Weekend",
        freeDayBadge = "Day off",
        lessonFallback = "Lesson",
        timeLeftTemplate = "{time} left",
        startsAtInTemplate = "{start}, in {time}",
        nextLessonStartsInTemplate = "Next lesson starts in {time}",
        firstLessonStartsInTemplate = "First lesson starts in {time}",
        lessonsFinishedToday = "Today's lessons have ended",
        lastLessonInfoTemplate = "Last lesson: {subject}, until {end}",
        noLessonsTodayTitle = "No lessons scheduled today",
        noLessonsTodaySub = "There are no lessons scheduled for today.",
        allMarks = "All grades",
        allHomework = "All homework",
        recentGrades = "Recent grades",
        homeworkPreview = "Homework & Deadlines",
        generalAverageEstimated = "General GPA (estimated)",
        generalAverage = "General average",
        generalAverageUnavailable = "General average unavailable: incomplete data",
        generalAverageSubjectsTemplate = "Calculated from {count} subjects",
        expandDetails = "Expand details",
        collapseDetails = "Collapse details",
        sem1ShortTemplate = "Sem. 1: {avg}",
        sem2ShortTemplate = "Sem. 2: {avg}",
        noAbsencesThisYear = "No absences this year",
        inThisSchoolYear = "this school year",
        lastGrade = "Latest grade",
        noGradesYetShort = "No grades yet.",
        bandTop = "Excellent",
        bandGood = "Good",
        bandOk = "Sufficient",
        bandLow = "Insufficient",
        bandNone = "No average",
        dataLoadErrorTitle = "Could not load data",
        noGradesTitle = "No grades yet",
        noGradesSub = "New grades will appear here after sync.",
        noDisciplinesTitle = "No subjects yet",
        noDisciplinesSub = "Grades appear here after syncing with the portal.",
        noHomeworkTitle = "No homework",
        noHomeworkSub = "You have no homework right now.",
        noHomeworkListSub = "New homework assignments will appear here after sync.",
        noDueDate = "No due date",
        noLessonsTitle = "No lessons scheduled",
        noLessonsSub = "There are no lessons scheduled for this day.",
        noAbsencesTitle = "No absences",
        noAbsencesSubTemplate = "No absences recorded in Semester {sem}.",
        absencesNoDetailsTitle = "Details unavailable on portal",
        absencesNoDetailsSubTemplate = "The portal reports {total} absences in this semester, but without lesson breakdown.",
        noTeachersTitle = "Teacher list unavailable",
        noTeachersSub = "Teachers will appear after schedule and grades are loaded.",
        discipline = "Subject",
        marksLabelText = "Grades",
        semester1Marks = "Semester 1: Grades",
        unknownSemesterMarks = "Semester unknown",
        semester2Marks = "Semester 2: Grades",
        semester1 = "Semester 1",
        semester2 = "Semester 2",
        thesisBadge = "Thesis",
        scaleQualifiers = "Qualifiers",
        scaleDescriptors = "Descriptors",
        noQualifiersYet = "No qualifiers yet",
        noDescriptorsYet = "No descriptors yet",
        noMarksYet = "No marks yet",
        qualFb = "Very Good",
        qualB = "Good",
        qualS = "Sufficient",
        qualI = "Insufficient",
        gradePrefix = "Grade ",
        thesisPrefix = "Thesis: ",
        absTotal = "Total",
        absExcused = "Excused",
        absUnexcused = "Unexcused",
        absExcusedCountTemplate = "Excused {count}",
        absUnexcusedCountTemplate = "Unexcused {count}",
        absBySubject = "By subject",
        absChronological = "Chronological",
        absStatusExcused = "Excused",
        absStatusUnexcused = "Unexcused",
        absCountOneTemplate = "{count} absence",
        absCountFewTemplate = "{count} absences",
        absCountManyTemplate = "{count} absences",
        absExcusedBadgeTemplate = "{count} excused",
        absUnexcusedBadgeTemplate = "{count} unexcused",
        roomPrefixTemplate = "Room {room}",
        today = "Today",
        tomorrow = "Tomorrow",
        yesterday = "Yesterday",
        inDaysOneTemplate = "In {count} day",
        inDaysFewTemplate = "In {count} days",
        inDaysManyTemplate = "In {count} days",
        daysAgoOneTemplate = "{count} day ago",
        daysAgoFewTemplate = "{count} days ago",
        daysAgoManyTemplate = "{count} days ago",
        prevDay = "Previous day",
        nextDay = "Next day",
        breakTextTemplate = "Break {time}",
        lessonPeriodTemplate = "Period {period}",
        lessonCountOneTemplate = "{count} lesson",
        lessonCountFewTemplate = "{count} lessons",
        lessonCountManyTemplate = "{count} lessons",
        unitMinTemplate = "{mins} min",
        unitHTemplate = "{hours} h",
        unitHMinTemplate = "{hours} h {rest} min",
        studentLabel = "Student",
        schoolLabel = "School",
        classMasterLabel = "Class master",
        studyYearLabel = "Study year",
        birthDateLabel = "Date of birth",
        classPrefix = "Class ",
        teachersSection = "Teachers",
        classMasterBadge = "Class master",
        settingsTitle = "Settings",
        settingsLangTitle = "Language",
        settingsThemeTitle = "Theme",
        settingsThemeSystem = "System",
        settingsThemeLight = "Light",
        settingsThemeDark = "Dark",
        settingsA11yTitle = "Accessibility options",
        simpleModeTitle = "Simple mode",
        simpleModeDesc = "Friendly labels and larger buttons for younger students",
        contrastTitle = "High contrast",
        contrastDesc = "Stronger borders and increased text contrast",
        reduceMotionTitle = "Reduce motion",
        reduceMotionDesc = "Disable decorative animations and transition effects",
        authTitle = "Sign in",
        authLead = "Use your agenda.sime.md account.",
        roleStudent = "Student",
        roleParent = "Parent",
        usernameLabel = "Username",
        passwordLabel = "Password",
        showPassword = "Show password",
        hidePassword = "Hide password",
        loginSubmit = "Sign in",
        loginChecking = "Verifying credentials...",
        loginRequired = "Please enter your username and password.",
        logoutAction = "Log out",
        logoutInProgress = "Closing the session and clearing local data…",
        logoutCleanupFailed = "Sign-out incomplete",
        logoutCleanupFailedDesc = "The local session is closed. We couldn't finish clearing this device's data. Please retry.",
        logoutUnknownCacheDesc = "Some encrypted data cannot be linked to an account. Sign in to clear that account's data. Other unidentified data may remain. Automatic sign-in is unavailable until cleanup is resolved.",
        logoutRecoverAccount = "Sign in to clean up",
        logoutContinueUnknown = "I understand, continue manually",
        connectToSime = "Connect to SIME",
        liveConnectedBadge = "SIME Live",
        switchToDemo = "Switch to Demo",
        errInvalidCredentials = "Incorrect username or password.",
        errSessionExpired = "Your session has expired. Please sign in again.",
        errNetwork = "Server is not responding. Check your connection.",
        errRateLimited = "Too many attempts. Please wait a few minutes.",
        errStudentMismatch = "Received data does not match the selected student.",
        errGeneric = "An unexpected error occurred.",
        onboardingBadge = "Welcome to Open SIME",
        onboardingTitle = "Your school agenda, simpler and clearer",
        onboardingSubtitle = "A free, unofficial client for agenda.sime.md, designed for students and parents.",
        onboardingFeatureDirectTitle = "Direct connection to agenda.sime.md",
        onboardingFeatureDirectDesc = "Sign in with your existing SIME credentials. The app talks directly to the official portal without proxy servers.",
        onboardingFeaturePrivacyTitle = "Strict in-memory privacy",
        onboardingFeaturePrivacyDesc = "Your password and data stay on your device in temporary memory only. No credentials saved to disk, no analytics or telemetry.",
        onboardingFeatureCleanTitle = "Friendly, accessible design",
        onboardingFeatureCleanDesc = "Clean interface for all ages, simple mode for younger students, and full support for dark and high-contrast themes.",
        onboardingActionContinue = "Continue to Sign In",
        onboardingActionSettings = "Preferences & Accessibility",
        onboardingActionStart = "Get started",
        onboardingPointAgenda = "Your school agenda, marks, and absences in one place",
        onboardingPointPortal = "Direct connection to the official agenda.sime.md portal",
        onboardingPointSecurity = "Your credentials are protected; saving them is optional",
        onboardingActionNext = "Continue",
        onboardingPage2Title = "Your school day, simplified",
        onboardingPage2Subtitle = "Timetable, grades and absences, all in one place.",
        onboardingGithubLabel = "Open SIME on GitHub",
        onboardingPageIndicator = "Page {page} of {total}",
        credentialStorageFailed = "Couldn't securely save your login details. Turn off saving and try again.",
        credentialRestoreFailed = "Couldn't use the saved login. Please sign in again.",
        cachedSessionNotice = "Saved data on this device. It has not been checked with SIME now.",
        cachedSessionRestoring = "Saved data · Checking the SIME session…",
        rememberMeLabel = "Remember login on this device",
        rememberMeDesc = "Your password is encrypted on this device for automatic sign-in. Signing out removes the saved login.",
        sessionRestoring = "Connecting to agenda.sime.md...",
        sessionRestoreFailed = "Automatic sign-in failed. Please sign in again.",
        signedOutHeroTitle = "Open SIME",
        signedOutHeroSubtitle = "Unofficial, privacy-first client for the agenda.sime.md electronic school register",
        signedOutNoticeTitle = "Privacy and Security",
        signedOutNoticeDesc = "Sign in using your student or parent SIME account. Sessions exist in memory only and end when you log out or close the app.",
        signedOutActionSignIn = "Sign in",
        monthsLong = listOf(
            "January", "February", "March", "April", "May", "June",
            "July", "August", "September", "October", "November", "December",
        ),
        monthsShort = listOf(
            "Jan", "Feb", "Mar", "Apr", "May", "Jun",
            "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ),
        weekdaysLong = listOf("Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"),
        weekdaysShort = listOf("Mon", "Tue", "Wed", "Thu", "Fri"),
    )

    fun forLanguage(language: AppLanguage): AppStrings = when (language) {
        AppLanguage.RO -> ro
        AppLanguage.RU -> ru
        AppLanguage.EN -> en
    }
}

val LocalAppStrings = staticCompositionLocalOf { AppStringCatalog.ro }

/**
 * Maps typed portal and data errors to localized user-facing messages.
 */
fun AppStrings.errorMessageFor(error: Throwable?): String = when (error) {
    is SimeCredentialRestoreError -> credentialRestoreFailed
    is SimeCredentialStorageError -> credentialStorageFailed
    is SimeSessionExpiredError -> errSessionExpired
    is SimeStudentMismatchError, is StudentMismatchException -> errStudentMismatch
    is SimeRateLimitError -> errRateLimited
    is SimeNetworkError -> when {
        generateSequence(error.cause) { it.cause }.any { it is java.net.SocketTimeoutException } -> when (language) {
            AppLanguage.RO -> "Conexiunea a durat prea mult. Încearcă din nou."
            AppLanguage.RU -> "Время ожидания истекло. Попробуйте ещё раз."
            AppLanguage.EN -> "The connection timed out. Try again."
        }
        generateSequence(error.cause) { it.cause }.any { it is java.net.UnknownHostException } -> when (language) {
            AppLanguage.RO -> "Adresa SIME nu a putut fi găsită. Încearcă din nou."
            AppLanguage.RU -> "Не удалось найти адрес SIME. Попробуйте ещё раз."
            AppLanguage.EN -> "Couldn't resolve the SIME address. Try again."
        }
        generateSequence(error.cause) { it.cause }.any { it is java.net.ConnectException } -> when (language) {
            AppLanguage.RO -> "Conexiunea la SIME a eșuat. Încearcă din nou."
            AppLanguage.RU -> "Не удалось соединиться с SIME. Попробуйте ещё раз."
            AppLanguage.EN -> "Couldn't establish a connection to SIME. Try again."
        }
        else -> when (language) {
            AppLanguage.RO -> "Nu ne putem conecta la SIME. Verifică internetul și încearcă din nou."
            AppLanguage.RU -> "Не удалось подключиться к SIME. Проверьте интернет и повторите попытку."
            AppLanguage.EN -> "Can't connect to SIME. Check your internet and try again."
        }
    }
    is SimeServerError, is SimeMaintenanceError -> when (language) {
        AppLanguage.RO -> "SIME este temporar indisponibil. Încearcă mai târziu."
        AppLanguage.RU -> "SIME временно недоступен. Попробуйте позже."
        AppLanguage.EN -> "SIME is temporarily unavailable. Try again later."
    }
    is SimeParseError, is SimeUnexpectedPageError -> when (language) {
        AppLanguage.RO -> "Răspunsul SIME este incomplet sau invalid. Încearcă din nou."
        AppLanguage.RU -> "Ответ SIME неполный или некорректный. Попробуйте ещё раз."
        AppLanguage.EN -> "SIME returned an incomplete or invalid response. Try again."
    }
    is SimeLoginRejectedError -> errInvalidCredentials
    is SimePortalError -> when (error.code) {
        SimeErrorCode.PORTAL_LOGIN_REJECTED -> errInvalidCredentials
        SimeErrorCode.PORTAL_THROTTLED -> errRateLimited
        SimeErrorCode.STUDENT_MISMATCH -> errStudentMismatch
        else -> errGeneric
    }
    else -> errGeneric
}
