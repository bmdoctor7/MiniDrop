package com.minidrop.app.ui

import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.union
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.minidrop.app.model.Direction
import com.minidrop.app.model.ItemKind
import com.minidrop.app.model.SyncStatus
import com.minidrop.app.model.TransferItem
import com.minidrop.app.ui.components.ShadcnButton
import com.minidrop.app.ui.components.ShadcnButtonSize
import com.minidrop.app.ui.components.ShadcnButtonVariant
import com.minidrop.app.ui.components.ShadcnCard
import com.minidrop.app.ui.components.ShadcnDialog
import com.minidrop.app.ui.components.ShadcnIconButton
import com.minidrop.app.ui.components.ShadcnIcons
import com.minidrop.app.ui.components.ShadcnInput
import com.minidrop.app.ui.components.ShadcnSegmentedControl
import com.minidrop.app.ui.components.ShadcnSeparator
import com.minidrop.app.ui.theme.ShadcnTheme
import com.minidrop.app.ui.theme.ThemeMode
import kotlinx.coroutines.delay
import java.time.OffsetDateTime
import java.time.ZoneId
import java.time.format.DateTimeFormatter

enum class ConnectionState {
    CONNECTED,
    SYNCING,
    OFFLINE,
    IDLE
}

@Composable
fun MiniDropScreen(
    items: List<TransferItem>,
    statusText: String,
    connectionState: ConnectionState,
    isSyncing: Boolean,
    savedHost: String,
    savedPort: Int,
    savedPin: String,
    themeMode: ThemeMode,
    onThemeModeChange: (ThemeMode) -> Unit,
    onSendText: (String) -> Unit,
    onPickFiles: () -> Unit,
    onSyncNow: () -> Unit,
    onSaveEndpoint: (String, Int, String) -> Unit,
    onOpenFile: (TransferItem) -> Unit,
    onShareFile: (TransferItem) -> Unit,
    onDeleteItem: (String) -> Unit,
    onClearHistory: () -> Unit
) {
    val colors = ShadcnTheme.colors
    var showSettings by remember { mutableStateOf(false) }
    var showClearConfirm by remember { mutableStateOf(false) }

    BackHandler(enabled = showSettings) {
        showSettings = false
    }

    Surface(
        modifier = Modifier.fillMaxSize(),
        color = colors.background,
        contentColor = colors.foreground
    ) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .windowInsetsPadding(WindowInsets.statusBars)
                .windowInsetsPadding(WindowInsets.navigationBars.union(WindowInsets.ime))
        ) {
            AnimatedContent(
                targetState = showSettings,
                transitionSpec = {
                    fadeIn(animationSpec = tween(180)) togetherWith fadeOut(animationSpec = tween(140))
                },
                label = "screen_switch"
            ) { inSettings ->
                if (inSettings) {
                    SettingsPage(
                        itemCount = items.size,
                        savedHost = savedHost,
                        savedPort = savedPort,
                        savedPin = savedPin,
                        themeMode = themeMode,
                        onThemeModeChange = onThemeModeChange,
                        onBack = { showSettings = false },
                        onSaveEndpoint = { host, port, pin ->
                            onSaveEndpoint(host, port, pin)
                            showSettings = false
                        },
                        onRequestClear = { showClearConfirm = true }
                    )
                } else {
                    MainTransferPage(
                        items = items,
                        statusText = statusText,
                        connectionState = connectionState,
                        isSyncing = isSyncing,
                        needsPinSetup = savedPin.isBlank(),
                        onSendText = onSendText,
                        onPickFiles = onPickFiles,
                        onSyncNow = onSyncNow,
                        onOpenSettings = { showSettings = true },
                        onOpenFile = onOpenFile,
                        onShareFile = onShareFile,
                        onDeleteItem = onDeleteItem,
                        onRequestClear = { showClearConfirm = true }
                    )
                }
            }
        }
    }

    if (showClearConfirm) {
        ShadcnDialog(
            onDismissRequest = { showClearConfirm = false },
            title = "清空历史记录",
            description = "确定清除全部传输记录？已保存到 Downloads/MiniDrop 的文件不会被删除。",
            confirmText = "确认清空",
            confirmVariant = ShadcnButtonVariant.Destructive,
            onConfirm = {
                onClearHistory()
                showClearConfirm = false
            }
        )
    }
}

