package md.sime.opensime.core.model

private val descriptorClass = Regex(
    """^(?:clasa\s+)?(?:a\s+)?(?:(?:9|12)(?![0-9])|(?:ix|xii)(?![0-9ivx]))""",
    RegexOption.IGNORE_CASE,
)
private val personalDevelopment = Regex(
    """dezvoltarea?[\s\p{Z}]+personal[ăa]:?""",
    RegexOption.IGNORE_CASE,
)

// The same codes can be numeric grades in other classes. Use only this student's profile.
internal fun StudentAgendaSnapshot.withClassDescriptors(): StudentAgendaSnapshot {
    if (!descriptorClass.containsMatchIn(student.className.trim())) return this

    fun MarkItem.asDescriptor() = copy(value = MarkValue.Other(value.displayText))

    return copy(
        recentMarks = recentMarks.map {
            if (personalDevelopment.matches(it.subject.trim())) it.asDescriptor() else it
        },
        subjectSummaries = subjectSummaries.map { summary ->
            if (!personalDevelopment.matches(summary.subject.trim())) summary
            else summary.copy(
                scale = SubjectScale.DESCRIPTOR,
                marks = summary.marks.map { it.asDescriptor() },
                portalAverage = null,
                portalSemesterAverageCandidates = emptyMap(),
                portalAnnualAverageCandidate = null,
            )
        },
    )
}
