package md.sime.opensime.core.i18n

import md.sime.opensime.core.portal.*

internal fun AppStrings.errorMessageFor(error: Throwable): String = when (error) {
    is SimeLoginRejectedError -> errInvalidCredentials
    is SimeNetworkError -> errNetwork
    is SimeRateLimitError -> errRateLimited
    is SimeSessionExpiredError -> errSessionExpired
    is SimeStudentMismatchError -> errStudentMismatch
    is StorageFailure -> credentialStorageFailed
    else -> errGeneric
}
