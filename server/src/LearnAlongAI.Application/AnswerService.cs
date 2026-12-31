using LearnAlongAI.Domain;

namespace LearnAlongAI.Application;

/// <summary>
/// The answers given on the editor's cards. The editor says what was clicked;
/// whether it was right, and what it's worth, is decided here.
/// </summary>
public sealed class AnswerService(IAppStore store, ICatalog catalog, BadgeService badges, TimeProvider clock)
{
    /// <summary>How long an answer given without a connection still gets its own day.</summary>
    public const int DaysBack = 7;

    private DateOnly Today => DateOnly.FromDateTime(clock.GetUtcNow().UtcDateTime);

    /// <summary>What it did; none for a question or an option the packs here don't have.</summary>
    public async Task<Moved?> Note(long playerId, CardAnswer answer, CancellationToken stop)
    {
        if (Find(answer.Topic, answer.Question) is not { } question) return null;
        if (answer.Choice < 0 || answer.Choice >= question.Options.Count) return null;
        if (await store.Player(playerId, stop) is not { } player) return null;

        var today = Today;
        var day = Clamp(Rules.Day(answer.Day), today.AddDays(-DaysBack), today);
        var moved = player.Note(answer.Topic, question, answer.Choice, answer.AboutCode, catalog.Times(answer.Topic), day);
        // Badges believe neither the day nor aboutCode: they have the server's own day.
        await badges.Count(playerId, answer.Topic, moved.Right, stop);
        await store.Save(stop);
        return moved;
    }

    /// <summary>Takes in what was learned in an editor before joining there.</summary>
    public async Task BringIn(long playerId, IReadOnlyList<EditorTopic> topics, CancellationToken stop)
    {
        if (await store.Player(playerId, stop) is not { } player) return;

        var today = Today;
        player.BringIn(topics.DistinctBy(t => t.Id).Where(t => catalog.Topic(t.Id) is not null).Select(t => new Learned(
            t.Id,
            Math.Clamp(t.Step, 0, Rules.Green),
            Math.Clamp(t.Level, 0, Rules.Hardest),
            Past(t.Last, today),
            t.Up is { } up ? Past(up, today) : null,
            catalog.Times(t.Id),
            [.. (t.Questions ?? []).DistinctBy(q => q.Id)
                .Select(q => (Asked: q, Question: Find(t.Id, q.Id)))
                .Where(q => q.Question is not null)
                .Select(q => new LearnedQuestion(q.Question!, q.Asked.Known, Past(q.Asked.Day, today)))])));
        await store.Save(stop);
    }

    /// <summary>
    /// Everything they know, as <see cref="BringIn"/> takes it: what they learn in one
    /// editor shows in the others. Questions the packs no longer have are left out.
    /// </summary>
    public async Task<IReadOnlyList<EditorTopic>?> Progress(long playerId, CancellationToken stop)
    {
        if (await store.Player(playerId, stop) is not { } player) return null;
        var answered = player.Answered.ToDictionary(a => a.QuestionId);
        return [.. player.Topics.OrderBy(t => t.TopicId, StringComparer.Ordinal).Select(t => new EditorTopic(
            t.TopicId, t.Step, t.Level, Rules.Since1970(t.Last), t.Up is { } up ? Rules.Since1970(up) : null,
            [.. (catalog.Topic(t.TopicId)?.Questions ?? []).Where(q => answered.ContainsKey(q.Id))
                .Select(q => new EditorQuestion(q.Id, answered[q.Id].Known, Rules.Since1970(answered[q.Id].Day)))]))];
    }

    private Question? Find(string topic, string question) =>
        catalog.Topic(topic)?.Questions.FirstOrDefault(q => q.Id == question);

    private static DateOnly Past(int day, DateOnly today) => Clamp(Rules.Day(day), DateOnly.MinValue, today);

    private static DateOnly Clamp(DateOnly day, DateOnly from, DateOnly to) => day < from ? from : day > to ? to : day;
}

/// <param name="Choice">The option's place in the pack, not on the card.</param>
/// <param name="Day">The day it was answered, counted from 1970 (UTC).</param>
public sealed record CardAnswer(string Topic, string Question, int Choice, bool AboutCode, int Day);

/// <summary>A topic of the editor's progress. Days are counted from 1970 (UTC).</summary>
public sealed record EditorTopic(string Id, int Step, int Level, int Last, int? Up, IReadOnlyList<EditorQuestion>? Questions);

public sealed record EditorQuestion(string Id, bool Known, int Day);
