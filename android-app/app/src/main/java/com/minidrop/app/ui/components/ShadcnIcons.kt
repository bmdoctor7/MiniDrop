package com.minidrop.app.ui.components

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.addPathNodes
import androidx.compose.ui.unit.dp

object ShadcnIcons {
    private var _arrowUp: ImageVector? = null
    private var _paperclip: ImageVector? = null
    private var _refreshCw: ImageVector? = null
    private var _settings: ImageVector? = null
    private var _trash2: ImageVector? = null
    private var _copy: ImageVector? = null
    private var _check: ImageVector? = null
    private var _clock: ImageVector? = null
    private var _fileText: ImageVector? = null
    private var _chevronLeft: ImageVector? = null
    private var _inbox: ImageVector? = null
    private var _monitor: ImageVector? = null
    private var _sun: ImageVector? = null
    private var _moon: ImageVector? = null
    private var _smartphone: ImageVector? = null
    private var _externalLink: ImageVector? = null
    private var _share2: ImageVector? = null

    val ArrowUp: ImageVector
        get() = _arrowUp ?: strokeIcon(
            "ArrowUp",
            "M12 19V5",
            "M5 12l7-7 7 7"
        ).also { _arrowUp = it }

    val Paperclip: ImageVector
        get() = _paperclip ?: strokeIcon(
            "Paperclip",
            "M21.44 11.05l-9.19 9.19a6 6 0 0 1-8.49-8.49l8.57-8.57A4 4 0 1 1 18 8.84l-8.59 8.57a2 2 0 0 1-2.83-2.83l8.49-8.48"
        ).also { _paperclip = it }

    val RefreshCw: ImageVector
        get() = _refreshCw ?: strokeIcon(
            "RefreshCw",
            "M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8",
            "M21 3v5h-5",
            "M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16",
            "M8 16H3v5"
        ).also { _refreshCw = it }

    val Settings: ImageVector
        get() = _settings ?: strokeIcon(
            "Settings",
            "M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z",
            "M15 12a3 3 0 1 1-6 0 3 3 0 0 1 6 0z"
        ).also { _settings = it }

    val Trash2: ImageVector
        get() = _trash2 ?: strokeIcon(
            "Trash2",
            "M3 6h18",
            "M19 6v14c0 1-1 2-2 2H7c-1 0-2-1-2-2V6",
            "M8 6V4c0-1 1-2 2-2h4c1 0 2 1 2 2v2",
            "M10 11v6",
            "M14 11v6"
        ).also { _trash2 = it }

    val Copy: ImageVector
        get() = _copy ?: strokeIcon(
            "Copy",
            "M10 8h10a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H10a2 2 0 0 1-2-2V10a2 2 0 0 1 2-2z",
            "M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2"
        ).also { _copy = it }

    val Check: ImageVector
        get() = _check ?: strokeIcon(
            "Check",
            "M20 6L9 17l-5-5"
        ).also { _check = it }

    val Clock: ImageVector
        get() = _clock ?: strokeIcon(
            "Clock",
            "M12 22a10 10 0 1 0 0-20 10 10 0 0 0 0 20z",
            "M12 6v6l4 2"
        ).also { _clock = it }

    val FileText: ImageVector
        get() = _fileText ?: strokeIcon(
            "FileText",
            "M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7z",
            "M14 2v4a2 2 0 0 0 2 2h4",
            "M10 9H8",
            "M16 13H8",
            "M16 17H8"
        ).also { _fileText = it }

    val ChevronLeft: ImageVector
        get() = _chevronLeft ?: strokeIcon(
            "ChevronLeft",
            "M15 18l-6-6 6-6"
        ).also { _chevronLeft = it }

    val Inbox: ImageVector
        get() = _inbox ?: strokeIcon(
            "Inbox",
            "M22 12h-6l-2 3h-4l-2-3H2",
            "M5.45 5.11L2 12v6a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-6l-3.45-6.89A2 2 0 0 0 16.76 4H7.24a2 2 0 0 0-1.79 1.11z"
        ).also { _inbox = it }

    val Monitor: ImageVector
        get() = _monitor ?: strokeIcon(
            "Monitor",
            "M4 3h16a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z",
            "M8 21h8",
            "M12 17v4"
        ).also { _monitor = it }

    val Sun: ImageVector
        get() = _sun ?: strokeIcon(
            "Sun",
            "M12 16a4 4 0 1 0 0-8 4 4 0 0 0 0 8z",
            "M12 2v2",
            "M12 20v2",
            "M4.93 4.93l1.41 1.41",
            "M17.66 17.66l1.41 1.41",
            "M2 12h2",
            "M20 12h2",
            "M6.34 17.66l-1.41 1.41",
            "M19.07 4.93l-1.41 1.41"
        ).also { _sun = it }

    val Moon: ImageVector
        get() = _moon ?: strokeIcon(
            "Moon",
            "M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9z"
        ).also { _moon = it }

    val Smartphone: ImageVector
        get() = _smartphone ?: strokeIcon(
            "Smartphone",
            "M7 2h10a2 2 0 0 1 2 2v16a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2z",
            "M12 18h.01"
        ).also { _smartphone = it }

    val ExternalLink: ImageVector
        get() = _externalLink ?: strokeIcon(
            "ExternalLink",
            "M15 3h6v6",
            "M10 14L21 3",
            "M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"
        ).also { _externalLink = it }

    val Share2: ImageVector
        get() = _share2 ?: strokeIcon(
            "Share2",
            "M18 8a3 3 0 1 0 0-6 3 3 0 0 0 0 6z",
            "M6 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6z",
            "M18 22a3 3 0 1 0 0-6 3 3 0 0 0 0 6z",
            "M8.59 13.51l6.83 3.98",
            "M15.41 6.51l-6.82 3.98"
        ).also { _share2 = it }

    private fun strokeIcon(name: String, vararg paths: String): ImageVector {
        val builder = ImageVector.Builder(
            name = name,
            defaultWidth = 24.dp,
            defaultHeight = 24.dp,
            viewportWidth = 24f,
            viewportHeight = 24f
        )
        for (p in paths) {
            builder.addPath(
                pathData = addPathNodes(p),
                fill = null,
                stroke = SolidColor(Color.Black),
                strokeLineWidth = 1.8f,
                strokeLineCap = StrokeCap.Round,
                strokeLineJoin = StrokeJoin.Round
            )
        }
        return builder.build()
    }
}
