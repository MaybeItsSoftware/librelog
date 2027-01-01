package uk.co.maybeitssoftware.librelog

import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Test
import uniffi.librelog_core.CoreException
import uniffi.librelog_core.Store

/** A day's 1–10 rating through the Kotlin bindings (core/src/day_rating.rs). */
class DayRatingTest {
    @Test fun aDayIsRatedAndClearedWithoutAnEntry() {
        val dir = File.createTempFile("rating", null).apply { delete(); mkdirs() }
        Store.open(File(dir, "journal.sqlite").path).use { store ->
            val day = "2026-10-03"
            assertNull(store.dayRating(null, day))
            store.setDayRating(null, day, 8)
            assertEquals(8, store.dayRating(null, day))

            val mark = store.month("2026-10", null).single()
            assertEquals(8, mark.dayRating)
            assertEquals(0u, mark.entryCount)
            assertNull(mark.rating)

            assertThrows(CoreException::class.java) { store.setDayRating(null, day, 11) }
            store.setDayRating(null, day, null)
            assertNull(store.dayRating(null, day))
        }
        dir.deleteRecursively()
    }
}
