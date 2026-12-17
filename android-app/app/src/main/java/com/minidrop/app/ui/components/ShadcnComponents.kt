package com.minidrop.app.ui.components

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import com.minidrop.app.ui.theme.ShadcnTheme

enum class ShadcnButtonVariant {
    Default,
    Secondary,
    Outline,
    Ghost,
    Destructive
}

enum class ShadcnButtonSize {
    Sm,
    Default,
    Icon
}

@Composable
fun ShadcnButton(
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    variant: ShadcnButtonVariant = ShadcnButtonVariant.Default,
    size: ShadcnButtonSize = ShadcnButtonSize.Default,
    enabled: Boolean = true,
    content: @Composable RowScope.() -> Unit
) {
    val colors = ShadcnTheme.colors
    val containerColor = when (variant) {
        ShadcnButtonVariant.Default -> colors.primary
        ShadcnButtonVariant.Secondary -> colors.secondary
        ShadcnButtonVariant.Outline -> colors.background
        ShadcnButtonVariant.Ghost -> Color.Transparent
        ShadcnButtonVariant.Destructive -> colors.destructive
    }
    val contentColor = when (variant) {
        ShadcnButtonVariant.Default -> colors.primaryForeground
        ShadcnButtonVariant.Secondary -> colors.secondaryForeground
        ShadcnButtonVariant.Outline -> colors.foreground
        ShadcnButtonVariant.Ghost -> colors.foreground
        ShadcnButtonVariant.Destructive -> colors.destructiveForeground
    }
    val border = if (variant == ShadcnButtonVariant.Outline) {
        BorderStroke(1.dp, colors.border)
    } else {
        null
    }
    val shape = RoundedCornerShape(8.dp)
    val minHeight = when (size) {
        ShadcnButtonSize.Sm -> 32.dp
        ShadcnButtonSize.Default -> 40.dp
        ShadcnButtonSize.Icon -> 36.dp
    }
    val padding = when (size) {
        ShadcnButtonSize.Sm -> PaddingValues(horizontal = 12.dp, vertical = 6.dp)
        ShadcnButtonSize.Default -> PaddingValues(horizontal = 16.dp, vertical = 9.dp)
        ShadcnButtonSize.Icon -> PaddingValues(0.dp)
    }

    Surface(
        onClick = onClick,
        enabled = enabled,
        modifier = modifier
            .alpha(if (enabled) 1f else 0.45f)
            .defaultMinSize(minHeight = minHeight),
        shape = shape,
        color = containerColor,
        contentColor = contentColor,
        border = border,
        shadowElevation = 0.dp
    ) {
        Row(
            modifier = Modifier.padding(padding),
            horizontalArrangement = Arrangement.Center,
            verticalAlignment = Alignment.CenterVertically
        ) {
            CompositionLocalProvider(LocalContentColor provides contentColor) {
                content()
            }
        }
    }
}

@Composable
fun ShadcnIconButton(
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    variant: ShadcnButtonVariant = ShadcnButtonVariant.Outline,
    size: Dp = 36.dp,
    enabled: Boolean = true,
    content: @Composable () -> Unit
) {
    val colors = ShadcnTheme.colors
    val containerColor = when (variant) {
        ShadcnButtonVariant.Default -> colors.primary
        ShadcnButtonVariant.Secondary -> colors.secondary
        ShadcnButtonVariant.Outline -> colors.background
        ShadcnButtonVariant.Ghost -> Color.Transparent
        ShadcnButtonVariant.Destructive -> colors.destructive
    }
    val contentColor = when (variant) {
        ShadcnButtonVariant.Default -> colors.primaryForeground
        ShadcnButtonVariant.Secondary -> colors.secondaryForeground
        ShadcnButtonVariant.Outline -> colors.foreground
        ShadcnButtonVariant.Ghost -> colors.foreground
        ShadcnButtonVariant.Destructive -> colors.destructiveForeground
    }
    val border = if (variant == ShadcnButtonVariant.Outline) {
        BorderStroke(1.dp, colors.border)
    } else {
        null
    }
    val shape = RoundedCornerShape(8.dp)

    Surface(
        onClick = onClick,
        enabled = enabled,
        modifier = modifier
            .size(size)
            .alpha(if (enabled) 1f else 0.4f),
        shape = shape,
        color = containerColor,
        contentColor = contentColor,
        border = border,
        shadowElevation = 0.dp
    ) {
        Box(contentAlignment = Alignment.Center) {
            CompositionLocalProvider(LocalContentColor provides contentColor) {
                content()
            }
        }
    }
}

