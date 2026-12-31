namespace LearnAlongAI.Domain;

/// <summary>
/// One sign-in, from the click in the editor to the session. Secrets are kept
/// as hashes only: the editor's (to fetch the session) and the browser's (so
/// that only the browser that went to GitHub can finish).
/// </summary>
public sealed class SignIn
{
    public static readonly TimeSpan Lifetime = TimeSpan.FromMinutes(15);

    private SignIn() { }

    public SignIn(string id, string code, byte[] editorSecret, DateTimeOffset now)
    {
        Id = id;
        Code = code;
        EditorSecret = editorSecret;
        ExpiresAt = now + Lifetime;
    }

    public string Id { get; private set; } = "";

    /// <summary>Shown in the editor and in the browser, for the user to compare.</summary>
    public string Code { get; private set; } = "";

    public byte[] EditorSecret { get; private set; } = [];
    public byte[]? BrowserSecret { get; private set; }
    public DateTimeOffset ExpiresAt { get; private set; }
    public long? GitHubId { get; private set; }
    public string? GitHubName { get; private set; }

    /// <summary>The user saw the name and the code, and said yes.</summary>
    public bool Confirmed { get; private set; }

    public void OpenedIn(byte[] browserSecret)
    {
        BrowserSecret = browserSecret;
        (GitHubId, GitHubName) = (null, null);
    }

    public void CameBackAs(long id, string name) => (GitHubId, GitHubName) = (id, name);

    public void Confirm()
    {
        if (GitHubId is null) throw new InvalidOperationException("GitHub hasn't said who this is.");
        Confirmed = true;
    }
}

/// <summary>A signed-in editor. The key itself is only in the editor's keychain.</summary>
public sealed class Session
{
    public static readonly TimeSpan Lifetime = TimeSpan.FromDays(180);

    private Session() { }

    public Session(byte[] key, long playerId, DateTimeOffset now)
    {
        Key = key;
        PlayerId = playerId;
        ExpiresAt = now + Lifetime;
    }

    public byte[] Key { get; private set; } = [];
    public long PlayerId { get; private set; }
    public DateTimeOffset ExpiresAt { get; private set; }
}
