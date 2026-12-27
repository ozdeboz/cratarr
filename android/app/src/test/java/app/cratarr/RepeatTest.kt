package app.cratarr

import app.cratarr.rules.QueueLane
import app.cratarr.rules.QueueRound
import app.cratarr.rules.RoundTrack
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/**
 * Repeat in the app's player (MORE-8): what the rule makes of the queue, put on the player's. The unit tests have no rules library (D04),
 * so a round here is written down as the rule gives it, whose cases are the rules crate's; what is wired is read from the source.
 */
class RepeatTest {
    private fun source(name: String) = File("src/main/java/app/cratarr/$name").readText().replace("\r\n", "\n")

    /** A round as the rule gives it: places in the queue, one that waits with a `*`. */
    private fun round(at: Int, vararg order: String) =
        QueueRound(order.map { RoundTrack(it.trimEnd('*').toUInt(), it.endsWith("*")) }, at.toUInt())

    private fun read(round: QueueRound, count: Int, waited: Set<Int> = emptySet()) = turned(round, count) { it in waited }.let { Triple(it.order, it.copies, it.begun) }

    @Test
    fun a_round_ahead_is_copies_after_the_queue() {
        // Two tracks, the second plays: both wait after it.
        assertEquals(Triple(listOf(0, 1, 2, 3), listOf(0, 1), emptyList<Int>()), read(round(1, "0", "1", "0*", "1*"), 2))
        // Made again, the queue's order changed: those that waited are not in it, the copies are new.
        assertEquals(Triple(listOf(0, 1, 4, 5), listOf(1, 0), emptyList<Int>()), read(round(0, "0", "1", "1*", "0*"), 4, setOf(2, 3)))
    }

    @Test
    fun a_round_that_begins_is_the_queues_own_the_one_played_left_out() {
        assertEquals(Triple(listOf(2, 3), emptyList<Int>(), listOf(0, 1)), read(round(0, "2", "3"), 4, setOf(2, 3)))
        // One track goes round too: its own copy waits after it at once.
        assertEquals(Triple(listOf(1, 2), listOf(1), listOf(0)), read(round(0, "1", "1*"), 2, setOf(1)))
    }

    @Test
    fun a_track_of_the_round_ahead_is_a_new_entry_in_its_lane() {
        val track = JSONObject().put("entry", "e1").put("source", "cratarr").put("id", "7").put("n", 4).put("asked_by", "wren")
        val waits = Repeat.waiting(track)
        assertEquals(QueueLane.REPEAT, laneOf(waits))
        assertFalse("its entry is made anew, and nobody asked for it", waits.has("entry") || waits.has("asked_by"))
        assertEquals("its place in the album or playlist stays", 4, waits.getInt("n"))
        assertEquals("the one it copies is as it was", "e1", track.getString("entry"))
    }

    @Test
    fun repeat_one_from_before_is_off() {
        assertEquals(listOf("off", "off", "off", "all"), listOf(null, "one", "off", "all").map(Repeat::named))
    }

    @Test
    fun what_repeat_does_to_the_queue_is_the_rules() {
        val repeat = source("Repeat.kt")
        assertTrue(repeat.contains("repeatRound(queue,") && repeat.contains("repeatPrevious("))
        assertTrue("put on the player as every order of the rules'", repeat.contains("arrange(player, turned.order"))
        assertFalse("no shuffle and no places of its own", repeat.contains(".shuffle") || repeat.contains("sortedMapOf"))
        val events = source("PlayerService.kt").substringAfter("override fun onEvents(", "").substringBefore("\n        }\n")
        val starts = events.substringAfter("Player.EVENT_MEDIA_ITEM_TRANSITION)) {", "").substringBefore("\n            }")
        assertTrue("asked where a track starts and the queue changes", starts.contains("Repeat.round("))
        assertTrue("before Radio and Autoplay, which go by the queue it leaves", starts.indexOf("Repeat.round(") < starts.indexOf("Radio.insert("))
    }

    @Test
    fun media3s_own_repeat_stays_off() {
        for (name in listOf("Repeat.kt", "PlayerService.kt", "PlayerCommands.kt")) assertFalse(name, source(name).contains("player.repeatMode ="))
        val asked = source("PlayerService.kt").substringAfter("override fun setRepeatMode(", "").substringBefore("\n")
        assertTrue("a car's or a controller's is Cratarr's Repeat", asked.contains("Repeat.set("))
    }

    @Test
    fun a_queue_that_comes_as_it_is_keeps_its_round() {
        val commands = source("PlayerCommands.kt")
        for (at in listOf("private fun play(m: JSONObject)", "private fun playFromPage(", "\"upcoming\" ->")) {
            assertTrue(at, commands.substringAfter(at, "").substringBefore("\n    }\n").substringBefore("\"jump\" ->").contains("Repeat.taken()"))
        }
        assertTrue(source("PlayerService.kt").substringAfter("private fun restore(", "").substringBefore("\n    }\n").contains("Repeat.taken()"))
    }
}