@Composable
fun ShadcnCard(
    modifier: Modifier = Modifier,
    padding: PaddingValues = PaddingValues(16.dp),
    content: @Composable ColumnScope.() -> Unit
) {
    val colors = ShadcnTheme.colors
    Surface(
        modifier = modifier,
        shape = RoundedCornerShape(10.dp),
        color = colors.card,
        contentColor = colors.foreground,
        border = BorderStroke(1.dp, colors.border),
        shadowElevation = 0.dp
    ) {
        Column(
            modifier = Modifier.padding(padding),
            content = content
        )
    }
}

@Composable
fun ShadcnBadge(
    text: String,
    modifier: Modifier = Modifier,
    dotColor: Color? = null,
    containerColor: Color = ShadcnTheme.colors.secondary,
    contentColor: Color = ShadcnTheme.colors.secondaryForeground,
    borderColor: Color? = null
) {
    val shape = RoundedCornerShape(6.dp)
    Row(
        modifier = modifier
            .clip(shape)
            .background(containerColor)
            .then(
                if (borderColor != null) Modifier.border(1.dp, borderColor, shape) else Modifier
            )
            .padding(horizontal = 8.dp, vertical = 3.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(5.dp)
    ) {
        if (dotColor != null) {
            Box(
                modifier = Modifier
                    .size(6.dp)
                    .clip(CircleShape)
                    .background(dotColor)
            )
        }
        Text(
            text = text,
            color = contentColor,
            fontSize = 11.sp,
            fontWeight = FontWeight.Medium,
            lineHeight = 14.sp
        )
    }
}

@Composable
fun ShadcnInput(
    value: String,
    onValueChange: (String) -> Unit,
    modifier: Modifier = Modifier,
    label: String? = null,
    placeholder: String = "",
    singleLine: Boolean = true,
    maxLines: Int = if (singleLine) 1 else 4,
    keyboardOptions: KeyboardOptions = KeyboardOptions.Default,
    keyboardActions: KeyboardActions = KeyboardActions.Default
) {
    val colors = ShadcnTheme.colors
    var focused by remember { mutableStateOf(false) }
    val borderColor = if (focused) colors.ring else colors.input
    val shape = RoundedCornerShape(8.dp)

    Column(modifier = modifier) {
        if (!label.isNullOrBlank()) {
            Text(
                text = label,
                color = colors.foreground,
                fontSize = 13.sp,
                fontWeight = FontWeight.Medium
            )
            Spacer(modifier = Modifier.height(6.dp))
        }
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .defaultMinSize(minHeight = 40.dp)
                .clip(shape)
                .background(colors.background)
                .border(1.dp, borderColor, shape)
                .padding(horizontal = 12.dp, vertical = 9.dp),
            contentAlignment = Alignment.CenterStart
        ) {
            if (value.isEmpty() && placeholder.isNotEmpty()) {
                Text(
                    text = placeholder,
                    color = colors.mutedForeground,
                    fontSize = 14.sp,
                    lineHeight = 20.sp
                )
            }
            BasicTextField(
                value = value,
                onValueChange = onValueChange,
                modifier = Modifier
                    .fillMaxWidth()
                    .onFocusChanged { focused = it.isFocused },
                singleLine = singleLine,
                maxLines = maxLines,
                textStyle = TextStyle(
                    color = colors.foreground,
                    fontSize = 14.sp,
                    lineHeight = 20.sp
                ),
                cursorBrush = SolidColor(colors.foreground),
                keyboardOptions = keyboardOptions,
                keyboardActions = keyboardActions
            )
        }
    }
}