@Composable
private fun MainTransferPage(
    items: List<TransferItem>,
    statusText: String,
    connectionState: ConnectionState,
    isSyncing: Boolean,
    needsPinSetup: Boolean,
    onSendText: (String) -> Unit,
    onPickFiles: () -> Unit,
    onSyncNow: () -> Unit,
    onOpenSettings: () -> Unit,
    onOpenFile: (TransferItem) -> Unit,
    onShareFile: (TransferItem) -> Unit,
    onDeleteItem: (String) -> Unit,
    onRequestClear: () -> Unit
) {
    val colors = ShadcnTheme.colors
    var inputText by remember { mutableStateOf("") }
    var copiedItemId by remember { mutableStateOf<String?>(null) }
    val listState = rememberLazyListState()
    val clipboard = LocalClipboardManager.current

    LaunchedEffect(items.size) {
        if (items.isNotEmpty()) {
            listState.animateScrollToItem(items.size - 1)
        }
    }

    LaunchedEffect(copiedItemId) {
        if (copiedItemId != null) {
            delay(1500)
            copiedItemId = null
        }
    }

    val spinTransition = rememberInfiniteTransition(label = "sync_spin")
    val spinDegrees by spinTransition.animateFloat(
        initialValue = 0f,
        targetValue = 360f,
        animationSpec = infiniteRepeatable(
            animation = tween(durationMillis = 900, easing = LinearEasing),
            repeatMode = RepeatMode.Restart
        ),
        label = "sync_rotation"
    )

    val dotColor = when (connectionState) {
        ConnectionState.CONNECTED -> colors.success
        ConnectionState.SYNCING -> colors.warning
        ConnectionState.OFFLINE, ConnectionState.IDLE -> colors.mutedForeground
    }

    Column(modifier = Modifier.fillMaxSize()) {
        // Header
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(colors.background)
                .padding(horizontal = 16.dp, vertical = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween
        ) {
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = "MiniDrop",
                    color = colors.foreground,
                    fontSize = 18.sp,
                    fontWeight = FontWeight.SemiBold,
                    letterSpacing = (-0.4).sp
                )
                Spacer(modifier = Modifier.height(2.dp))
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    Box(
                        modifier = Modifier
                            .size(7.dp)
                            .clip(CircleShape)
                            .background(dotColor)
                    )
                    Text(
                        text = statusText,
                        color = colors.mutedForeground,
                        fontSize = 12.sp,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                }
            }

            Spacer(modifier = Modifier.width(10.dp))

            Row(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                ShadcnIconButton(
                    onClick = onSyncNow,
                    variant = ShadcnButtonVariant.Outline,
                    size = 36.dp,
                    enabled = !isSyncing
                ) {
                    Icon(
                        imageVector = ShadcnIcons.RefreshCw,
                        contentDescription = "立即同步",
                        modifier = Modifier
                            .size(16.dp)
                            .then(if (isSyncing) Modifier.rotate(spinDegrees) else Modifier)
                    )
                }

                ShadcnIconButton(
                    onClick = onRequestClear,
                    variant = ShadcnButtonVariant.Outline,
                    size = 36.dp,
                    enabled = items.isNotEmpty()
                ) {
                    Icon(
                        imageVector = ShadcnIcons.Trash2,
                        contentDescription = "清空记录",
                        modifier = Modifier.size(16.dp)
                    )
                }

                ShadcnIconButton(
                    onClick = onOpenSettings,
                    variant = ShadcnButtonVariant.Outline,
                    size = 36.dp
                ) {
                    Icon(
                        imageVector = ShadcnIcons.Settings,
                        contentDescription = "设置",
                        modifier = Modifier.size(16.dp)
                    )
                }
            }
        }

        ShadcnSeparator()

        // Active transfer progress bar
        if (isSyncing) {
            val percent = remember(statusText) {
                Regex("(\\d+)%").find(statusText)
                    ?.groupValues
                    ?.getOrNull(1)
                    ?.toFloatOrNull()
                    ?.div(100f)
                    ?.coerceIn(0f, 1f)
            }
            if (percent != null) {
                LinearProgressIndicator(
                    progress = { percent },
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(2.dp),
                    color = colors.foreground,
                    trackColor = colors.muted
                )
            } else {
                LinearProgressIndicator(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(2.dp),
                    color = colors.foreground,
                    trackColor = colors.muted
                )
            }
        }

        // Message timeline
        if (items.isEmpty()) {
            Box(
                modifier = Modifier
                    .weight(1f)
                    .fillMaxWidth()
                    .padding(horizontal = 32.dp),
                contentAlignment = Alignment.Center
            ) {
                Column(
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(10.dp)
                ) {
                    Box(
                        modifier = Modifier
                            .size(48.dp)
                            .clip(RoundedCornerShape(12.dp))
                            .background(colors.muted)
                            .border(1.dp, colors.border, RoundedCornerShape(12.dp)),
                        contentAlignment = Alignment.Center
                    ) {
                        Icon(
                            imageVector = ShadcnIcons.Inbox,
                            contentDescription = null,
                            tint = colors.mutedForeground,
                            modifier = Modifier.size(22.dp)
                        )
                    }
                    Text(
                        text = "暂无传输记录",
                        color = colors.foreground,
                        fontSize = 15.sp,
                        fontWeight = FontWeight.SemiBold
                    )
                    Text(
                        text = "电脑不在线也能先发文字或文件，下次连入同一局域网或手机热点时将自动双向同步。",
                        color = colors.mutedForeground,
                        fontSize = 13.sp,
                        lineHeight = 19.sp,
                        textAlign = TextAlign.Center
                    )
                    if (needsPinSetup) {
                        Spacer(modifier = Modifier.height(4.dp))
                        ShadcnButton(
                            onClick = onOpenSettings,
                            variant = ShadcnButtonVariant.Outline,
                            size = ShadcnButtonSize.Sm
                        ) {
                            Text("前往配置 PIN 码", fontSize = 13.sp, fontWeight = FontWeight.Medium)
                        }
                    }
                }
            }
        } else {
            LazyColumn(
                state = listState,
                modifier = Modifier
                    .weight(1f)
                    .fillMaxWidth(),
                contentPadding = PaddingValues(horizontal = 14.dp, vertical = 14.dp),
                verticalArrangement = Arrangement.spacedBy(14.dp)
            ) {
                items(items, key = { it.id }) { item ->
                    TransferBubbleItem(
                        item = item,
                        isCopied = copiedItemId == item.id,
                        onCopyText = { text ->
                            clipboard.setText(AnnotatedString(text))
                            copiedItemId = item.id
                        },
                        onOpenFile = { onOpenFile(item) },
                        onShareFile = { onShareFile(item) },
                        onDelete = { onDeleteItem(item.id) }
                    )
                }
            }
        }

        // Composer
        ShadcnSeparator()
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(colors.background)
                .padding(horizontal = 12.dp, vertical = 10.dp),
            verticalAlignment = Alignment.Bottom,
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            ShadcnIconButton(
                onClick = onPickFiles,
                variant = ShadcnButtonVariant.Outline,
                size = 40.dp
            ) {
                Icon(
                    imageVector = ShadcnIcons.Paperclip,
                    contentDescription = "选择文件",
                    modifier = Modifier.size(17.dp)
                )
            }

            ShadcnInput(
                value = inputText,
                onValueChange = { inputText = it },
                modifier = Modifier.weight(1f),
                placeholder = "输入要传给电脑的文字...",
                singleLine = false,
                maxLines = 4
            )

            ShadcnIconButton(
                onClick = {
                    val txt = inputText.trim()
                    if (txt.isNotEmpty()) {
                        onSendText(txt)
                        inputText = ""
                    }
                },
                variant = ShadcnButtonVariant.Default,
                size = 40.dp,
                enabled = inputText.isNotBlank()
            ) {
                Icon(
                    imageVector = ShadcnIcons.ArrowUp,
                    contentDescription = "发送",
                    modifier = Modifier.size(17.dp)
                )
            }
        }
    }
}

