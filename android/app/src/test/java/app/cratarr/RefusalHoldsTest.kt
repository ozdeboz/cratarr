package app.cratarr

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** A refusal holds the app's requests to an address back when it is about the session (Cratarr's 401: no session, or it ended;
 *  served/access.rs, with its Cookie challenge), and when a proxy in front does not let the device in (a 403 that is not Cratarr's:
 *  asking again would get the phone banned as a prober). Only the first asks for a sign-in: past a proxy's 403 nothing is known of
 *  the session, as Cratarr did not answer. Cratarr's own 403 (an answer in its JSON: for administrators, a key that only reads, a
 *  wrong password, a shared player away) refuses that one request. */
class RefusalHoldsTest {
    @Test
    fun cratarrsRefusedSessionHolds() {
        assertTrue(refusalHolds(401, "application/json"))
        assertTrue("a proxy's sign-in", refusalHolds(401, "text/html"))
    }

    @Test
    fun aProxyNotLettingTheDeviceInHolds() {
        assertTrue(refusalHolds(403, "text/html; charset=utf-8"))
        assertTrue(refusalHolds(403, "text/plain"))
        assertTrue("no body", refusalHolds(403, null))
    }

    @Test
    fun cratarrsOwnRefusalOfOneRequestNeverHolds() {
        assertFalse("for administrators", refusalHolds(403, "application/json"))
        assertFalse(refusalHolds(403, "application/json; charset=utf-8"))
        assertFalse(refusalHolds(403, "Application/JSON"))
    }

    @Test
    fun anAnswerNeverHolds() {
        for (code in listOf(200, 204, 304, 404, 409, 410, 429, 500, 502)) assertFalse("$code", refusalHolds(code, "application/json"))
    }

    @Test
    fun a_sign_in_is_asked_for_where_the_session_is_refused_alone() {
        assertTrue(refusesSession(401))
        for (code in listOf(403, 200, 404, 502)) assertFalse("$code", refusesSession(code))
        val asked = File("src/main/java/app/cratarr/Net.kt").readText().replace("\r\n", "\n").substringAfter("private fun noteRefusal(", "").substringBefore("\n    }\n")
        assertTrue(asked.contains("if (refusesSession(code)) askSignIn(context, origin)"))
    }
}
