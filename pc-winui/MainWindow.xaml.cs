using System.Runtime.InteropServices.WindowsRuntime;
using MiniDrop.UI.Models;
using MiniDrop.UI.Services;
using Microsoft.UI;
using Microsoft.UI.Composition.SystemBackdrops;
using Microsoft.UI.Input;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using Windows.ApplicationModel.DataTransfer;
using Windows.Graphics;
using Windows.Storage;
using Windows.Storage.Pickers;
using Windows.System;
using Windows.UI;
using Windows.UI.Core;
using WinRT.Interop;

namespace MiniDrop.UI;

public sealed partial class MainWindow : Window
{
    private readonly DaemonClient _client;
    private readonly CancellationTokenSource _cts = new();

    private DeviceInfoDto? _currentInfo;
    private List<SyncItemDto> _currentItems = new();
    private string _timelineFingerprint = string.Empty;
    private string _cachedQrUrl = string.Empty;
    private bool _isConnected;
    private bool _updatingAutoStartToggle;

    public MainWindow(int port)
    {
        InitializeComponent();

        SystemBackdrop = new MicaBackdrop { Kind = MicaKind.Base };
        ExtendsContentIntoTitleBar = true;
        SetTitleBar(AppTitleBar);
        AppWindow.Resize(new SizeInt32(560, 740));

        var icoPath = Path.Combine(AppContext.BaseDirectory, "Assets", "app.ico");
        if (File.Exists(icoPath))
        {
            AppWindow.SetIcon(icoPath);
        }
        var pngPath = Path.Combine(AppContext.BaseDirectory, "Assets", "app_icon.png");
        if (File.Exists(pngPath))
        {
            TitleBarIconImage.Source = new BitmapImage(new Uri(pngPath));
        }

        _client = new DaemonClient(port);
        Closed += (_, _) =>
        {
            _cts.Cancel();
            _client.Dispose();
        };

        _client.StartEventLoop(RefreshSnapshotAsync, OnConnectionChanged, _cts.Token);
    }

    private void OnConnectionChanged(bool connected)
    {
        DispatcherQueue.TryEnqueue(() =>
        {
            _isConnected = connected;
            UpdateHeaderState();
        });
    }

    private async Task RefreshSnapshotAsync()
    {
        var info = await _client.GetInfoAsync(_cts.Token);
        var items = await _client.GetItemsAsync(_cts.Token);

        DispatcherQueue.TryEnqueue(() =>
        {
            _isConnected = true;
            _currentInfo = info;
            _currentItems = items;
            UpdateHeaderState();
            UpdateSettingsView();
            RenderTimelineIfChanged();
        });
    }

    private void UpdateHeaderState()
    {
        DeviceNameText.Text = _currentInfo?.DeviceName ?? "Windows-PC";

        if (!_isConnected)
        {
            PhoneStatusDot.Fill = new SolidColorBrush(Color.FromArgb(255, 245, 158, 11));
            PhoneStatusText.Text = "本地服务未连接";
            return;
        }

        var peerName = _currentInfo?.Peers
            .Select(p => p.DeviceName.Trim())
            .FirstOrDefault(n => !string.IsNullOrEmpty(n) && n != "手机");

        var phoneOnline = _currentInfo is not null &&
            (_currentInfo.PhoneConnected || _currentInfo.Peers.Count > 0);

        if (phoneOnline)
        {
            PhoneStatusDot.Fill = new SolidColorBrush(Color.FromArgb(255, 16, 185, 129));
            PhoneStatusText.Text = string.IsNullOrEmpty(peerName)
                ? "手机已连接"
                : $"手机已连接 · {peerName}";
        }
        else
        {
            PhoneStatusDot.Fill = new SolidColorBrush(Color.FromArgb(255, 148, 163, 184));
            PhoneStatusText.Text = "手机未连接";
        }
    }

