using System.Globalization;
using System.Security.Claims;
using System.Text.Encodings.Web;
using LearnAlongAI.Application;
using Microsoft.AspNetCore.Authentication;
using Microsoft.AspNetCore.Diagnostics;
using Microsoft.Extensions.Options;

namespace LearnAlongAI.Api;

public sealed class SessionAuthOptions : AuthenticationSchemeOptions;

/// <summary>"Authorization: Bearer" with the key an editor got when it signed in.</summary>
public sealed class SessionAuth(
    IOptionsMonitor<SessionAuthOptions> options, ILoggerFactory log, UrlEncoder encoder, IAppStore store, TimeProvider clock)
    : AuthenticationHandler<SessionAuthOptions>(options, log, encoder)
{
    public new const string Scheme = "Session";
    private const string Prefix = "Bearer ";

    public static string? KeyOf(HttpRequest request) =>
        request.Headers.Authorization.ToString() is { } header && header.StartsWith(Prefix, StringComparison.OrdinalIgnoreCase)
            ? header[Prefix.Length..].Trim()
            : null;

    protected override async Task<AuthenticateResult> HandleAuthenticateAsync()
    {
        if (KeyOf(Request) is not { Length: > 0 } key) return AuthenticateResult.NoResult();
        if (await store.PlayerOfSession(Secrets.Hash(key), clock.GetUtcNow(), Context.RequestAborted) is not { } player)
            return AuthenticateResult.Fail("The session has ended.");

        var name = new Claim(ClaimTypes.Name, player.ToString(CultureInfo.InvariantCulture));
        var user = new ClaimsPrincipal(new ClaimsIdentity([name], Scheme));
        return AuthenticateResult.Success(new AuthenticationTicket(user, Scheme));
    }
}

public static class PlayerOfRequest
{
    /// <summary>The signed-in player's GitHub id; only for endpoints that require one.</summary>
    public static long PlayerId(this ClaimsPrincipal user) => long.Parse(user.Identity!.Name!, CultureInfo.InvariantCulture);
}

/// <summary>Two requests changed the same thing: the second may simply ask again.</summary>
public sealed class ConflictHandler(IProblemDetailsService problems) : IExceptionHandler
{
    public async ValueTask<bool> TryHandleAsync(HttpContext http, Exception exception, CancellationToken stop)
    {
        if (exception is not ConflictException) return false;
        http.Response.StatusCode = StatusCodes.Status409Conflict;
        return await problems.TryWriteAsync(new ProblemDetailsContext { HttpContext = http });
    }
}
