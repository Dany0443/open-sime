package md.sime.opensime.core.model

import java.math.BigDecimal
import java.math.RoundingMode
import java.text.Normalizer
import java.util.Locale

actual typealias GradeLocale = Locale

internal actual fun gradeLocale(languageTag: String): GradeLocale = Locale.forLanguageTag(languageTag)
internal actual fun formatAverage(value: Double, locale: GradeLocale): String =
    String.format(locale, "%.2f", value)
internal actual fun normalizeSubject(subject: String): String =
    Normalizer.normalize(subject, Normalizer.Form.NFC)

internal actual fun decimalMean(values: List<Double>): Double? {
    if (values.isEmpty() || values.any { !it.isFinite() }) return null
    val sum = values.fold(BigDecimal.ZERO) { total, value -> total + BigDecimal.valueOf(value) }
    return sum.divide(BigDecimal.valueOf(values.size.toLong()), 2, RoundingMode.DOWN).toDouble()
}
