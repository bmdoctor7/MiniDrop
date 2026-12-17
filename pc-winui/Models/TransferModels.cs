using System.Text.Json.Serialization;

namespace MiniDrop.UI.Models;

public sealed class DiscoveredPeer
{
    [JsonPropertyName("device_id")]
    public string DeviceId { get; set; } = string.Empty;

    [JsonPropertyName("device_name")]
    public string DeviceName { get; set; } = string.Empty;

    [JsonPropertyName("platform")]
    public string Platform { get; set; } = string.Empty;

    [JsonPropertyName("ip")]
    public string Ip { get; set; } = string.Empty;

    [JsonPropertyName("http_port")]
    public int HttpPort { get; set; }

    [JsonPropertyName("last_seen")]
    public string LastSeen { get; set; } = string.Empty;
}

public sealed class DeviceInfoDto
{
    [JsonPropertyName("device_id")]
    public string DeviceId { get; set; } = string.Empty;

    [JsonPropertyName("device_name")]
    public string DeviceName { get; set; } = "Windows-PC";

    [JsonPropertyName("platform")]
    public string Platform { get; set; } = "windows";

    [JsonPropertyName("http_port")]
    public int HttpPort { get; set; }

    [JsonPropertyName("discovery_port")]
    public int DiscoveryPort { get; set; }

    [JsonPropertyName("lan_ips")]
    public List<string> LanIps { get; set; } = new();

    [JsonPropertyName("pair_pin")]
    public string? PairPin { get; set; }

    [JsonPropertyName("received_dir")]
    public string? ReceivedDir { get; set; }

    [JsonPropertyName("peers")]
    public List<DiscoveredPeer> Peers { get; set; } = new();

    [JsonPropertyName("phone_connected")]
    public bool PhoneConnected { get; set; }

    [JsonPropertyName("auto_start")]
    public bool AutoStart { get; set; }
}

public sealed class SyncItemDto
{
    [JsonPropertyName("id")]
    public string Id { get; set; } = string.Empty;

    [JsonPropertyName("sender_id")]
    public string SenderId { get; set; } = string.Empty;

    [JsonPropertyName("sender_name")]
    public string SenderName { get; set; } = string.Empty;

    [JsonPropertyName("kind")]
    public string Kind { get; set; } = "text";

    [JsonPropertyName("text_content")]
    public string? TextContent { get; set; }

    [JsonPropertyName("file_name")]
    public string? FileName { get; set; }

    [JsonPropertyName("file_size")]
    public long? FileSize { get; set; }

    [JsonPropertyName("sha256")]
    public string? Sha256 { get; set; }

    [JsonPropertyName("mime_type")]
    public string? MimeType { get; set; }

    [JsonPropertyName("direction")]
    public string Direction { get; set; } = "outgoing";

    [JsonPropertyName("status")]
    public string Status { get; set; } = "pending";

    [JsonPropertyName("created_at")]
    public string CreatedAt { get; set; } = string.Empty;

    [JsonPropertyName("synced_at")]
    public string? SyncedAt { get; set; }
}

public sealed record LocalSendTextRequest(
    [property: JsonPropertyName("text")] string Text
);

public sealed record LocalSendPathsRequest(
    [property: JsonPropertyName("paths")] List<string> Paths
);

public sealed record LocalSetReceivedDirRequest(
    [property: JsonPropertyName("path")] string Path
);

public sealed record LocalSetAutostartRequest(
    [property: JsonPropertyName("enabled")] bool Enabled
);