@Composable
fun ShadcnSeparator(
    modifier: Modifier = Modifier
) {
    Box(
        modifier = modifier
            .fillMaxWidth()
            .height(1.dp)
            .background(ShadcnTheme.colors.border)
    )
}

@Composable
fun <T> ShadcnSegmentedControl(
    options: List<Pair<T, String>>,
    selected: T,
    onSelect: (T) -> Unit,
    modifier: Modifier = Modifier
) {
    val colors = ShadcnTheme.colors
    val outerShape = RoundedCornerShape(8.dp)
    val itemShape = RoundedCornerShape(6.dp)

    Row(
        modifier = modifier
            .fillMaxWidth()
            .clip(outerShape)
            .background(colors.muted)
            .border(1.dp, colors.border, outerShape)
            .padding(3.dp),
        horizontalArrangement = Arrangement.spacedBy(3.dp)
    ) {
        options.forEach { (value, label) ->
            val isSelected = value == selected
            Box(
                modifier = Modifier
                    .weight(1f)
                    .height(32.dp)
                    .clip(itemShape)
                    .background(if (isSelected) colors.background else Color.Transparent)
                    .then(
                        if (isSelected) Modifier.border(1.dp, colors.border, itemShape) else Modifier
                    )
                    .clickable(role = Role.Tab) { onSelect(value) },
                contentAlignment = Alignment.Center
            ) {
                Text(
                    text = label,
                    color = if (isSelected) colors.foreground else colors.mutedForeground,
                    fontSize = 13.sp,
                    fontWeight = if (isSelected) FontWeight.SemiBold else FontWeight.Medium
                )
            }
        }
    }
}

@Composable
fun ShadcnDialog(
    onDismissRequest: () -> Unit,
    title: String,
    description: String,
    confirmText: String,
    onConfirm: () -> Unit,
    dismissText: String = "取消",
    confirmVariant: ShadcnButtonVariant = ShadcnButtonVariant.Default
) {
    val colors = ShadcnTheme.colors
    val shape = RoundedCornerShape(12.dp)

    Dialog(
        onDismissRequest = onDismissRequest,
        properties = DialogProperties(usePlatformDefaultWidth = false)
    ) {
        Surface(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 24.dp),
            shape = shape,
            color = colors.popover,
            contentColor = colors.foreground,
            border = BorderStroke(1.dp, colors.border),
            shadowElevation = 0.dp
        ) {
            Column(modifier = Modifier.padding(20.dp)) {
                Text(
                    text = title,
                    color = colors.foreground,
                    fontSize = 16.sp,
                    fontWeight = FontWeight.SemiBold
                )
                Spacer(modifier = Modifier.height(6.dp))
                Text(
                    text = description,
                    color = colors.mutedForeground,
                    fontSize = 13.sp,
                    lineHeight = 19.sp
                )
                Spacer(modifier = Modifier.height(18.dp))
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.End,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    ShadcnButton(
                        onClick = onDismissRequest,
                        variant = ShadcnButtonVariant.Outline,
                        size = ShadcnButtonSize.Sm
                    ) {
                        Text(dismissText, fontSize = 13.sp, fontWeight = FontWeight.Medium)
                    }
                    Spacer(modifier = Modifier.width(8.dp))
                    ShadcnButton(
                        onClick = onConfirm,
                        variant = confirmVariant,
                        size = ShadcnButtonSize.Sm
                    ) {
                        Text(confirmText, fontSize = 13.sp, fontWeight = FontWeight.Medium)
                    }
                }
            }
        }
    }
}
