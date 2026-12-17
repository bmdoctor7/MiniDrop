using System.Net.Http.Json;
using MiniDrop.UI.Models;

namespace MiniDrop.UI.Services;

public sealed class DaemonClient : IDisposable
{
    private readonly HttpClient _http;
    private readonly HttpClient _sseHttp;
    public string BaseUrl { get; }

    public DaemonClient(int port)
    {
        BaseUrl = $"http://127.0.0.1:{port}";
        var handler = new HttpClientHandler { UseProxy = false };
        _http = new HttpClient(handler) { Timeout = TimeSpan.FromSeconds(15) };

        var sseHandler = new HttpClientHandler { UseProxy = false };
        _sseHttp = new HttpClient(sseHandler) { Timeout = Timeout.InfiniteTimeSpan };
    }

    public async Task<DeviceInfoDto?> GetInfoAsync(CancellationToken ct = default)
    {
        return await _http.GetFromJsonAsync<DeviceInfoDto>($"{BaseUrl}/api/v1/info", ct);
    }

    public async Task<List<SyncItemDto>> GetItemsAsync(CancellationToken ct = default)
    {
        return await _http.GetFromJsonAsync<List<SyncItemDto>>($"{BaseUrl}/api/v1/items", ct) ?? new();
    }

    public async Task<byte[]> GetQrSvgBytesAsync(string ip, CancellationToken ct = default)
    {
        var url = $"{BaseUrl}/api/v1/qr.svg?ip={Uri.EscapeDataString(ip)}";
        return await _http.GetByteArrayAsync(url, ct);
    }

    public async Task<bool> SendTextAsync(string text, CancellationToken ct = default)
    {
        using var resp = await _http.PostAsJsonAsync(
            $"{BaseUrl}/api/v1/local/send/text",
            new LocalSendTextRequest(text),
            ct
        );
        return resp.IsSuccessStatusCode;
    }

    public async Task<bool> SendPathsAsync(List<string> paths, CancellationToken ct = default)
    {
        using var resp = await _http.PostAsJsonAsync(
            $"{BaseUrl}/api/v1/local/send/path",
            new LocalSendPathsRequest(paths),
            ct
        );
        return resp.IsSuccessStatusCode;
    }

    public async Task OpenFolderAsync(CancellationToken ct = default)
    {
        using var _ = await _http.PostAsync($"{BaseUrl}/api/v1/local/open-folder", null, ct);
    }

    public async Task OpenFileAsync(string id, bool openDirectly, CancellationToken ct = default)
    {
        var suffix = openDirectly ? "?action=open" : string.Empty;
        using var _ = await _http.PostAsync(
            $"{BaseUrl}/api/v1/local/open-file/{Uri.EscapeDataString(id)}{suffix}",
            null,
            ct
        );
    }

    public async Task<DeviceInfoDto?> RefreshConnectionAsync(CancellationToken ct = default)
    {
        using var resp = await _http.PostAsync($"{BaseUrl}/api/v1/local/refresh-connection", null, ct);
        resp.EnsureSuccessStatusCode();
        return await resp.Content.ReadFromJsonAsync<DeviceInfoDto>(cancellationToken: ct);
    }

    public async Task<bool> SetReceivedDirAsync(string path, CancellationToken ct = default)
    {
        using var resp = await _http.PostAsJsonAsync(
            $"{BaseUrl}/api/v1/local/set-received-dir",
            new LocalSetReceivedDirRequest(path),
            ct
        );
        return resp.IsSuccessStatusCode;
    }

    public async Task<bool> DeleteItemAsync(string id, CancellationToken ct = default)
    {
        using var resp = await _http.DeleteAsync(
            $"{BaseUrl}/api/v1/items/{Uri.EscapeDataString(id)}",
            ct
        );
        return resp.IsSuccessStatusCode;
    }

    public async Task<bool> ClearHistoryAsync(CancellationToken ct = default)
    {
        using var resp = await _http.DeleteAsync($"{BaseUrl}/api/v1/items", ct);
        return resp.IsSuccessStatusCode;
    }

    public async Task<bool> SetAutoStartAsync(bool enabled, CancellationToken ct = default)
    {
        using var resp = await _http.PostAsJsonAsync(
            $"{BaseUrl}/api/v1/local/set-autostart",
            new LocalSetAutostartRequest(enabled),
            ct
        );
        return resp.IsSuccessStatusCode;
    }

    public void StartEventLoop(
        Func<Task> onRefresh,
        Action<bool> onConnectionChanged,
        CancellationToken ct
    )
    {
        _ = Task.Run(async () =>
        {
            while (!ct.IsCancellationRequested)
            {
                try
                {
                    await onRefresh();
                    onConnectionChanged(true);

                    using var resp = await _sseHttp.GetAsync(
                        $"{BaseUrl}/api/v1/events",
                        HttpCompletionOption.ResponseHeadersRead,
                        ct
                    );
                    resp.EnsureSuccessStatusCode();

                    await using var stream = await resp.Content.ReadAsStreamAsync(ct);
                    using var reader = new StreamReader(stream);
                    using var timer = new PeriodicTimer(TimeSpan.FromSeconds(5));

                    var readTask = reader.ReadLineAsync(ct).AsTask();
                    var tickTask = timer.WaitForNextTickAsync(ct).AsTask();

                    while (!ct.IsCancellationRequested)
                    {
                        var finished = await Task.WhenAny(readTask, tickTask);
                        if (finished == readTask)
                        {
                            var line = await readTask;
                            if (line is null)
                            {
                                break;
                            }
                            if (line.StartsWith("event:", StringComparison.Ordinal) ||
                                line.StartsWith("data:", StringComparison.Ordinal))
                            {
                                await onRefresh();
                            }
                            readTask = reader.ReadLineAsync(ct).AsTask();
                        }
                        else
                        {
                            if (!await tickTask)
                            {
                                break;
                            }
                            await onRefresh();
                            tickTask = timer.WaitForNextTickAsync(ct).AsTask();
                        }
                    }
                }
                catch (OperationCanceledException)
                {
                    break;
                }
                catch
                {
                    onConnectionChanged(false);
                    try
                    {
                        await Task.Delay(2000, ct);
                    }
                    catch (OperationCanceledException)
                    {
                        break;
                    }
                }
            }
        }, ct);
    }

    public void Dispose()
    {
        _http.Dispose();
        _sseHttp.Dispose();
    }
}