    private void UpdateSettingsView()
    {
        if (_currentInfo is null) return;

        var pin = _currentInfo.PairPin ?? "------";
        SettingsPinText.Text = $"PIN: {pin}";
        SettingsReceivedDirText.Text = _currentInfo.ReceivedDir ?? "未设置";
        HistorySummaryText.Text = $"当前共 {_currentItems.Count} 条传输记录（清空记录不会删除已保存到接收目录的文件）";
        ClearHistoryButton.IsEnabled = _currentItems.Count > 0;

        _updatingAutoStartToggle = true;
        try
        {
            AutoStartToggle.IsOn = _currentInfo.AutoStart;
        }
        finally
        {
            _updatingAutoStartToggle = false;
        }

        var ips = _currentInfo.LanIps.Count > 0 ? _currentInfo.LanIps : new List<string> { "127.0.0.1" };
        var existing = LanIpComboBox.Items.OfType<string>().ToList();
        if (!existing.SequenceEqual(ips))
        {
            var prev = LanIpComboBox.SelectedItem as string;
            LanIpComboBox.ItemsSource = ips;
            LanIpComboBox.SelectedItem = prev is not null && ips.Contains(prev) ? prev : ips[0];
        }
        else if (LanIpComboBox.SelectedItem is null && ips.Count > 0)
        {
            LanIpComboBox.SelectedIndex = 0;
        }

        _ = RefreshQrAsync();
    }

    private async Task RefreshQrAsync()
    {
        if (_currentInfo is null) return;
        var ip = LanIpComboBox.SelectedItem as string ?? _currentInfo.LanIps.FirstOrDefault() ?? "127.0.0.1";
        var pin = _currentInfo.PairPin ?? "";
        var url = $"http://{ip}:{_currentInfo.HttpPort}/?token={pin}";
        PhoneUrlText.Text = url;

        if (url == _cachedQrUrl) return;
        _cachedQrUrl = url;

        try
        {
            var bytes = await _client.GetQrSvgBytesAsync(ip, _cts.Token);
            var svg = new SvgImageSource();
            using var ms = new MemoryStream(bytes);
            using var ras = ms.AsRandomAccessStream();
            await svg.SetSourceAsync(ras);
            QrCodeImage.Source = svg;
        }
        catch
        {
            // Ignore transient SVG load failures
        }
    }

    private void RenderTimelineIfChanged()
    {
        var fp = string.Join("|", _currentItems.Select(i => $"{i.Id}:{i.Status}:{i.TextContent?.Length ?? 0}:{i.FileName}"));
        if (fp == _timelineFingerprint) return;

        var prevCount = _timelineFingerprint.Length == 0 ? 0 : _timelineFingerprint.Split('|').Length;
        _timelineFingerprint = fp;

        TimelinePanel.Children.Clear();
        EmptyStateText.Visibility = _currentItems.Count == 0 ? Visibility.Visible : Visibility.Collapsed;

        foreach (var item in _currentItems)
        {
            TimelinePanel.Children.Add(BuildItemElement(item));
        }

        if (_currentItems.Count >= prevCount)
        {
            TimelineScroll.UpdateLayout();
            TimelineScroll.ChangeView(null, TimelineScroll.ScrollableHeight, null, disableAnimation: false);
        }
    }

