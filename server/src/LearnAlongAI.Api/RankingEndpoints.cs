using System.Security.Claims;
using LearnAlongAI.Application;

namespace LearnAlongAI.Api;

public static class RankingEndpoints
{
    public const string Public = "public-ranking";

    public static void MapRanking(this IEndpointRouteBuilder app)
    {
        app.MapGet("/ranking", async (string? track, int? count, string? name, RankingService ranking, CancellationToken stop) =>
            await (string.IsNullOrEmpty(name) ? ranking.Best(track, count ?? RankingService.MostRows, stop) : ranking.Find(name, track, stop))
                is { } players ? Results.Ok(players) : Results.NotFound())
            .RequireCors(Public);

        app.MapGet("/tracks", (ICatalog catalog) => catalog.Tracks).RequireCors(Public);

        app.MapGet("/me", async (string? track, ClaimsPrincipal user, RankingService ranking, CancellationToken stop) =>
            await ranking.Mine(user.PlayerId(), track, stop) is { } mine ? Results.Ok(mine) : Results.NotFound())
            .RequireAuthorization();

        // Leaves the ranking: the player, their sessions, topics and answers all go.
        app.MapDelete("/me", async (ClaimsPrincipal user, IAppStore store, CancellationToken stop) =>
        {
            await store.Delete(user.PlayerId(), stop);
            return Results.NoContent();
        }).RequireAuthorization();
    }
}
