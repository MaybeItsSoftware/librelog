package uk.co.maybeitssoftware.librelog.ui

import androidx.compose.animation.animateColorAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import uk.co.maybeitssoftware.librelog.AppModel

/**
 * The day's rating, 1 to 10 (SPEC.md §8): one tap sets it, tapping the
 * chosen number again clears it. No entry needed.
 */
@Composable
fun DayRating(app: AppModel, date: String, modifier: Modifier = Modifier) {
    val t = tokens
    val m = motion
    val haptics = LocalHapticFeedback.current
    val scope = rememberCoroutineScope()
    var rating by remember(date) { mutableStateOf<Int?>(null) }
    LaunchedEffect(date, app.revision) {
        rating = runCatching { app.run { it.dayRating(null, date) } }.getOrNull()
    }
    val shape = RoundedCornerShape(Radius.control)

    Column(modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Text("Day rating", style = Typeface.small, color = t.muted)
        Row(
            Modifier
                .fillMaxWidth()
                .height(48.dp)
                .clip(shape)
                .border(1.dp, t.hairline, shape)
                .selectableGroup(),
        ) {
            for (n in 1..10) {
                val chosen = rating == n
                val fill by animateColorAsState(if (chosen) t.primary else t.raised, m.quick(), label = "rating")
                Box(
                    Modifier
                        .weight(1f)
                        .height(48.dp)
                        .pressable(role = Role.RadioButton) {
                            val next = if (chosen) null else n
                            rating = next
                            Haptics.tick(haptics)
                            scope.launch { app.write { it.setDayRating(null, date, next) } }
                        }
                        .background(fill)
                        .semantics {
                            selected = chosen
                            contentDescription = "$n out of 10"
                        },
                    contentAlignment = Alignment.Center,
                ) {
                    Text(n.toString(), style = Typeface.mono(13), color = if (chosen) t.onPrimary else t.ink)
                }
            }
        }
    }
}
