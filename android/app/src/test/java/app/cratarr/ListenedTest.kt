package app.cratarr

import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** A play counted by the one rule (LH-2), against the rows every build checks (shared/rules.json's `plays`). */
class ListenedTest {
    private val rows = JSONObject(File("../../shared/rules.json").readText()).getJSONObject("plays")

    private fun of(name: String): List<JSONObject> = rows.getJSONArray(name).let { a -> (0 until a.length()).map(a::getJSONObject) }

    private fun JSONObject.lengthMs(): Double? = if (isNull("length_ms")) null else getDouble("length_ms")

    @Test
    fun a_stretch_of_playing_adds_what_the_table_says() {
        for (r in of("heard")) {
            assertEquals(r.getString("what"), r.getDouble("heard_ms"), Listened.kotlinHeard(r.getDouble("from_ms"), r.getDouble("to_ms"), r.getDouble("wall_ms")), 0.0)
        }
    }

    @Test
    fun what_was_listened_counts_as_the_table_says() {
        for (r in of("counts")) assertEquals(r.getString("what"), r.getBoolean("counts"), Listened.kotlinCounts(r.getDouble("listened_ms"), r.lengthMs()))
    }

    @Test
    fun a_track_with_a_seek_and_a_pause_counts_by_what_was_listened() {
        for (r in of("listen")) {
            val listened = Listened()
            val samples: List<JSONArray> = r.getJSONArray("samples").let { a -> (0 until a.length()).map(a::getJSONArray) }
            for (s in samples) listened.playedTo(s.getLong(0), s.getLong(1))
            assertEquals(r.getString("what"), r.getDouble("listened_ms"), listened.ms, 0.0)
            assertEquals(r.getString("what"), r.getBoolean("counts"), listened.counts(r.lengthMs()?.toLong() ?: 0))
        }
    }

    @Test
    fun a_place_gone_to_is_not_listened() {
        val listened = Listened()
        listened.playedTo(0, 0)
        listened.playedTo(30_000, 30_000)
        // Paused for ten minutes, then a seek: no stretch of playing ends there.
        listened.goesOnFrom(150_000, 630_000)
        listened.playedTo(160_000, 640_000)
        assertEquals(40_000.0, listened.ms, 0.0)
    }

    @Test
    fun the_player_counts_by_what_was_listened() {
        val service = File("src/main/java/app/cratarr/PlayerService.kt").readText().replace("\r\n", "\n")
        val keeper = service.substringAfter("private inner class Keeper(", "")
        val moved = keeper.substringAfter("override fun onPositionDiscontinuity(", "").substringBefore("\n        }\n")
        assertTrue("listened up to where a seek left", moved.contains("oldPosition.positionMs"))
        assertTrue("and on from where it went", moved.contains("goesOnFrom(newPosition.positionMs"))
        assertFalse("no rule of its own", service.contains("PLAYED_AT"))
    }
}
