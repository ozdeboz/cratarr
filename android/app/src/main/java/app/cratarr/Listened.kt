package app.cratarr

/**
 * What a track has been listened to since it was reached, and whether that counts as a play (LH-2: half its length or four minutes,
 * whichever comes first). Listening is the time it played: a seek, a wind and a pause add nothing. Both are the rules crate's (`plays`)
 * where its library loaded ([RustRules]), else this app's own Kotlin.
 */
class Listened {
    /** Listened so far (ms). */
    var ms = 0.0
        private set

    /** Where the track last stood, and when; null before it was first looked at. */
    private var last: Pair<Long, Long>? = null

    /** The track stands at [positionMs] at [clockMs], having played there from where it last stood. */
    fun playedTo(positionMs: Long, clockMs: Long) {
        last?.let { (from, at) -> ms += heard(from.toDouble(), positionMs.toDouble(), (clockMs - at).toDouble()) }
        last = positionMs to clockMs
    }

    /** It goes on from [positionMs]: after a seek, or where a wind landed. */
    fun goesOnFrom(positionMs: Long, clockMs: Long) {
        last = positionMs to clockMs
    }

    /** Whether it counts as a play of a track [lengthMs] long (0: not known). */
    fun counts(lengthMs: Long): Boolean = lengthMs.toDouble().let { if (RustRules.on) app.cratarr.rules.playCounts(ms, it) else kotlinCounts(ms, it) }

    companion object {
        /** Four minutes listened count a play, whatever the track's length (`plays::COUNT_MOST_MS`). */
        private const val ENOUGH_MS = 240_000.0

        private fun heard(fromMs: Double, toMs: Double, wallMs: Double): Double =
            if (RustRules.on) app.cratarr.rules.playHeardMs(fromMs, toMs, wallMs) else kotlinHeard(fromMs, toMs, wallMs)

        /** What one stretch of playing adds, as this app's own Kotlin, for the unit tests and a device where the library did not
         *  load: as far as it moved, never more than the time that passed. */
        fun kotlinHeard(fromMs: Double, toMs: Double, wallMs: Double): Double = maxOf(minOf(toMs - fromMs, wallMs), 0.0)

        /** Whether so much listened counts as a play, as this app's own Kotlin (as [kotlinHeard]). A length not known: four minutes. */
        fun kotlinCounts(listenedMs: Double, lengthMs: Double?): Boolean =
            listenedMs >= minOf(lengthMs?.takeIf { it > 0 }?.div(2) ?: ENOUGH_MS, ENOUGH_MS)
    }
}
