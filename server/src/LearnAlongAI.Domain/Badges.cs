namespace LearnAlongAI.Domain;

/// <summary>
/// How far a player is in a topic by what this server saw itself: the ground
/// for badges. <see cref="TopicProgress"/> can't be that, as editors send it
/// days and whole steps. Here the only clock is the server's.
/// </summary>
public sealed class SeenTopic
{
    private SeenTopic() { }

    public SeenTopic(long playerId, string topicId)
    {
        PlayerId = playerId;
        TopicId = topicId;
    }

    public long PlayerId { get; private set; }
    public string TopicId { get; private set; } = "";

    /// <summary>As in <see cref="TopicProgress.Step"/>: 0 not begun, <see cref="Rules.Green"/> green for good.</summary>
    public int Step { get; private set; }

    /// <summary>The server's day of the answer the next wait counts from.</summary>
    public DateOnly? Last { get; private set; }

    public bool IsGreen => Step >= Rules.Green;

    /// <summary>The first day a right answer counts again; none before the first answer and once green.</summary>
    public DateOnly? Next => IsGreen ? null : Last?.AddDays(Step == 0 ? 1 : Rules.DaysUntilRepeat(Step));

    /// <summary>
    /// Right: a step up, but only for the first answer or a repeat that's due,
    /// whatever the question was asked for. Wrong: a step back and the wait
    /// begins again. One move a day: more answers that day change nothing.
    /// </summary>
    public void Answer(bool right, DateOnly today)
    {
        if (IsGreen || Last >= today) return;
        if (right)
        {
            if (Next > today) return;
            Step++;
        }
        else
        {
            Step = Math.Max(Step - 1, Math.Min(Step, 1));
        }
        Last = today;
    }
}

/// <summary>A roadmap a badge is for, with its language if it has them.</summary>
public sealed record Road(string Track, string? Language, Both Title);

/// <summary>
/// A player's badge for one rank of a roadmap. It's there once they earned it
/// or asked to show how far they are. Nobody else sees it until they say so.
/// </summary>
public sealed class Badge
{
    private Badge() { }

    /// <param name="code">Its address: random, so it tells nobody whose it is.</param>
    public Badge(string code, long playerId, Road road, string rank)
    {
        Code = code;
        PlayerId = playerId;
        Track = road.Track;
        Language = road.Language ?? "";
        Rank = rank;
    }

    public string Code { get; private set; } = "";
    public long PlayerId { get; private set; }
    public string Track { get; private set; } = "";

    /// <summary>Empty for a roadmap without languages.</summary>
    public string Language { get; private set; } = "";

    public string Rank { get; private set; } = "";

    /// <summary>The server's day it was earned; none on the way.</summary>
    public DateOnly? EarnedOn { get; private set; }

    /// <summary>How many topics it took.</summary>
    public int Topics { get; private set; }

    public bool Public { get; private set; }

    public bool IsFor(Road road, string rank) => Track == road.Track && Language == (road.Language ?? "") && Rank == rank;

    /// <summary>For good, also when the roadmap gets more topics later.</summary>
    public void Earn(int topics, DateOnly today)
    {
        if (EarnedOn is not null) return;
        (Topics, EarnedOn) = (topics, today);
    }

    public void Show() => Public = true;
    public void Hide() => Public = false;
}
