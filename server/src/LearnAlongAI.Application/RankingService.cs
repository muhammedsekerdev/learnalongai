using LearnAlongAI.Domain;

namespace LearnAlongAI.Application;

public sealed class RankingService(IAppStore store, ICatalog catalog)
{
    public const int MostRows = 100;
    public const int MostFound = 20;
    private const int LongestName = 39;

    /// <summary>The best players, of all roadmaps or of one; none when there's no such roadmap.</summary>
    public async Task<IReadOnlyList<Standing>?> Best(string? track, int count, CancellationToken stop) =>
        Known(track) ? await store.Best(TopicsOf(track), Math.Clamp(count, 1, MostRows), stop) : null;

    /// <summary>The players whose GitHub names have <paramref name="name"/> in them; none when there's no such roadmap.</summary>
    public async Task<IReadOnlyList<Standing>?> Find(string name, string? track, CancellationToken stop)
    {
        if (!Known(track)) return null;
        // What no GitHub name has isn't looked for.
        if (name.Length > LongestName || !name.All(c => char.IsAsciiLetterOrDigit(c) || c == '-')) return [];
        return await store.Find(name, TopicsOf(track), MostFound, stop);
    }

    public async Task<Standing?> Mine(long playerId, string? track, CancellationToken stop) =>
        Known(track) ? await store.StandingOf(playerId, TopicsOf(track), stop) : null;

    private bool Known(string? track) => track is null || catalog.Tracks.Contains(track);

    /// <summary>A roadmap's own topics up to Senior. The language chosen for it has a ranking of its own.</summary>
    private List<string>? TopicsOf(string? track) =>
        track is null ? null : [.. catalog.TopicsOf([new Roadmap(track, null, "senior")]).Select(topic => topic.Id)];
}