@Composable
private fun TransferBubbleItem(
    item: TransferItem,
    isCopied: Boolean,
    onCopyText: (String) -> Unit,
    onOpenFile: () -> Unit,
    onShareFile: () -> Unit,
    onDelete: () -> Unit
) {
    val colors = ShadcnTheme.colors
    val isOutgoing = item.direction == Direction.OUTGOING
    val bubbleBg = if (isOutgoing) colors.outgoingBubble else colors.incomingBubble
    val bubbleFg = if (isOutgoing) colors.outgoingForeground else colors.incomingForeground
    val bubbleBorder = if (isOutgoing) colors.outgoingBorder else colors.border
    val bubbleShape = RoundedCornerShape(10.dp)
    val timeLabel = remember(item.createdAt) { formatTime(item.createdAt) }
    val canOpenFile = item.kind == ItemKind.FILE && !item.localPath.isNullOrBlank()

    Column(
        modifier = Modifier.fillMaxWidth(),
        horizontalAlignment = if (isOutgoing) Alignment.End else Alignment.Start
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 2.dp, vertical = 3.dp),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Text(
                text = item.senderName,
                color = colors.mutedForeground,
                fontSize = 11.sp,
                fontWeight = FontWeight.Medium
            )
            if (timeLabel.isNotEmpty()) {
                Text(
                    text = timeLabel,
                    color = colors.mutedForeground,
                    fontSize = 11.sp
                )
            }
        }

        if (canOpenFile) {
            Surface(
                onClick = onOpenFile,
                modifier = Modifier.widthIn(max = 304.dp),
                shape = bubbleShape,
                color = bubbleBg,
                contentColor = bubbleFg,
                border = BorderStroke(1.dp, bubbleBorder),
                shadowElevation = 0.dp
            ) {
                FileBubbleContent(
                    item = item,
                    isOutgoing = isOutgoing,
                    canOpenFile = true,
                    bubbleFg = bubbleFg
                )
            }
        } else {
            Surface(
                modifier = Modifier.widthIn(max = 304.dp),
                shape = bubbleShape,
                color = bubbleBg,
                contentColor = bubbleFg,
                border = BorderStroke(1.dp, bubbleBorder),
                shadowElevation = 0.dp
            ) {
                when (item.kind) {
                    ItemKind.TEXT -> {
                        SelectionContainer {
                            Text(
                                text = item.textContent.orEmpty(),
                                color = bubbleFg,
                                fontSize = 14.sp,
                                lineHeight = 20.sp,
                                modifier = Modifier.padding(horizontal = 13.dp, vertical = 10.dp)
                            )
                        }
                    }

                    ItemKind.FILE -> {
                        FileBubbleContent(
                            item = item,
                            isOutgoing = isOutgoing,
                            canOpenFile = false,
                            bubbleFg = bubbleFg
                        )
                    }
                }
            }
        }

        // Metadata / Quick Actions Row
        Row(
            modifier = Modifier.padding(top = 4.dp, start = 2.dp, end = 2.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp)
        ) {
            val isPending = isOutgoing && item.status == SyncStatus.PENDING
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(4.dp)
            ) {
                Icon(
                    imageVector = if (isPending) ShadcnIcons.Clock else ShadcnIcons.Check,
                    contentDescription = null,
                    tint = if (isPending) colors.warning else colors.success,
                    modifier = Modifier.size(12.dp)
                )
                Text(
                    text = when {
                        isPending -> "待电脑同步"
                        isOutgoing -> "已同步"
                        else -> "已接收"
                    },
                    color = if (isPending) colors.warning else colors.mutedForeground,
                    fontSize = 11.sp
                )
            }

            if (item.kind == ItemKind.TEXT && !item.textContent.isNullOrEmpty()) {
                MicroActionButton(
                    text = if (isCopied) "已复制" else "复制",
                    icon = if (isCopied) ShadcnIcons.Check else ShadcnIcons.Copy,
                    tint = if (isCopied) colors.success else colors.mutedForeground,
                    onClick = { onCopyText(item.textContent) }
                )
            }

            if (canOpenFile) {
                MicroActionButton(
                    text = "打开",
                    icon = ShadcnIcons.ExternalLink,
                    tint = colors.mutedForeground,
                    onClick = onOpenFile
                )
                MicroActionButton(
                    text = "分享",
                    icon = ShadcnIcons.Share2,
                    tint = colors.mutedForeground,
                    onClick = onShareFile
                )
            }

            MicroActionButton(
                text = "删除",
                icon = null,
                tint = colors.mutedForeground,
                onClick = onDelete
            )
        }
    }
}