    private UIElement BuildItemElement(SyncItemDto item)
    {
        bool isOutgoing = string.Equals(item.Direction, "outgoing", StringComparison.OrdinalIgnoreCase);

        var wrapper = new StackPanel
        {
            HorizontalAlignment = isOutgoing ? HorizontalAlignment.Right : HorizontalAlignment.Left,
            MaxWidth = 410,
            Spacing = 4
        };

        var senderLabel = new TextBlock
        {
            Text = $"{item.SenderName} · {FormatTime(item.CreatedAt)}",
            FontSize = 11,
            Foreground = (Brush)Application.Current.Resources["TextFillColorSecondaryBrush"],
            HorizontalAlignment = isOutgoing ? HorizontalAlignment.Right : HorizontalAlignment.Left
        };
        wrapper.Children.Add(senderLabel);

        var bubble = new Border
        {
            CornerRadius = new CornerRadius(10),
            Padding = new Thickness(12, 9, 12, 9),
            BorderThickness = new Thickness(1),
            Background = isOutgoing
                ? new SolidColorBrush(Color.FromArgb(46, 16, 185, 129))
                : (Brush)Application.Current.Resources["CardBackgroundFillColorDefaultBrush"],
            BorderBrush = isOutgoing
                ? new SolidColorBrush(Color.FromArgb(140, 16, 185, 129))
                : (Brush)Application.Current.Resources["CardStrokeColorDefaultBrush"]
        };

        if (string.Equals(item.Kind, "text", StringComparison.OrdinalIgnoreCase))
        {
            bubble.Child = new TextBlock
            {
                Text = item.TextContent ?? string.Empty,
                FontSize = 14,
                TextWrapping = TextWrapping.Wrap,
                IsTextSelectionEnabled = true
            };
        }
        else
        {
            var fileStack = new StackPanel { Spacing = 6 };
            fileStack.Children.Add(new TextBlock
            {
                Text = item.FileName ?? "文件",
                FontSize = 13.5,
                FontWeight = Microsoft.UI.Text.FontWeights.SemiBold,
                TextWrapping = TextWrapping.Wrap
            });
            fileStack.Children.Add(new TextBlock
            {
                Text = FormatSize(item.FileSize),
                FontSize = 12,
                Foreground = (Brush)Application.Current.Resources["TextFillColorSecondaryBrush"]
            });

            var fileActions = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6 };
            var openBtn = new Button { Content = "打开", Padding = new Thickness(10, 4, 10, 4) };
            openBtn.Click += async (_, _) => await _client.OpenFileAsync(item.Id, openDirectly: true);
            var folderBtn = new Button { Content = "所在文件夹", Padding = new Thickness(10, 4, 10, 4) };
            folderBtn.Click += async (_, _) => await _client.OpenFileAsync(item.Id, openDirectly: false);

            fileActions.Children.Add(openBtn);
            fileActions.Children.Add(folderBtn);
            fileStack.Children.Add(fileActions);
            bubble.Child = fileStack;
        }

        wrapper.Children.Add(bubble);

        var footer = new StackPanel
        {
            Orientation = Orientation.Horizontal,
            Spacing = 10,
            HorizontalAlignment = isOutgoing ? HorizontalAlignment.Right : HorizontalAlignment.Left
        };

        var (statusStr, statusColor) = (isOutgoing, string.Equals(item.Status, "pending", StringComparison.OrdinalIgnoreCase)) switch
        {
            (true, true) => ("⏳ 待手机同步", Color.FromArgb(255, 245, 158, 11)),
            (true, false) => ("✓ 已同步", Color.FromArgb(255, 16, 185, 129)),
            (false, _) => ("✓ 已接收", Color.FromArgb(255, 16, 185, 129))
        };

        footer.Children.Add(new TextBlock
        {
            Text = statusStr,
            FontSize = 11.5,
            Foreground = new SolidColorBrush(statusColor),
            VerticalAlignment = VerticalAlignment.Center
        });

        if (string.Equals(item.Kind, "text", StringComparison.OrdinalIgnoreCase))
        {
            var copyLink = new HyperlinkButton
            {
                Content = "复制",
                Padding = new Thickness(2, 0, 2, 0),
                FontSize = 11.5
            };
            copyLink.Click += (_, _) => CopyToClipboard(item.TextContent ?? string.Empty);
            footer.Children.Add(copyLink);
        }

        var delLink = new HyperlinkButton
        {
            Content = "删除",
            Padding = new Thickness(2, 0, 2, 0),
            FontSize = 11.5
        };
        delLink.Click += async (_, _) =>
        {
            await _client.DeleteItemAsync(item.Id);
            await RefreshSnapshotAsync();
        };
        footer.Children.Add(delLink);

