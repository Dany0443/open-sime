package md.sime.opensime.core.i18n

internal enum class Failure { REJECTED, NETWORK, THROTTLED, EXPIRED, MISMATCH, INVALID_RESPONSE, STORAGE }

internal class PortalFailure(val kind: Failure) : Exception()

internal fun AppStrings.errorMessageFor(error: Throwable): String = when ((error as? PortalFailure)?.kind) {
    Failure.REJECTED -> errInvalidCredentials
    Failure.NETWORK -> errNetwork
    Failure.THROTTLED -> errRateLimited
    Failure.EXPIRED -> errSessionExpired
    Failure.MISMATCH -> errStudentMismatch
    else -> errGeneric
}
