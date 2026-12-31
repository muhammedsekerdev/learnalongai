namespace LearnAlongAI.Domain;

/// <summary>
/// A question of the bank, as JSON like in the packs. <see cref="Original"/>
/// follows the packs; an <see cref="Edit"/> made here goes over it.
/// </summary>
public sealed class StoredQuestion
{
    private StoredQuestion() { }

    public StoredQuestion(string id, string packId, string topicId, int order, string original) =>
        (Id, PackId, TopicId, Order, Original) = (id, packId, topicId, order, original);

    public string Id { get; private set; } = "";
    public string PackId { get; private set; } = "";
    public string TopicId { get; private set; } = "";

    /// <summary>Its place in its topic.</summary>
    public int Order { get; private set; }

    public string Original { get; private set; } = "";
    public string? Edit { get; private set; }

    /// <summary>Turned off here: nobody gets it.</summary>
    public bool Hidden { get; private set; }

    /// <summary>The packs don't have it any more. Kept only for its edit or its reports.</summary>
    public bool Gone { get; private set; }

    public string Current => Edit ?? Original;
    public bool Served => !Hidden && !Gone;

    /// <summary>The packs were read again.</summary>
    public void Follow(string packId, string topicId, int order, string original) =>
        (PackId, TopicId, Order, Original, Gone) = (packId, topicId, order, original, false);

    public void Leave() => Gone = true;

    public void Change(string? edit, bool hidden) => (Edit, Hidden) = (edit == Original ? null : edit, hidden);
}

/// <summary>What a topic's points are multiplied by, where that isn't its rank's.</summary>
public sealed class TopicWeight
{
    public const int Most = 20;

    private TopicWeight() { }

    public TopicWeight(string topicId, int times) => (TopicId, Times) = (topicId, times);

    public string TopicId { get; private set; } = "";
    public int Times { get; private set; }

    public void Change(int times) => Times = times;
}

/// <summary>Someone says a question is wrong.</summary>
public sealed class Report
{
    public const int LongestNote = 1000;

    /// <summary>How long one is kept after it was closed.</summary>
    public static readonly TimeSpan KeptClosed = TimeSpan.FromDays(90);

    private Report() { }

    public Report(string questionId, string note, string language, long? playerId, DateTimeOffset now) =>
        (QuestionId, Note, Language, PlayerId, SentAt) = (questionId, note, language, playerId, now);

    public int Id { get; private set; }
    public string QuestionId { get; private set; } = "";
    public string Note { get; private set; } = "";

    /// <summary>The language it was shown in: "tr" or "en".</summary>
    public string Language { get; private set; } = "";

    /// <summary>Who sent it, when they are in the ranking.</summary>
    public long? PlayerId { get; private set; }

    public DateTimeOffset SentAt { get; private set; }
    public DateTimeOffset? ClosedAt { get; private set; }

    public void Close(DateTimeOffset now) => ClosedAt ??= now;
}