        wrapper.Children.Add(footer);
        return wrapper;
    }

    private void ShowBanner(string? msg)
    {
        if (string.IsNullOrWhiteSpace(msg))
        {
            BannerText.Visibility = Visibility.Collapsed;
            BannerText.Text = string.Empty;
        }
        else
        {
            BannerText.Text = msg;
            BannerText.Visibility = Visibility.Visible;
        }
    }

    private async Task SendTextAsync()
    {
        var txt = MessageTextBox.Text.Trim();
        if (string.IsNullOrEmpty(txt)) return;
        MessageTextBox.Text = string.Empty;

        try
        {
            bool ok = await _client.SendTextAsync(txt);
            ShowBanner(ok ? null : "发送失败：后台服务拒绝请求");
            if (ok) await RefreshSnapshotAsync();
        }
        catch
        {
            ShowBanner("发送失败：后台服务未连接");
        }
    }

    private async Task SendPathsAsync(List<string> paths)
    {
        if (paths.Count == 0) return;
        ShowBanner($"正在加入离线发送队列 ({paths.Count} 个文件)...");
        try
        {
            bool ok = await _client.SendPathsAsync(paths);
            ShowBanner(ok ? null : "文件入队失败，请确认文件可读");
            if (ok) await RefreshSnapshotAsync();
        }
        catch
        {
            ShowBanner("文件入队失败：后台服务未连接");
        }
    }

    private async void RefreshConnection_Click(object sender, RoutedEventArgs e)
    {
        RefreshConnectionButton.IsEnabled = false;
        PhoneStatusDot.Fill = new SolidColorBrush(Color.FromArgb(255, 245, 158, 11));
        PhoneStatusText.Text = "正在检测连接...";
        try
        {
            await _client.RefreshConnectionAsync(_cts.Token);
            await RefreshSnapshotAsync();
        }
        catch
        {
            OnConnectionChanged(false);
        }
        finally
        {
            RefreshConnectionButton.IsEnabled = true;
        }
    }

    private void OpenSettings_Click(object sender, RoutedEventArgs e)
    {
        ChatPageGrid.Visibility = Visibility.Collapsed;
        SettingsPageGrid.Visibility = Visibility.Visible;
        UpdateSettingsView();
    }

    private void BackToChat_Click(object sender, RoutedEventArgs e)
    {
        SettingsPageGrid.Visibility = Visibility.Collapsed;
        ChatPageGrid.Visibility = Visibility.Visible;
    }

    private async void SendText_Click(object sender, RoutedEventArgs e) => await SendTextAsync();

    private void MessageTextBox_PreviewKeyDown(object sender, KeyRoutedEventArgs e)
    {
        if (e.Key == VirtualKey.Enter)
        {
            var shift = InputKeyboardSource
                .GetKeyStateForCurrentThread(VirtualKey.Shift)
                .HasFlag(CoreVirtualKeyStates.Down);
            if (!shift)
            {
                e.Handled = true;
                _ = SendTextAsync();
            }
        }
    }

    private async void PickFiles_Click(object sender, RoutedEventArgs e)
    {
        var picker = new FileOpenPicker();
        picker.FileTypeFilter.Add("*");
        InitializeWithWindow.Initialize(picker, WindowNative.GetWindowHandle(this));

        var files = await picker.PickMultipleFilesAsync();
        if (files is not null && files.Count > 0)
        {
            var paths = files.Select(f => f.Path).Where(p => !string.IsNullOrEmpty(p)).ToList();
            await SendPathsAsync(paths);
        }
    }

    private void RootGrid_DragOver(object sender, DragEventArgs e)
    {
        if (e.DataView.Contains(StandardDataFormats.StorageItems))
        {
            e.AcceptedOperation = DataPackageOperation.Copy;
            DropOverlay.Visibility = Visibility.Visible;
        }
    }

    private void RootGrid_DragLeave(object sender, DragEventArgs e)
    {
        DropOverlay.Visibility = Visibility.Collapsed;
    }

    private async void RootGrid_Drop(object sender, DragEventArgs e)
    {
        DropOverlay.Visibility = Visibility.Collapsed;
        if (!e.DataView.Contains(StandardDataFormats.StorageItems)) return;

        var items = await e.DataView.GetStorageItemsAsync();
        var paths = items.OfType<StorageFile>()
            .Select(f => f.Path)
            .Where(p => !string.IsNullOrEmpty(p))
            .ToList();
        await SendPathsAsync(paths);
    }

    private void LanIpComboBox_SelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        _ = RefreshQrAsync();
    }

    private void CopyPin_Click(object sender, RoutedEventArgs e)
    {
        if (!string.IsNullOrEmpty(_currentInfo?.PairPin))
        {
            CopyToClipboard(_currentInfo.PairPin);
        }
    }

    private void CopyIp_Click(object sender, RoutedEventArgs e)
    {
        if (LanIpComboBox.SelectedItem is string ip)
        {
            CopyToClipboard(ip);
        }
    }

    private void CopyUrl_Click(object sender, RoutedEventArgs e)
    {
        if (!string.IsNullOrEmpty(PhoneUrlText.Text))
        {
            CopyToClipboard(PhoneUrlText.Text);
        }
    }

    private async void OpenFolder_Click(object sender, RoutedEventArgs e)
    {
        await _client.OpenFolderAsync();
    }

    private async void ChangeFolder_Click(object sender, RoutedEventArgs e)
    {
        var picker = new FolderPicker();
        picker.FileTypeFilter.Add("*");
        InitializeWithWindow.Initialize(picker, WindowNative.GetWindowHandle(this));

        var folder = await picker.PickSingleFolderAsync();
        if (folder is not null && !string.IsNullOrEmpty(folder.Path))
        {
            await _client.SetReceivedDirAsync(folder.Path);
            await RefreshSnapshotAsync();
        }
    }

    private async void ClearHistory_Click(object sender, RoutedEventArgs e)
    {
        var dialog = new ContentDialog
        {
            Title = "清除历史记录",
            Content = "确定清除全部传输历史记录？（已保存到接收目录的文件不会被删除）",
            PrimaryButtonText = "确认清空",
            CloseButtonText = "取消",
            DefaultButton = ContentDialogButton.Close,
            XamlRoot = Content.XamlRoot
        };

        var result = await dialog.ShowAsync();
        if (result == ContentDialogResult.Primary)
        {
            await _client.ClearHistoryAsync();
            await RefreshSnapshotAsync();
        }
    }

    private async void AutoStartToggle_Toggled(object sender, RoutedEventArgs e)
    {
        if (_updatingAutoStartToggle) return;
        bool desired = AutoStartToggle.IsOn;
        bool ok = await _client.SetAutoStartAsync(desired);
        if (!ok)
        {
            _updatingAutoStartToggle = true;
            AutoStartToggle.IsOn = !desired;
            _updatingAutoStartToggle = false;
        }
        await RefreshSnapshotAsync();
    }

    private static void CopyToClipboard(string text)
    {
        var pkg = new DataPackage();
        pkg.SetText(text);
        Clipboard.SetContent(pkg);
    }

    private static string FormatSize(long? bytes)
    {
        if (bytes is null) return string.Empty;
        double b = bytes.Value;
        return b switch
        {
            < 1024 => $"{b:0} B",
            < 1_048_576 => $"{b / 1024.0:0.0} KB",
            < 1_073_741_824 => $"{b / 1_048_576.0:0.00} MB",
            _ => $"{b / 1_073_741_824.0:0.00} GB"
        };
    }

    private static string FormatTime(string iso)
    {
        return DateTimeOffset.TryParse(iso, out var dto)
            ? dto.LocalDateTime.ToString("HH:mm:ss")
            : iso;
    }
}
