using LearnAlongAI.Application;
using Microsoft.AspNetCore.Mvc;

namespace LearnAlongAI.Api;

public static class SignInEndpoints
{
    public const string StartLimit = "start-sign-in";

    // Only the browser that opened the link has it, so nobody else can finish that sign-in.
    private const string BrowserCookie = "learnalongai-sign-in";

    public static void MapSignIn(this IEndpointRouteBuilder app)
    {
        // The editor's side.
        app.MapPost("/sign-in", async (SignInService signIns, IGitHub gitHub, HttpRequest request, IConfiguration settings, CancellationToken stop) =>
        {
            if (!gitHub.Ready) return Results.StatusCode(StatusCodes.Status503ServiceUnavailable);
            var started = await signIns.Start(stop);
            var site = settings["PublicUrl"]?.TrimEnd('/') ?? $"{request.Scheme}://{request.Host}";
            return Results.Ok(new { started.Id, started.Secret, started.Code, started.ExpiresAt, Url = $"{site}/sign-in/{started.Id}" });
        }).RequireRateLimiting(StartLimit);

        app.MapPost("/sign-in/{id}/session", async (string id, SessionRequest body, SignInService signIns, CancellationToken stop) =>
            await signIns.Fetch(id, body.Secret, stop) switch
            {
                SignInState.Done done => Results.Ok(new { done.Key, done.Name }),
                SignInState.Waiting => Results.Accepted(),
                _ => Results.StatusCode(StatusCodes.Status410Gone),
            });

        app.MapDelete("/session", async (HttpRequest request, IAppStore store, CancellationToken stop) =>
        {
            await store.EndSession(Secrets.Hash(SessionAuth.KeyOf(request)!), stop);
            return Results.NoContent();
        }).RequireAuthorization();

        // The browser's side.
        app.MapGet("/sign-in/{id}", async (string id, SignInService signIns, HttpContext http, CancellationToken stop) =>
        {
            if (await signIns.Open(id, stop) is not { } open) return Pages.TooOld(http);
            http.Response.Cookies.Append(BrowserCookie, open.BrowserSecret, new CookieOptions
            {
                HttpOnly = true,
                // Lax, not Strict: GitHub sends the browser back with a link.
                SameSite = SameSiteMode.Lax,
                Secure = http.Request.IsHttps,
                Path = "/sign-in",
                MaxAge = TimeSpan.FromMinutes(15),
            });
            return Results.Redirect(open.GitHub.AbsoluteUri);
        });

        app.MapGet("/sign-in/github", async (string? state, string? code, SignInService signIns, IGitHub gitHub, IConfiguration settings, HttpContext http, CancellationToken stop) =>
        {
            if (AdminAuth.IsAdminState(state)) return await AdminAuth.ComeBack(http, state!, code, gitHub, settings, stop);
            // Without a code the user pressed Cancel at GitHub.
            if (state is null || code is null) return Pages.Cancelled(http);
            return await signIns.ComeBack(state, http.Request.Cookies[BrowserCookie], code, stop) is { } signIn
                ? Pages.Confirm(http, signIn.Id, signIn.GitHubName!, signIn.Code)
                : Pages.TooOld(http);
        });

        app.MapPost("/sign-in/{id}/answer", async (string id, [FromForm] string answer, SignInService signIns, HttpContext http, CancellationToken stop) =>
        {
            var yes = answer == "yes";
            var name = await signIns.Answer(id, http.Request.Cookies[BrowserCookie], yes, stop);
            http.Response.Cookies.Delete(BrowserCookie, new CookieOptions { Path = "/sign-in" });
            return name is not null ? Pages.Joined(http, name) : yes ? Pages.TooOld(http) : Pages.Cancelled(http);
        }).DisableAntiforgery(); // The SameSite cookie does that job: another site's form comes without it.
    }

    private sealed record SessionRequest(string Secret);
}
