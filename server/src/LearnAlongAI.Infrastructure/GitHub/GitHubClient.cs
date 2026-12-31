using System.Net.Http.Headers;
using System.Net.Http.Json;
using System.Text;
using System.Text.Json.Serialization;
using LearnAlongAI.Application;
using Microsoft.Extensions.Logging;
using Microsoft.Extensions.Options;

namespace LearnAlongAI.Infrastructure.GitHub;

public sealed class GitHubOptions
{
    public string ClientId { get; set; } = "";
    public string ClientSecret { get; set; } = "";
}

/// <summary>
/// Sign-in without a scope: GitHub then shows public information only, and
/// this reads just the id and the name. The token is used once, taken back at
/// GitHub, and never stored or logged.
/// </summary>
public sealed class GitHubClient(HttpClient http, IOptions<GitHubOptions> options, ILogger<GitHubClient> log) : IGitHub
{
    private readonly GitHubOptions _app = options.Value;

    public bool Ready => _app is { ClientId.Length: > 0, ClientSecret.Length: > 0 };

    public Uri SignInPage(string state) =>
        new($"https://github.com/login/oauth/authorize?client_id={Uri.EscapeDataString(_app.ClientId)}&state={Uri.EscapeDataString(state)}");

    public async Task<GitHubUser?> WhoIs(string code, CancellationToken stop)
    {
        using var ask = new HttpRequestMessage(HttpMethod.Post, "https://github.com/login/oauth/access_token")
        {
            Content = new FormUrlEncodedContent(new Dictionary<string, string>
            {
                ["client_id"] = _app.ClientId,
                ["client_secret"] = _app.ClientSecret,
                ["code"] = code,
            }),
        };
        ask.Headers.Accept.Add(new MediaTypeWithQualityHeaderValue("application/json"));
        using var answer = await http.SendAsync(ask, stop);
        answer.EnsureSuccessStatusCode();
        // A code that's wrong or too old comes back as 200 with an error in it.
        if (await answer.Content.ReadFromJsonAsync<TokenAnswer>(stop) is not { Token: { Length: > 0 } token } granted)
            return null;
        if (!string.IsNullOrEmpty(granted.Scope))
            log.LogWarning("GitHub gave more permissions than none: {Scope}", granted.Scope);

        try
        {
            using var who = new HttpRequestMessage(HttpMethod.Get, "https://api.github.com/user");
            who.Headers.Authorization = new AuthenticationHeaderValue("Bearer", token);
            using var user = await http.SendAsync(who, stop);
            user.EnsureSuccessStatusCode();
            var found = await user.Content.ReadFromJsonAsync<UserAnswer>(stop);
            return found is { Id: > 0, Login.Length: > 0 } ? new GitHubUser(found.Id, found.Login) : null;
        }
        finally
        {
            await GiveBack(token);
        }
    }

    private async Task GiveBack(string token)
    {
        try
        {
            using var delete = new HttpRequestMessage(HttpMethod.Delete, $"https://api.github.com/applications/{_app.ClientId}/token")
            {
                Content = JsonContent.Create(new { access_token = token }),
            };
            var app = Convert.ToBase64String(Encoding.UTF8.GetBytes($"{_app.ClientId}:{_app.ClientSecret}"));
            delete.Headers.Authorization = new AuthenticationHeaderValue("Basic", app);
            using var done = await http.SendAsync(delete, CancellationToken.None);
            if (!done.IsSuccessStatusCode) log.LogWarning("GitHub didn't take a token back: {Status}", done.StatusCode);
        }
        catch (Exception e) when (e is HttpRequestException or TaskCanceledException)
        {
            // The sign-in is fine without it: the token can only read what's public.
            log.LogWarning("GitHub didn't take a token back: {Reason}", e.Message);
        }
    }

    private sealed record TokenAnswer([property: JsonPropertyName("access_token")] string? Token, string? Scope);
    private sealed record UserAnswer(long Id, string Login);
}
