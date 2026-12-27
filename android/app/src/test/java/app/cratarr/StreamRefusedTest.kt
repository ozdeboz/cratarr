package app.cratarr

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** A track's file refused. The session (Cratarr's 401): the player waits for the sign-in. The device, by a proxy (a 403 that is not
 *  Cratarr's): Cratarr did not answer, so the player holds as where it is out of reach, and asks no more until it does. Cratarr's own
 *  403 (in its JSON) refuses that one track: the player goes on past it, as past any track that cannot be had. */
class StreamRefusedTest {
    private fun headers(vararg h: Pair<String, String>) = h.associate { (k, v) -> k to listOf(v) }

    @Test
    fun a_proxy_that_turns_the_device_away_is_cratarr_not_answering() {
        assertTrue("a proxy's 403", turnedAway(403, headers("Content-Type" to "text/html")))
        assertTrue("a proxy's bare 403", turnedAway(403, headers()))
        assertFalse("the session's refusal is Cratarr's answer", turnedAway(401, headers("Content-Type" to "application/json", "WWW-Authenticate" to "Cookie realm=\"Cratarr\"")))
    }

    @Test
    fun cratarr_refusing_one_track_refuses_that_track_only() {
        assertFalse(turnedAway(403, headers("Content-Type" to "application/json")))
        assertFalse("its header's name as it came", turnedAway(403, headers("content-type" to "application/json; charset=utf-8")))
    }

    @Test
    fun anything_else_turns_no_one_away() {
        for (code in listOf(404, 410, 416, 500, 502)) assertFalse("$code", turnedAway(code, headers("Content-Type" to "text/html")))
    }

    @Test
    fun turned_away_the_player_holds_and_knocks_no_more() {
        val failed = File("src/main/java/app/cratarr/PlayerService.kt").readText().replace("\r\n", "\n")
            .substringAfter("override fun onPlayerError(", "").substringBefore("\n        }\n")
        assertTrue(failed.contains("Patience.turnedAway(cause) || Patience.outOfReach(cause) -> \"hold\""))
        assertTrue("each knock lengthens a ban", failed.contains("holding.begin(asks = !Patience.turnedAway(cause))"))
    }
}
