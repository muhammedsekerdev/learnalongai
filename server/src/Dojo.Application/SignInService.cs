using Dojo.Domain;

namespace Dojo.Application;

/// <summary>
/// Signing in with GitHub, without a password or a permission:
/// the editor starts it and opens the browser; GitHub says who it is; the user
/// sees their name and the editor's code, and confirms; the editor, which has
/// been asking, gets its session.
/// </summary>
public sealed class SignInService(IDojoStore store, IGitHub gitHub, TimeProvider clock)
{
    public async Task<StartedSignIn> Start(CancellationToken stop)
    {
        var now = clock.GetUtcNow();
        await store.RemoveExpired(now, stop);

        var secret = Secrets.New();
        var signIn = new SignIn(Secrets.New(), Secrets.NewCode(), Secrets.Hash(secret), now);
        store.Add(signIn);
        await store.Save(stop);
        return new StartedSignIn(signIn.Id, secret, signIn.Code, signIn.ExpiresAt);
    }

    /// <summary>The browser opened the editor's link: where to go, and the secret it must bring back.</summary>
    public async Task<(Uri GitHub, string BrowserSecret)?> Open(string id, CancellationToken stop)
    {
        if (await Find(id, stop) is not { Confirmed: false } signIn) return null;

        var secret = Secrets.New();
        signIn.OpenedIn(Secrets.Hash(secret));
        await store.Save(stop);
        return (gitHub.SignInPage(id), secret);
    }

    /// <summary>GitHub sent the browser back. What the user must confirm.</summary>
    public async Task<SignIn?> ComeBack(string id, string? browserSecret, string code, CancellationToken stop)
    {
        if (await FindFor(id, browserSecret, stop) is not { } signIn) return null;
        if (await gitHub.WhoIs(code, stop) is not { } user) return null;

        signIn.CameBackAs(user.Id, user.Name);
        await store.Save(stop);
        return signIn;
    }

    /// <summary>The user said yes or no. The name they join with, or none.</summary>
    public async Task<string?> Answer(string id, string? browserSecret, bool yes, CancellationToken stop)
    {
        if (await FindFor(id, browserSecret, stop) is not { GitHubId: { } gitHubId, GitHubName: { } name } signIn) return null;
        if (!yes)
        {
            store.Remove(signIn);
            await store.Save(stop);
            return null;
        }

        if (await store.Player(gitHubId, stop) is { } player) player.Rename(name);
        else store.Add(new Player(gitHubId, name, clock.GetUtcNow()));
        signIn.Confirm();
        await store.Save(stop);
        return name;
    }

    /// <summary>The editor asks whether it's done. The session is handed over once.</summary>
    public async Task<SignInState> Fetch(string id, string editorSecret, CancellationToken stop)
    {
        var signIn = await Find(id, stop);
        if (signIn is null || !Secrets.Matches(editorSecret, signIn.EditorSecret)) return new SignInState.Gone();
        if (!signIn.Confirmed) return new SignInState.Waiting();

        var key = Secrets.New();
        store.Add(new Session(Secrets.Hash(key), signIn.GitHubId!.Value, clock.GetUtcNow()));
        store.Remove(signIn);
        await store.Save(stop);
        return new SignInState.Done(key, signIn.GitHubName!);
    }

    private async Task<SignIn?> Find(string id, CancellationToken stop) =>
        await store.SignIn(id, stop) is { } signIn && signIn.ExpiresAt > clock.GetUtcNow() ? signIn : null;

    private async Task<SignIn?> FindFor(string id, string? browserSecret, CancellationToken stop) =>
        await Find(id, stop) is { Confirmed: false } signIn && Secrets.Matches(browserSecret, signIn.BrowserSecret) ? signIn : null;
}

public sealed record StartedSignIn(string Id, string Secret, string Code, DateTimeOffset ExpiresAt);

public abstract record SignInState
{
    public sealed record Waiting : SignInState;
    public sealed record Done(string Key, string Name) : SignInState;
    /// <summary>Refused, too old, or never there.</summary>
    public sealed record Gone : SignInState;
}
