using System.Globalization;
using System.Security.Claims;
using LearnAlongAI.Application;
using Microsoft.AspNetCore.Authentication;
using Microsoft.AspNetCore.Authentication.Cookies;

namespace LearnAlongAI.Api;

/// <summary>
/// The panel is for one GitHub account, `Admin:GitHubId`. Signing in goes
/// through the same GitHub app; its answer comes to /sign-in/github, where
/// a state that begins with "admin-" leads here.
/// </summary>
public static class AdminAuth
{
    public const string Policy = "admin";
    private const string Scheme = "Admin";
    private const string StateCookie = "learnalongai-admin-state";
    private const string StatePrefix = "admin-";

    private static long? Admin(IConfiguration settings) => settings.GetValue<long?>("Admin:GitHubId") is > 0 and var id ? id : null;

    public static void AddAdmin(this WebApplicationBuilder builder)
    {
        builder.Services.AddAuthentication().AddCookie(Scheme, cookie =>
        {
            cookie.Cookie.Name = "learnalongai-admin";
            cookie.Cookie.HttpOnly = true;
            // Lax: other sites' forms come without it, and the way back from GitHub works.
            cookie.Cookie.SameSite = SameSiteMode.Lax;
            cookie.Cookie.SecurePolicy = CookieSecurePolicy.SameAsRequest;
            cookie.ExpireTimeSpan = TimeSpan.FromHours(12);
            cookie.Events.OnRedirectToLogin = context =>
            {
                context.Response.StatusCode = StatusCodes.Status401Unauthorized;
                return Task.CompletedTask;
            };
            cookie.Events.OnRedirectToAccessDenied = context =>
            {
                context.Response.StatusCode = StatusCodes.Status403Forbidden;
                return Task.CompletedTask;
            };
        });
        var settings = builder.Configuration;
        builder.Services.AddAuthorizationBuilder().AddPolicy(Policy, policy => policy
            .AddAuthenticationSchemes(Scheme)
            .RequireAuthenticatedUser()
            // Asked each time, so another account in the settings ends the old one's session.
            .RequireAssertion(user => Admin(settings) is { } id && user.User.Identity!.Name == id.ToString(CultureInfo.InvariantCulture)));
    }

    public static void MapAdminSignIn(this IEndpointRouteBuilder app)
    {
        app.MapGet("/admin/sign-in", (IGitHub gitHub, IConfiguration settings, HttpContext http) =>
        {
            if (!gitHub.Ready || Admin(settings) is null) return Results.StatusCode(StatusCodes.Status503ServiceUnavailable);
            var state = StatePrefix + Secrets.New();
            http.Response.Cookies.Append(StateCookie, state, new CookieOptions
            {
                HttpOnly = true, SameSite = SameSiteMode.Lax, Secure = http.Request.IsHttps, Path = "/sign-in", MaxAge = TimeSpan.FromMinutes(10),
            });
            return Results.Redirect(gitHub.SignInPage(state).AbsoluteUri);
        }).RequireRateLimiting(SignInEndpoints.StartLimit);

        app.MapPut("/admin/api/sign-out", () => Results.SignOut(authenticationSchemes: [Scheme])).RequireAuthorization(Policy);
    }

    public static bool IsAdminState(string? state) => state?.StartsWith(StatePrefix, StringComparison.Ordinal) == true;

    /// <summary>GitHub sent the browser back.</summary>
    public static async Task<IResult> ComeBack(HttpContext http, string state, string? code, IGitHub gitHub, IConfiguration settings, CancellationToken stop)
    {
        var expected = http.Request.Cookies[StateCookie];
        http.Response.Cookies.Delete(StateCookie, new CookieOptions { Path = "/sign-in" });
        if (code is null) return Pages.Cancelled(http);
        if (expected is null || !Secrets.Matches(state, Secrets.Hash(expected))) return Pages.TooOld(http);
        if (await gitHub.WhoIs(code, stop) is not { } user) return Pages.TooOld(http);
        if (user.Id != Admin(settings)) return Pages.NotAdmin(http, user.Name);

        var identity = new ClaimsIdentity([new Claim(ClaimTypes.Name, user.Id.ToString(CultureInfo.InvariantCulture))], Scheme);
        await http.SignInAsync(Scheme, new ClaimsPrincipal(identity));
        return Results.Redirect("/admin/");
    }
}
