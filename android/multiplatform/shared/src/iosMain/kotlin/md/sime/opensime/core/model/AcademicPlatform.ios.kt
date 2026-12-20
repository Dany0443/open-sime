package md.sime.opensime.core.model

import platform.Foundation.NSDecimalNumber
import platform.Foundation.NSDecimalNumberHandler
import platform.Foundation.NSLocale
import platform.Foundation.NSNumberFormatter
import platform.Foundation.NSNumberFormatterDecimalStyle
import platform.Foundation.NSNumberFormatterRoundHalfUp
import platform.Foundation.NSRoundingMode
import platform.Foundation.NSString
import platform.Foundation.precomposedStringWithCanonicalMapping

actual class GradeLocale(identifier: String) {
    internal val native = NSLocale(localeIdentifier = identifier)
}

internal actual fun gradeLocale(languageTag: String): GradeLocale = GradeLocale(languageTag)

private val decimalLocale = NSLocale(localeIdentifier = "en_US_POSIX")
private fun decimal(value: Number) = NSDecimalNumber.decimalNumberWithString(value.toString(), decimalLocale)

internal actual fun formatAverage(value: Double, locale: GradeLocale): String =
    NSNumberFormatter().apply {
        this.locale = locale.native
        numberStyle = NSNumberFormatterDecimalStyle
        usesGroupingSeparator = false
        minimumFractionDigits = 2u
        maximumFractionDigits = 2u
        roundingMode = NSNumberFormatterRoundHalfUp
    }.stringFromNumber(decimal(value)) ?: value.toString()

@Suppress("CAST_NEVER_SUCCEEDS")
internal actual fun normalizeSubject(subject: String): String =
    (subject as NSString).precomposedStringWithCanonicalMapping

internal actual fun decimalMean(values: List<Double>): Double? {
    if (values.isEmpty() || values.any { !it.isFinite() }) return null
    val sum = values.fold(NSDecimalNumber.zero) { total, value -> total.decimalNumberByAdding(decimal(value)) }
    // Grade values are non-negative. Truncate only after the division, as on Android.
    val truncate = NSDecimalNumberHandler(
        roundingMode = NSRoundingMode.NSRoundDown,
        scale = 2,
        raiseOnExactness = false,
        raiseOnOverflow = false,
        raiseOnUnderflow = false,
        raiseOnDivideByZero = false,
    )
    return sum.decimalNumberByDividingBy(decimal(values.size))
        .decimalNumberByRoundingAccordingToBehavior(truncate).doubleValue
}
