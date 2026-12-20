package md.sime.opensime.core.model

expect class GradeLocale

internal expect fun gradeLocale(languageTag: String = "ro-MD"): GradeLocale
internal expect fun formatAverage(value: Double, locale: GradeLocale): String
internal expect fun normalizeSubject(subject: String): String
internal expect fun decimalMean(values: List<Double>): Double?
