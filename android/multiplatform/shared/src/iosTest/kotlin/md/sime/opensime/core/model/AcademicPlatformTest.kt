package md.sime.opensime.core.model

import kotlin.test.Test

class AcademicPlatformTest {
    @Test
    fun truncatesOnceAfterSummingExactDecimals() {
        check(decimalMean(listOf(8.1, 8.2)) == 8.15)
        check(decimalMean(listOf(8.0, 9.0, 9.0)) == 8.66)
        check(decimalMean(emptyList()) == null)
        check(decimalMean(listOf(Double.NaN)) == null)
    }

    @Test
    fun thesisCountsForHalfTheProvisionalAverage() {
        fun mark(id: String, value: Double, thesis: Boolean = false) =
            MarkItem(id, "A", MarkValue.Numeric(value), "", 1, isThesis = thesis)

        val subject = SubjectMarksSummary(
            "A", "", 1,
            listOf(mark("a", 7.0), mark("b", 8.0), mark("c", 10.0, thesis = true)),
        )
        check(subject.resolveProvisionalSemesterAverage(1)?.value == 8.75)
    }

    @Test
    fun normalizesRomanianTextAndUsesTheRequestedLocale() {
        check(SubjectMarksSummary.isSocietyEducation("Educat\u0326ie pentru societate"))
        val average = AverageMetric(8.5, isEstimated = true)
        check(average.formatted() == "8,50")
        check(average.formatted(GradeLocale("en-US")) == "8.50")
    }
}
