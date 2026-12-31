using System.Security.Claims;
using System.Security.Cryptography;
using System.Text;
using LearnAlongAI.Application;
using Microsoft.Net.Http.Headers;

namespace LearnAlongAI.Api;

/// <summary>Badges: their player turns them on in an editor, everyone else sees the picture and its page.</summary>
public static class BadgeEndpoints
{
    public static void MapBadges(this IEndpointRouteBuilder app)
    {
        app.MapGet("/me/badges", async (ClaimsPrincipal user, BadgeService badges, HttpRequest request, IConfiguration settings, CancellationToken stop) =>
            await badges.Mine(user.PlayerId(), stop) is { } mine
                ? Results.Ok(new { Badges = mine.Badges.Select(b => Answer(b, SiteOf(request, settings))), mine.Topics })
                : Results.NotFound()).RequireAuthorization();

        // Shows it to everyone: earned, or how far they are on the way to it. 404: no such roadmap or rank.
        app.MapPut("/me/badges/{track}/{rank}", async (string track, string rank, string? language, ClaimsPrincipal user, BadgeService badges, HttpRequest request, IConfiguration settings, CancellationToken stop) =>
            await badges.Show(user.PlayerId(), track, language, rank, stop) is { } badge
                ? Results.Ok(Answer(badge, SiteOf(request, settings)))
                : Results.NotFound()).RequireAuthorization();

        app.MapDelete("/me/badges/{track}/{rank}", async (string track, string rank, string? language, ClaimsPrincipal user, BadgeService badges, CancellationToken stop) =>
            await badges.Hide(user.PlayerId(), track, language, rank, stop) ? Results.NoContent() : Results.NotFound()).RequireAuthorization();

        // Hidden, deleted and never there are the same 404. GitHub asks for everyone's
        // pictures from a few addresses, so the limit for each address isn't for these.
        app.MapGet("/b/{code}.svg", async (string code, string? lang, string? theme, string? size, BadgeService badges, HttpContext http, CancellationToken stop) =>
        {
            // GitHub and Cloudflare keep a picture for as long as we say: they must ask each time.
            http.Response.Headers.CacheControl = "no-cache";
            if (await badges.Open(code, stop) is not { } shown) return Results.NotFound();
            var bytes = Encoding.UTF8.GetBytes(Draw(shown, lang == "tr", theme == "light", size == "small"));
            return Results.Bytes(bytes, "image/svg+xml", entityTag: new EntityTagHeaderValue($"\"{Convert.ToHexStringLower(SHA256.HashData(bytes))}\""));
        }).DisableRateLimiting();

        app.MapGet("/b/{code}", async (string code, BadgeService badges, HttpContext http, CancellationToken stop) =>
            await badges.Open(code, stop) is { } shown ? BadgePage.Shown(http, code, shown) : BadgePage.None(http));
    }

    private static string Draw(ShownBadge shown, bool turkish, bool light, bool small)
    {
        var badge = shown.Badge;
        var (rank, track) = (BadgePage.RankAt(badge.Rank), turkish ? badge.Road.Title.Tr : badge.Road.Title.En);
        return (badge.EarnedOn, small) switch
        {
            ({ } day, false) => BadgeArt.Card(rank, track, shown.Name, day, turkish, light),
            ({ }, true) => BadgeArt.Strip(rank, track, shown.Name, turkish, light),
            (null, false) => BadgeArt.OnTheWay(rank, track, shown.Name, badge.Green, badge.Topics, badge.Percent, turkish, light),
            (null, true) => BadgeArt.OnTheWayStrip(rank, track, shown.Name, badge.Percent, turkish, light),
        };
    }

    private static string SiteOf(HttpRequest request, IConfiguration settings) =>
        settings["PublicUrl"]?.TrimEnd('/') ?? $"{request.Scheme}://{request.Host}";

    /// <summary>For the editors. The addresses are there only while it's public.</summary>
    private static object Answer(BadgeView badge, string site) => new
    {
        badge.Road.Track,
        badge.Road.Language,
        badge.Rank,
        badge.Road.Title,
        badge.EarnedOn,
        badge.Green,
        badge.Topics,
        badge.Percent,
        Public = badge.Code is not null,
        Page = badge.Code is { } code ? $"{site}/b/{code}" : null,
        Markdown = badge.Code is { } at ? new { Tr = Markdown(site, at, "tr"), En = Markdown(site, at, "en") } : null,
    };

    /// <summary>
    /// One line for a README, dark or light as its reader has GitHub. The words
    /// for a missing picture name no rank: they stay there when a badge is hidden.
    /// </summary>
    private static string Markdown(string site, string code, string language) =>
        $"""<a href="{site}/b/{code}"><picture><source media="(prefers-color-scheme: light)" srcset="{site}/b/{code}.svg?lang={language}&amp;theme=light"><img alt="LearnAlongAI badge" src="{site}/b/{code}.svg?lang={language}"></picture></a>""";
}
