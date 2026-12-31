using LearnAlongAI.Domain;

namespace LearnAlongAI.Application;

/// <summary>The roadmaps there are badges for.</summary>
public interface IRoads
{
    /// <summary>A roadmap with languages is there once for each of them.</summary>
    IReadOnlyList<Road> All { get; }
}

/// <summary>Saved with <see cref="IAppStore.Save"/>, together with the answer.</summary>
public interface IBadgeStore
{
    Task<SeenTopic?> Seen(long playerId, string topicId, CancellationToken stop);
    Task<IReadOnlyList<SeenTopic>> Seen(long playerId, CancellationToken stop);
    void Add(SeenTopic topic);

    Task<IReadOnlyList<Badge>> Badges(long playerId, CancellationToken stop);
    void Add(Badge badge);

    /// <summary>A badge its player shows, and their name; none when it's hidden or was never there.</summary>
    Task<(Badge Badge, string Name)?> Shown(string code, CancellationToken stop);
}
