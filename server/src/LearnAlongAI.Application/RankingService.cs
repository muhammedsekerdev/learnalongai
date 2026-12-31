using LearnAlongAI.Domain;

namespace LearnAlongAI.Application;

public sealed class RankingService(IAppStore store, ICatalog catalog)
{
    public const int MostRows = 100;

    /// <summary>The best players, of all roadmaps or of one; none when there's no such roadmap.</summary>
    public async Task<IReadOnlyList<Standing>?> Best(string? track, int count, CancellationToken stop) =>
        Known(track) ? await store.Best(TopicsOf(track), Math.Clamp(count, 1, MostRows), stop) : null;

    public async Task<Standing?> Mine(long playerId, string? track, CancellationToken stop) =>
        Known(track) ? await store.StandingOf(playerId, TopicsOf(track), stop) : null;

    private bool Known(string? track) => track is null || catalog.Tracks.Contains(track);

    /// <summary>A roadmap's own topics up to Senior. The language chosen for it has a ranking of its own.</summary>
    private List<string>? TopicsOf(string? track) =>
        track is null ? null : [.. catalog.TopicsOf([new Roadmap(track, null, "senior")]).Select(topic => topic.Id)];
}