@Composable
private fun FileBubbleContent(
    item: TransferItem,
    isOutgoing: Boolean,
    canOpenFile: Boolean,
    bubbleFg: Color
) {
    val colors = ShadcnTheme.colors
    Row(
        modifier = Modifier.padding(horizontal = 12.dp, vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp)
    ) {
        Box(
            modifier = Modifier
                .size(36.dp)
                .clip(RoundedCornerShape(8.dp))
                .background(
                    if (isOutgoing) Color.White.copy(alpha = 0.10f)
                    else colors.muted
                )
                .border(
                    1.dp,
                    if (isOutgoing) Color.White.copy(alpha = 0.14f)
                    else colors.border,
                    RoundedCornerShape(8.dp)
                ),
            contentAlignment = Alignment.Center
        ) {
            Icon(
                imageVector = ShadcnIcons.FileText,
                contentDescription = null,
                tint = bubbleFg,
                modifier = Modifier.size(17.dp)
            )
        }
        Column(modifier = Modifier.weight(1f, fill = false)) {
            Text(
                text = item.fileName ?: "未命名文件",
                color = bubbleFg,
                fontSize = 14.sp,
                fontWeight = FontWeight.Medium,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis
            )
            Spacer(modifier = Modifier.height(2.dp))
            val sizeText = formatSize(item.fileSize)
            val actionHint = when {
                canOpenFile && !isOutgoing -> " · 点击打开 · Downloads/MiniDrop"
                canOpenFile -> " · 点击打开"
                else -> ""
            }
            Text(
                text = "$sizeText$actionHint",
                color = if (isOutgoing) bubbleFg.copy(alpha = 0.72f) else colors.mutedForeground,
                fontSize = 12.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
        }
        if (canOpenFile) {
            Icon(
                imageVector = ShadcnIcons.ExternalLink,
                contentDescription = "打开文件",
                tint = if (isOutgoing) bubbleFg.copy(alpha = 0.7f) else colors.mutedForeground,
                modifier = Modifier.size(14.dp)
            )
        }
    }
}

@Composable
private fun MicroActionButton(
    text: String,
    icon: androidx.compose.ui.graphics.vector.ImageVector?,
    tint: Color,
    onClick: () -> Unit
) {
    Row(
        modifier = Modifier
            .clip(RoundedCornerShape(4.dp))
            .clickable(onClick = onClick)
            .padding(horizontal = 4.dp, vertical = 2.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(3.dp)
    ) {
        if (icon != null) {
            Icon(
                imageVector = icon,
                contentDescription = null,
                tint = tint,
                modifier = Modifier.size(11.dp)
            )
        }
        Text(
            text = text,
            color = tint,
            fontSize = 11.sp,
            fontWeight = FontWeight.Medium
        )
    }
}

@Composable
private fun SettingsPage(
    itemCount: Int,
    savedHost: String,
    savedPort: Int,
    savedPin: String,
    themeMode: ThemeMode,
    onThemeModeChange: (ThemeMode) -> Unit,
    onBack: () -> Unit,
    onSaveEndpoint: (String, Int, String) -> Unit,
    onRequestClear: () -> Unit
) {
    val colors = ShadcnTheme.colors
    var host by remember(savedHost) { mutableStateOf(savedHost) }
    var port by remember(savedPort) { mutableStateOf(savedPort.toString()) }
    var pin by remember(savedPin) { mutableStateOf(savedPin) }

    Column(modifier = Modifier.fillMaxSize()) {
        // Settings Header
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(colors.background)
                .padding(horizontal = 16.dp, vertical = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp)
        ) {
            ShadcnIconButton(
                onClick = onBack,
                variant = ShadcnButtonVariant.Outline,
                size = 34.dp
            ) {
                Icon(
                    imageVector = ShadcnIcons.ChevronLeft,
                    contentDescription = "返回",
                    modifier = Modifier.size(17.dp)
                )
            }
            Text(
                text = "设置",
                color = colors.foreground,
                fontSize = 17.sp,
                fontWeight = FontWeight.SemiBold,
                letterSpacing = (-0.3).sp
            )
        }

        ShadcnSeparator()

        Column(
            modifier = Modifier
                .weight(1f)
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp)
        ) {
            // Appearance Card
            ShadcnCard(modifier = Modifier.fillMaxWidth()) {
                Text(
                    text = "外观主题",
                    color = colors.foreground,
                    fontSize = 15.sp,
                    fontWeight = FontWeight.SemiBold
                )
                Spacer(modifier = Modifier.height(4.dp))
                Text(
                    text = "支持深浅色切换，保持克制边框与极简阅读体验。",
                    color = colors.mutedForeground,
                    fontSize = 12.sp,
                    lineHeight = 17.sp
                )
                Spacer(modifier = Modifier.height(12.dp))
                ShadcnSegmentedControl(
                    options = listOf(
                        ThemeMode.DARK to "深色",
                        ThemeMode.LIGHT to "浅色",
                        ThemeMode.SYSTEM to "跟随系统"
                    ),
                    selected = themeMode,
                    onSelect = onThemeModeChange
                )
            }

            // Connection Card
            ShadcnCard(modifier = Modifier.fillMaxWidth()) {
                Text(
                    text = "电脑连接",
                    color = colors.foreground,
                    fontSize = 15.sp,
                    fontWeight = FontWeight.SemiBold
                )
                Spacer(modifier = Modifier.height(4.dp))
                Text(
                    text = "同一局域网下会自动发现电脑；若开手机热点时无法广播，可手动填写电脑 IP 与 6 位 PIN。",
                    color = colors.mutedForeground,
                    fontSize = 12.sp,
                    lineHeight = 17.sp
                )
                Spacer(modifier = Modifier.height(14.dp))

                ShadcnInput(
                    value = host,
                    onValueChange = { host = it },
                    label = "电脑 IP（留空则自动发现）",
                    placeholder = "例如 192.168.1.20"
                )
                Spacer(modifier = Modifier.height(12.dp))

                ShadcnInput(
                    value = port,
                    onValueChange = { port = it },
                    label = "端口（默认 7878）",
                    placeholder = "7878",
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number)
                )
                Spacer(modifier = Modifier.height(12.dp))

                ShadcnInput(
                    value = pin,
                    onValueChange = { pin = it },
                    label = "6 位配对 PIN 码",
                    placeholder = "输入电脑端设置页显示的 PIN",
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number)
                )
                Spacer(modifier = Modifier.height(16.dp))

                ShadcnButton(
                    onClick = {
                        val parsedPort = port.trim().toIntOrNull() ?: 7878
                        onSaveEndpoint(host.trim(), parsedPort, pin.trim())
                    },
                    modifier = Modifier.fillMaxWidth(),
                    variant = ShadcnButtonVariant.Default
                ) {
                    Text("保存并立即同步", fontSize = 14.sp, fontWeight = FontWeight.Medium)
                }
            }

            // Data Management Card
            ShadcnCard(modifier = Modifier.fillMaxWidth()) {
                Text(
                    text = "数据与记录",
                    color = colors.foreground,
                    fontSize = 15.sp,
                    fontWeight = FontWeight.SemiBold
                )
                Spacer(modifier = Modifier.height(4.dp))
                Text(
                    text = "当前共有 $itemCount 条传输记录；清空操作不会删除已保存到 Downloads/MiniDrop 的文件。",
                    color = colors.mutedForeground,
                    fontSize = 12.sp,
                    lineHeight = 17.sp
                )
                Spacer(modifier = Modifier.height(14.dp))
                ShadcnButton(
                    onClick = onRequestClear,
                    modifier = Modifier.fillMaxWidth(),
                    variant = ShadcnButtonVariant.Destructive,
                    enabled = itemCount > 0
                ) {
                    Icon(
                        imageVector = ShadcnIcons.Trash2,
                        contentDescription = null,
                        modifier = Modifier.size(15.dp)
                    )
                    Spacer(modifier = Modifier.width(6.dp))
                    Text("清空全部历史记录", fontSize = 14.sp, fontWeight = FontWeight.Medium)
                }
            }
        }
    }
}

private fun formatSize(bytes: Long?): String {
    if (bytes == null) return ""
    return when {
        bytes < 1024 -> "$bytes B"
        bytes < 1048576 -> "%.1f KB".format(bytes / 1024.0)
        bytes < 1073741824 -> "%.2f MB".format(bytes / 1048576.0)
        else -> "%.2f GB".format(bytes / 1073741824.0)
    }
}

private val TIME_FORMATTER: DateTimeFormatter = DateTimeFormatter.ofPattern("HH:mm")

private fun formatTime(iso: String): String {
    return runCatching {
        OffsetDateTime.parse(iso)
            .atZoneSameInstant(ZoneId.systemDefault())
            .format(TIME_FORMATTER)
    }.getOrDefault("")
}
