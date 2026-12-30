using System.Security.Claims;
using Dojo.Application;

namespace Dojo.Api;

public static class RankingEndpoints
{
    public const string Public = "public-ranking";

    public static void MapRanking(this IEndpointRouteBuilder app)
    {
        app.MapGet("/ranking", async (string? track, int? count, RankingService ranking, CancellationToken stop) =>
            await ranking.Best(track, count ?? RankingService.MostRows, stop) is { } best ? Results.Ok(best) : Results.NotFound())
            .RequireCors(Public);

        app.MapGet("/tracks", (ICatalog catalog) => catalog.Tracks).RequireCors(Public);

        app.MapGet("/me", async (string? track, ClaimsPrincipal user, RankingService ranking, CancellationToken stop) =>
            await ranking.Mine(user.PlayerId(), track, stop) is { } mine ? Results.Ok(mine) : Results.NotFound())
            .RequireAuthorization();

        // Leaves the ranking: the player, their sessions, topics and answers all go.
        app.MapDelete("/me", async (ClaimsPrincipal user, IDojoStore store, CancellationToken stop) =>
        {
            await store.Delete(user.PlayerId(), stop);
            return Results.NoContent();
        }).RequireAuthorization();
    }
}
