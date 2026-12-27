package app.cratarr

import androidx.media3.common.MediaItem
import androidx.media3.common.Player

/**
 * The playing track's place as the rules count it (`rules::jump_place`, `rules::play_queued`): -1 with nothing in the queue;
 * the queue's length once it ended, its last track played too, so a tap there plays after all it played (SCENARIOS-PB PB.11j).
 */
internal fun playingPlace(p: Player): Int = when {
    p.mediaItemCount == 0 -> -1
    p.playbackState == Player.STATE_ENDED -> p.mediaItemCount
    else -> p.currentMediaItemIndex
}

/**
 * Puts the player's queue in the rules' order: [order] as places in it, from its length on one of [added]. Those it leaves
 * out are taken out, the rest moved to their places; the playing item stays the one that plays.
 */
internal fun arrange(p: Player, order: List<Int>, added: List<MediaItem>) {
    val len = p.mediaItemCount
    val kept = order.filter { it < len }.toSet()
    // A run at a time, as the new ones at the end: repeat's round comes and goes whole.
    var end = len
    while (end > 0) {
        val start = (end - 1 downTo 0).takeWhile { it !in kept }.lastOrNull() ?: end
        if (start < end) p.removeMediaItems(start, end)
        end = minOf(start, end - 1)
    }
    val now = (0 until len).filter { it in kept }.toMutableList()
    val last = order.takeLastWhile { it >= len }
    order.dropLast(last.size).forEachIndexed { k, from ->
        if (from >= len) {
            p.addMediaItem(k, added[from - len])
            now.add(k, from)
        } else {
            val at = now.indexOf(from)
            if (at != k) {
                p.moveMediaItem(at, k)
                now.add(k, now.removeAt(at))
            }
        }
    }
    if (last.isNotEmpty()) p.addMediaItems(last.map { added[it - len] })
}
