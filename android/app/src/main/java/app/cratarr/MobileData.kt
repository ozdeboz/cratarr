package app.cratarr

/**
 * What this device does on mobile data, as the page's Sync says it ("Mobile data"): All; Not downloads, which wait for Wi-Fi; or None,
 * where Cratarr is out of reach and only what is on the device plays. Mobile data is any connection paid for by the byte
 * ([Net.metered]), another phone's hotspot too, as downloads have it.
 */
object MobileData {
    const val ALL = "all"
    const val NOT_DOWNLOADS = "notDownloads"
    const val NONE = "none"

    /** A choice as the page or the settings name it; any other is the default. */
    fun named(said: String?): String = if (said == ALL || said == NONE) said else NOT_DOWNLOADS

    /** Whether downloads go over mobile data too. */
    fun downloads(said: String): Boolean = said == ALL

    /** Whether Cratarr is out of reach here, on a connection that is [metered] or not. */
    fun off(said: String, metered: Boolean): Boolean = said == NONE && metered
}
