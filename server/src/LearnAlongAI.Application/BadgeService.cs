using System.Buffers.Text;
using System.Security.Cryptography;
using LearnAlongAI.Domain;

namespace LearnAlongAI.Application;

/// <summary>
/// Badges for a README. They count only the answers this server got itself, on
/// its own days: neither what an editor says of the day, nor what was learned
/// before joining. Ninja has none yet: its exam is only in the editors.
/// </summary>
public sealed class BadgeService(IBadgeStore badges, IAppStore store, ICatalog catalog, IRoads roads, TimeProvider clock)
{
    public static readonly IReadOnlyList<string> Ranks = ["junior", "middle", "senior"];

    private DateOnly Today => DateOnly.FromDateTime(clock.GetUtcNow().UtcDateTime);

    /// <summary>Counts an answer that has just come in. Whoever calls it saves.</summary>
    public async Task Count(long playerId, string topicId, bool right, CancellationToken stop)
    {
        if (await badges.Seen(playerId, topicId, stop) is not { } topic)
        {
            topic = new SeenTopic(playerId, topicId);
            badges.Add(topic);
        }
        if (topic.IsGreen) return;
        topic.Answer(right, Today);
        if (topic.IsGreen) await Earn(playerId, await badges.Seen(playerId, stop), stop);
    }

    /// <summary>Every badge there is, how far they are, and when each topic is asked again for it.</summary>
    public async Task<MyBadges?> Mine(long playerId, CancellationToken stop)
    {
        if (await store.Player(playerId, stop) is null) return null;
        var seen = await badges.Seen(playerId, stop);
        var mine = await Earn(playerId, seen, stop);
        await store.Save(stop);
        return new MyBadges(
            [.. from road in roads.All
                from rank in Ranks
                select View(road, rank, mine.FirstOrDefault(b => b.IsFor(road, rank)), seen)],
            [.. seen.OrderBy(t => t.TopicId, StringComparer.Ordinal)
                .Select(t => new BadgeTopic(t.TopicId, t.Step, t.Next is { } next ? Rules.Since1970(next) : null))]);
    }

    /// <summary>Shows a badge to everyone, or how far they are on the way to it; none when there's no such roadmap.</summary>
    public async Task<BadgeView?> Show(long playerId, string track, string? language, string rank, CancellationToken stop)
    {
        if (Find(track, language, rank) is not { } road || await store.Player(playerId, stop) is null) return null;
        var seen = await badges.Seen(playerId, stop);
        var badge = (await Earn(playerId, seen, stop)).FirstOrDefault(b => b.IsFor(road, rank)) ?? Begin(playerId, road, rank);
        badge.Show();
        await store.Save(stop);
        return View(road, rank, badge, seen);
    }

    /// <summary>Its address is empty from now on; shown again, it's the same one.</summary>
    public async Task<bool> Hide(long playerId, string track, string? language, string rank, CancellationToken stop)
    {
        if (Find(track, language, rank) is not { } road) return false;
        (await badges.Badges(playerId, stop)).FirstOrDefault(b => b.IsFor(road, rank))?.Hide();
        await store.Save(stop);
        return true;
    }

    /// <summary>What everyone may see at an address.</summary>
    public async Task<ShownBadge?> Open(string code, CancellationToken stop)
    {
        if (!IsCode(code) || await badges.Shown(code, stop) is not var (badge, name)) return null;
        if (roads.All.FirstOrDefault(r => badge.IsFor(r, badge.Rank)) is not { } road) return null;
        var seen = badge.EarnedOn is null ? await badges.Seen(badge.PlayerId, stop) : [];
        return new ShownBadge(badge.PlayerId, name, View(road, badge.Rank, badge, seen));
    }

    private Road? Find(string track, string? language, string rank) =>
        Ranks.Contains(rank) ? roads.All.FirstOrDefault(r => r.Track == track && r.Language == language) : null;

    private IReadOnlyList<Topic> TopicsOf(Road road, string rank) => catalog.TopicsOf([new Roadmap(road.Track, road.Language, rank)]);

    /// <summary>
    /// Gives the badges whose topics are all green. Also looked at when badges
    /// are shown: two last topics answered at once don't see each other.
    /// </summary>
    private async Task<IReadOnlyList<Badge>> Earn(long playerId, IReadOnlyList<SeenTopic> seen, CancellationToken stop)
    {
        var mine = (await badges.Badges(playerId, stop)).ToList();
        var green = seen.Where(t => t.IsGreen).Select(t => t.TopicId).ToHashSet();
        if (green.Count == 0) return mine;
        foreach (var road in roads.All)
        {
            foreach (var rank in Ranks)
            {
                var topics = TopicsOf(road, rank);
                if (topics.Count == 0 || !topics.All(t => green.Contains(t.Id))) break;
                var badge = mine.Find(b => b.IsFor(road, rank));
                if (badge is null) mine.Add(badge = Begin(playerId, road, rank));
                badge.Earn(topics.Count, Today);
            }
        }
        return mine;
    }

    private static string NewCode() => Base64Url.EncodeToString(RandomNumberGenerator.GetBytes(16));

    /// <summary>Pictures have no limit of requests, so what can't be a code isn't looked for in the database.</summary>
    private static bool IsCode(string code) => code.Length == 22 && code.All(c => char.IsAsciiLetterOrDigit(c) || c is '-' or '_');

    private Badge Begin(long playerId, Road road, string rank)
    {
        var badge = new Badge(NewCode(), playerId, road, rank);
        badges.Add(badge);
        return badge;
    }

    private BadgeView View(Road road, string rank, Badge? badge, IReadOnlyList<SeenTopic> seen)
    {
        // Its topics as they were then: the roadmap may have more by now.
        if (badge?.EarnedOn is { } day) return new BadgeView(road, rank, day, badge.Topics, badge.Topics, 100, badge.Public ? badge.Code : null);
        var asked = TopicsOf(road, rank).Select(t => t.Id).ToHashSet();
        var mine = seen.Where(t => asked.Contains(t.TopicId)).ToList();
        // Never 100 before it's earned.
        var percent = asked.Count == 0 ? 0 : Math.Min(99, mine.Sum(t => t.Step) * 100 / (asked.Count * Rules.Green));
        return new BadgeView(road, rank, null, mine.Count(t => t.IsGreen), asked.Count, percent, badge is { Public: true } ? badge.Code : null);
    }
}

/// <param name="Percent">Of all repeats it takes: topics take months to be green, this moves within days.</param>
/// <param name="Code">Its address while it's public.</param>
public sealed record BadgeView(Road Road, string Rank, DateOnly? EarnedOn, int Green, int Topics, int Percent, string? Code);

/// <param name="Next">The first day a right answer counts again, counted from 1970 (UTC); none once green.</param>
public sealed record BadgeTopic(string Id, int Step, int? Next);

public sealed record MyBadges(IReadOnlyList<BadgeView> Badges, IReadOnlyList<BadgeTopic> Topics);

public sealed record ShownBadge(long GitHubId, string Name, BadgeView Badge);
