using LearnAlongAI.Domain;

namespace LearnAlongAI.Application;

/// <summary>The questions in the database, and what's changed about them here.</summary>
public interface IBankStore
{
    Task<StoredQuestion?> Question(string id, CancellationToken stop);
    Task<Found> Search(QuestionFilter filter, CancellationToken stop);

    Task<TopicWeight?> Weight(string topic, CancellationToken stop);
    void Add(TopicWeight weight);
    void Remove(TopicWeight weight);

    void Add(Report report);
    Task<Report?> Report(int id, CancellationToken stop);
    /// <summary>The JSON of every question that editors get, without the terms.</summary>
    Task<IReadOnlyList<ServedQuestion>> Served(CancellationToken stop);

    Task<IReadOnlyList<Term>> Terms(CancellationToken stop);
    void Add(Term term);
    void Remove(Term term);

    Task<int> OpenReports(CancellationToken stop);
    Task<IReadOnlyList<SentReport>> Reports(bool open, int count, CancellationToken stop);
    Task<IReadOnlyList<Report>> OpenReportsOf(string question, CancellationToken stop);

    /// <summary>Counts everyone's points of a topic again.</summary>
    Task Recount(string topic, int times, CancellationToken stop);

    Task Save(CancellationToken stop);
}

/// <summary>Puts the packs together again from the database.</summary>
public interface IBankReload
{
    Task Reload(CancellationToken stop);
}

/// <summary>A file of the packs as editors download it.</summary>
public sealed record PackFile(byte[] Bytes, string Sha256);

public interface IPackFiles
{
    /// <param name="name">"index" or a pack's id.</param>
    PackFile? File(string name);

    IReadOnlyList<TopicInfo> Topics { get; }
}

public sealed record TopicInfo(string Id, string PackId, Both Title, int Questions, int RankTimes, int Times);

public sealed record QuestionFilter(string? Text, string? Topic, string? Pack, QuestionState? State, int Skip, int Count);

public enum QuestionState { Edited, Hidden, Gone, Reported }

public sealed record Found(int Total, IReadOnlyList<FoundQuestion> Questions);

public sealed record FoundQuestion(StoredQuestion Question, int OpenReports);

public sealed record SentReport(Report Report, string? Player, StoredQuestion? Question);

public sealed record ServedQuestion(string Id, string TopicId, string Json);
