using System.Security.Cryptography;
using Dojo.Domain;

namespace Dojo.Application;

/// <summary>Questions that count for the ranking. The server picks them, checks the answer and keeps the days.</summary>
public sealed class QuizService(IDojoStore store, ICatalog catalog, TimeProvider clock)
{
    private DateOnly Today => DateOnly.FromDateTime(clock.GetUtcNow().UtcDateTime);

    /// <summary>
    /// The open question, or the next one. None when nothing is due and no
    /// topic is left to begin.
    /// </summary>
    /// <param name="off">Topics the player turned off.</param>
    public async Task<AskedQuestion?> Next(long playerId, IReadOnlyList<Roadmap> roadmaps, IReadOnlySet<string> off, CancellationToken stop)
    {
        var player = await store.Player(playerId, stop);
        if (player is null) return null;

        if (player.Open is { } open)
        {
            if (Find(open) is { } still) return Asked(open, still.Topic, still.Question);
            // An update of the packs took it away.
            player.DropOpen();
            await store.Save(stop);
        }

        var topics = catalog.TopicsOf(roadmaps).Where(topic => !off.Contains(topic.Id)).ToList();
        if (Chooser.Next(topics, player, Today) is not { } next) return null;

        var order = Enumerable.Range(0, next.Question.Options.Count).ToArray();
        RandomNumberGenerator.Shuffle(order.AsSpan());
        player.Ask(next.Topic, next.Question, order);
        await store.Save(stop);
        return Asked(player.Open!, next.Topic, next.Question);
    }

    /// <summary>None when that question isn't open (any more), or has no such option.</summary>
    public async Task<AnswerResult?> Answer(long playerId, Guid asked, int choice, CancellationToken stop)
    {
        var player = await store.Player(playerId, stop);
        if (player?.Open is not { } open || open.Id != asked) return null;
        if (choice < 0 || choice >= open.Order.Length || Find(open) is not { } found) return null;

        var rightChoice = Array.IndexOf(open.Order, found.Question.Answer);
        var moved = player.AnswerOpen(found.Question, choice, catalog.Times(open.TopicId), Today);
        await store.Save(stop);

        var due = player.Progress(open.TopicId)!.Due;
        return new AnswerResult(moved.Right, rightChoice, found.Question.Why, found.Topic.Docs, moved.From, moved.To, moved.Points, due);
    }

    private (Topic Topic, Question Question)? Find(OpenQuestion open) =>
        catalog.Topic(open.TopicId) is { } topic
        && topic.Questions.FirstOrDefault(q => q.Id == open.QuestionId) is { } question
        && question.Options.Count == open.Order.Length
            ? (topic, question)
            : null;

    private static AskedQuestion Asked(OpenQuestion open, Topic topic, Question question) =>
        new(open.Id, topic.Id, topic.Title, question.Level, question.Text, question.Code, [.. open.Order.Select(ix => question.Options[ix])]);
}

public sealed record AskedQuestion(Guid Id, string TopicId, Both Topic, int Level, Both Text, string? Code, IReadOnlyList<Both> Options);

/// <param name="Due">The day of the next repeat (UTC); none once the topic is green.</param>
public sealed record AnswerResult(bool Right, int RightChoice, Both Why, IReadOnlyList<string> Docs, int From, int To, int Points, DateOnly? Due);
