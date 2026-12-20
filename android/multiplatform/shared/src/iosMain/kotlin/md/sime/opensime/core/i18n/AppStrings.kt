package md.sime.opensime.core.i18n

// Subset of the Android AppStringCatalog used by the offline iOS host.
internal class AppStrings(
    val localeTag: String,
    val appTitle: String,
    val samplePreviewBadge: String,
    val tabMarks: String,
    val tabTimetable: String,
    val tabAbsences: String,
    val tabHomework: String,
    val generalAverageEstimated: String,
    val thesisPrefix: String,
) {
    companion object {
        fun forLanguage(language: String): AppStrings = when (language) {
            "ru" -> AppStrings(
                localeTag = "ru-RU",
                appTitle = "Open SIME",
                samplePreviewBadge = "Демо",
                tabMarks = "Успеваемость",
                tabTimetable = "Расписание",
                tabAbsences = "Пропуски",
                tabHomework = "Домашние задания",
                generalAverageEstimated = "Общий средний балл (расчётный)",
                thesisPrefix = "Тезис: ",
            )
            "en" -> AppStrings(
                localeTag = "en-US",
                appTitle = "Open SIME",
                samplePreviewBadge = "Demo",
                tabMarks = "Grades",
                tabTimetable = "Timetable",
                tabAbsences = "Absences",
                tabHomework = "Homework",
                generalAverageEstimated = "General GPA (estimated)",
                thesisPrefix = "Thesis: ",
            )
            else -> AppStrings(
                localeTag = "ro-RO",
                appTitle = "Open SIME",
                samplePreviewBadge = "Demo",
                tabMarks = "Reușita",
                tabTimetable = "Orar",
                tabAbsences = "Absențe",
                tabHomework = "Teme",
                generalAverageEstimated = "Media generală (estimată)",
                thesisPrefix = "Teza: ",
            )
        }
    }
}
