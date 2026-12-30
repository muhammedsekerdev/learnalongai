namespace Dojo.Domain;

/// <summary>
/// Picks the next question for the ranking: a repeat that's due, else a topic
/// not begun. Nothing else is asked, so nothing can be repeated for points.
/// The levels open as in extension/engine/src/choose.rs.
/// </summary>
public static class Chooser
{
    private const int Hardest = 4;

    /// <param name="topics">The topics of the player's roadmaps, easier ranks first.</param>
    public static (Topic Topic, Question Question)? Next(IReadOnlyList<Topic> topics, Player player, DateOnly today)
    {
        var band = Band(topics, player);

        var due = topics
            .Select(topic => (topic, progress: player.Progress(topic.Id)))
            .Where(t => t.progress?.IsDue(today) == true)
            .OrderBy(t => t.progress!.Due);
        foreach (var (topic, _) in due)
        {
            if ((Fresh(topic, player, band, today) ?? Oldest(topic, player, today)) is { } question)
                return (topic, question);
        }

        return topics
            .Where(topic => (player.Progress(topic.Id)?.Step ?? 0) == 0)
            .Select(topic => (topic, question: Fresh(topic, player, band, today)))
            .Where(t => t.question is not null)
            .OrderBy(t => t.question!.Level)
            .Select(t => ((Topic, Question)?)(t.topic, t.question!))
            .FirstOrDefault();
    }

    /// <summary>Middle questions wait until no simple one is left, hard ones until no middle one is.</summary>
    private static int Band(IReadOnlyList<Topic> topics, Player player)
    {
        var left = topics
            .Where(topic => player.Progress(topic.Id)?.IsGreen != true)
            .SelectMany(topic => topic.Questions)
            .Where(question => !Knows(player, question))
            .Select(question => question.Level);
        return Math.Max(left.DefaultIfEmpty(Hardest).Min(), 2);
    }

    /// <summary>The simplest open question not known yet, not one asked today.</summary>
    private static Question? Fresh(Topic topic, Player player, int band, DateOnly today)
    {
        var known = player.Progress(topic.Id)?.Level ?? 0;
        var open = topic.Questions.Select(q => q.Level).Where(level => level > known).DefaultIfEmpty(Hardest).Min();
        return topic.Questions
            .Where(q => q.Level <= Math.Min(open, band) && !Knows(player, q) && player.Answer(q.Id)?.Day != today)
            .MinBy(q => q.Level);
    }

    /// <summary>The question asked longest ago, never one from today.</summary>
    private static Question? Oldest(Topic topic, Player player, DateOnly today) =>
        topic.Questions
            .Where(q => player.Answer(q.Id)?.Day < today)
            .MinBy(q => player.Answer(q.Id)!.Day);

    private static bool Knows(Player player, Question question) => player.Answer(question.Id)?.Known == true;
}
