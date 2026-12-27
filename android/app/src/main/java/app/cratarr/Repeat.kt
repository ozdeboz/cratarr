/*
 * Repeat (decision 0033, amended 2026-12-21; MORE-8): the queue goes round, by this device's player, which alone knows when a track
 * ends (and has to without a connection, without a gap). The next round waits after the queue's own tracks, in the "repeat" lane; once
 * it plays, the round played makes way, so the queue keeps its length. It stays when something new plays. What goes where is the rules
 * crate's (`repeat_round`, `repeat_previous`): Kotlin holds no decisions. Media3's own repeat stays off.
 */
package app.cratarr

import android.content.Context
import androidx.media3.common.MediaItem
import androidx.media3.common.Player
import app.cratarr.rules.QueueLane
import app.cratarr.rules.QueueRound
import app.cratarr.rules.QueueTrack
import app.cratarr.rules.repeatPrevious
import app.cratarr.rules.repeatRound
import org.json.JSONArray
import org.json.JSONObject

object Repeat {
    const val OFF = "off"
    const val ALL = "all"
    const val LANE = "repeat"

    /** The queue's own tracks, by entry, as the last [round] left them: another order or others since are an edit. Null for a queue
     *  that comes as it is ([taken]). */
    private var own: List<String>? = null

    /** A round began under a wind, which keeps places in the queue: the one played makes way once it has landed. */
    var owed = false
        private set

    fun mode(context: Context): String = named(Prefs(context).repeat)

    /** A mode as Cratarr, the page or a kept queue names it: one, from before MORE-8, is off. */
    fun named(mode: String?): String = if (mode == ALL) ALL else OFF

    /** On, which turns Autoplay off (decision 0036: both say what comes after the queue), or off, its round ahead out. Radio lives with
     *  both. */
    fun set(context: Context, player: Player, mode: String, locate: (MediaItem) -> MediaItem) {
        val m = named(mode)
        Prefs(context).repeat = m
        if (m == ALL && Autoplay.get(context) != null) Autoplay.set(context, player, null)
        round(context, player, false, locate)
    }

    /** The queue as it comes now, a round ahead in it as it is: something new played, a queue taken up, what is to come replaced (a
     *  shuffle, an Undo). */
    fun taken() {
        own = null
    }

    /** Previous on the queue's first track: to its last own one. True when it did. */
    fun previous(context: Context, player: Player): Boolean {
        if (mode(context) != ALL || player.currentPosition > PlayerService.RESTART_AFTER_MS) return false
        val to = try {
            repeatPrevious((0 until player.mediaItemCount).map { laneOf(trackOf(player.getMediaItemAt(it))) }, player.currentMediaItemIndex.toUInt())
        } catch (e: LinkageError) {
            null
        } ?: return false
        player.seekTo(to.toInt(), 0)
        return true
    }

    /** The round ahead made, made again or taken out, and the round played gone once the next one plays: after a track began, after an
     *  edit, and when repeat goes on or off. [winds]: the tape does, by places in this queue. */
    fun round(context: Context, player: Player, winds: Boolean, locate: (MediaItem) -> MediaItem) {
        val count = player.mediaItemCount
        val playing = player.currentMediaItemIndex
        owed = false
        if (playing !in 0 until count) return taken()
        val tracks = (0 until count).map { trackOf(player.getMediaItemAt(it)) ?: JSONObject() }
        val now = ownOf(tracks)
        val queue = tracks.mapIndexed { i, t -> QueueTrack(player.getMediaItemAt(i).mediaId, if (t.has("n")) t.optInt("n").toUInt() else null, laneOf(t)) }
        val made = try {
            repeatRound(queue, playing.toUInt(), mode(context) == ALL, own != null && own != now)
        } catch (e: LinkageError) {
            null
        }
        if (made != null && winds) {
            owed = true
            return
        }
        own = now
        val turned = turned(made ?: return, count) { queue[it].lane == QueueLane.REPEAT }
        // New entries for the round ahead's tracks; their places in the album or playlist stay.
        val ahead = JSONArray(turned.copies.map { waiting(tracks[it]) })
        arrange(player, turned.order, mediaItems(ahead).map(locate))
        if (turned.begun.isNotEmpty()) {
            // At once, in place: the same file, so the one that plays goes on without a gap.
            val places = turned.begun.first()..turned.begun.last()
            player.replaceMediaItems(places.first, places.last + 1, places.map { i -> player.getMediaItemAt(i).let { if (i in turned.begun) ownNow(it) else it } })
        }
        own = ownOf((0 until player.mediaItemCount).mapNotNull { trackOf(player.getMediaItemAt(it)) })
    }

    private fun ownOf(tracks: List<JSONObject>) = tracks.filter { laneOf(it) == QueueLane.OWN }.mapNotNull(::trackKey)

    /** A track again, as the round ahead has it: in its lane, asked for by no one. */
    internal fun waiting(track: JSONObject) = JSONObject(track.toString()).apply {
        remove("entry")
        remove("asked_by")
        put("lane", LANE)
    }

    /** A track of the round that begins: the queue's own. */
    private fun ownNow(item: MediaItem) = retold(item) { remove("lane") }
}

/**
 * What [repeatRound] made, for a queue of `count`: its [order] as [arrange] takes it (a place from `count` on is one of the [copies]),
 * the places those are copies of, and the places in the new order of the tracks that waited and are the queue's own now ([begun]).
 */
internal class Turned(val order: List<Int>, val copies: List<Int>, val begun: List<Int>)

/** [round] read for a queue of [count], [waited] saying which of its places the round ahead had. A place named again is a copy. */
internal fun turned(round: QueueRound, count: Int, waited: (Int) -> Boolean): Turned {
    val named = mutableSetOf<Int>()
    val copies = mutableListOf<Int>()
    val begun = mutableListOf<Int>()
    val order = round.order.mapIndexed { at, track ->
        val from = track.from.toInt()
        if (named.add(from)) {
            if (waited(from) && !track.waits) begun += at
            from
        } else {
            copies += from
            count + copies.size - 1
        }
    }
    return Turned(order, copies, begun)
}
