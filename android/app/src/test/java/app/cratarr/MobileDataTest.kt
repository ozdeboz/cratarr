package app.cratarr

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** Sync's Mobile data in the app: All, downloads too; Not downloads, which wait for Wi-Fi; None, where only what is on the device plays. */
class MobileDataTest {
    private fun source(name: String) = File("src/main/java/app/cratarr/$name").readText().replace("\r\n", "\n")

    private fun part(name: String, from: String, to: String) = source(name).substringAfter(from, "").substringBefore(to)

    @Test
    fun a_choice_is_kept_as_the_page_names_it() {
        val said = listOf("all", "none", "notDownloads", "", null, "wifi")
        assertEquals(listOf("all", "none", "notDownloads", "notDownloads", "notDownloads", "notDownloads"), said.map(MobileData::named))
    }

    @Test
    fun downloads_go_over_mobile_data_with_all_alone() {
        assertEquals(listOf(true, false, false), listOf("all", "notDownloads", "none").map(MobileData::downloads))
    }

    @Test
    fun cratarr_is_out_of_reach_on_mobile_data_with_none_alone() {
        assertTrue(MobileData.off("none", metered = true))
        assertFalse("on Wi-Fi it is there", MobileData.off("none", metered = false))
        assertFalse(MobileData.off("all", metered = true) || MobileData.off("notDownloads", metered = true))
    }

    @Test
    fun the_choice_goes_between_the_page_and_the_app_by_one_name() {
        val app = source("MainActivity.kt")
        assertTrue("the page's choice kept", app.contains("prefs.mobileData = message.optString(\"mobileData\")"))
        assertTrue("and said back", app.contains(".put(\"mobileData\", prefs.mobileData)"))
        assertFalse("no name of the app's own", app.contains("\"downloadOverMobile\""))
        assertTrue("the page told Cratarr is out of reach", part("NetState.kt", "private fun message(", "\n    }\n").contains("\"mobileOff\""))
    }

    @Test
    fun with_none_nothing_is_asked_of_cratarr_on_mobile_data() {
        assertTrue("its questions", part("Net.kt", "fun open(", "openConnection()").contains("mobileOff(context)"))
        assertTrue("its music and covers", part("Downloads.kt", "fun http(", "\n    }\n").contains("Net.mobileOff(app)"))
        assertTrue("the copy of the library", part("DeviceIndex.kt", "private fun networkNow(", "Net.metered(app)").contains("Net.mobileOff(app)"))
        assertTrue("and Play On's connection made again", source("PlayerService.kt").contains("Prefs.MOBILE_DATA -> link?.reconnect("))
    }
}
