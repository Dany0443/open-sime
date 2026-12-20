package md.sime.opensime.core.portal

internal fun decompose(value: String): String =
    java.text.Normalizer.normalize(value, java.text.Normalizer.Form.NFD)
