namespace Dojo.Domain;

/// <summary>Someone in the ranking. Their GitHub id is who they are; the name can change.</summary>
public sealed class Player
{
    private readonly List<TopicProgress> _topics = [];
    private readonly List<AnsweredQuestion> _answered = [];

    private Player() { }

    public Player(long id, string name, DateTimeOffset now)
    {
        Id = id;
        Name = name;
        JoinedAt = now;
    }

    public long Id { get; private set; }
    public string Name { get; private set; } = "";
    public DateTimeOffset JoinedAt { get; private set; }
    public IReadOnlyCollection<TopicProgress> Topics => _topics;
    public IReadOnlyCollection<AnsweredQuestion> Answered => _answered;

    /// <summary>The question waiting for an answer: one at a time, so nobody can ask on until an easy one comes.</summary>
    public OpenQuestion? Open { get; private set; }

    public void Rename(string name) => Name = name;

    public TopicProgress? Progress(string topic) => _topics.Find(t => t.TopicId == topic);

    public AnsweredQuestion? Answer(string question) => _answered.Find(a => a.QuestionId == question);

    public void Ask(Topic topic, Question question, IReadOnlyList<int> order) =>
        Open = new OpenQuestion(Id, topic.Id, question.Id, order);

    public void DropOpen() => Open = null;

    /// <summary>
    /// Answers the open question: one step up when right, one back when wrong,
    /// never below the first. Only first questions and due repeats are ever
    /// asked, so every answer counts.
    /// </summary>
    public Moved AnswerOpen(Question question, int choice, int times, DateOnly today)
    {
        var open = Open ?? throw new InvalidOperationException("No question is open.");
        var right = open.Order[choice] == question.Answer;

        var topic = Progress(open.TopicId);
        if (topic is null)
        {
            topic = new TopicProgress(Id, open.TopicId);
            _topics.Add(topic);
        }

        var (from, before) = (topic.Step, topic.Points);
        topic.Answer(right, question.Level, times, today);

        var answered = Answer(question.Id);
        if (answered is null)
        {
            answered = new AnsweredQuestion(Id, question.Id);
            _answered.Add(answered);
        }
        answered.Note(right, today);

        Open = null;
        return new Moved(right, from, topic.Step, topic.Points - before);
    }
}

/// <summary>What an answer did to its topic.</summary>
public sealed record Moved(bool Right, int From, int To, int Points);

/// <summary>How far a player is in one topic.</summary>
public sealed class TopicProgress
{
    private TopicProgress() { }

    internal TopicProgress(long playerId, string topicId)
    {
        PlayerId = playerId;
        TopicId = topicId;
    }

    public long PlayerId { get; private set; }
    public string TopicId { get; private set; } = "";

    /// <summary>0 not begun, 1 to 7 waiting for that repeat, 8 green for good.</summary>
    public int Step { get; private set; }

    /// <summary>The highest level answered right, which opens the next one.</summary>
    public int Level { get; private set; }

    /// <summary>The day the wait for the next repeat counts from.</summary>
    public DateOnly Last { get; private set; }

    /// <summary>Kept with the step, so the database can add up and sort scores.</summary>
    public int Points { get; private set; }

    public bool IsGreen => Step >= Rules.Green;

    /// <summary>The day of the next repeat; none before the first right answer and once green.</summary>
    public DateOnly? Due => Step is >= 1 and <= Rules.Repeats ? Last.AddDays(Rules.DaysUntilRepeat(Step)) : null;

    public bool IsDue(DateOnly today) => Due <= today;

    /// <summary>Counts the points again, for when a topic's rank changed in the packs.</summary>
    public void Recount(int times) => Points = Rules.Points(Step) * times;

    internal void Answer(bool right, int level, int times, DateOnly today)
    {
        if (right)
        {
            Step = Math.Min(Step + 1, Rules.Green);
            Level = Math.Max(Level, level);
        }
        else if (Step > 0)
        {
            Step = Math.Max(Step - 1, 1);
        }
        Last = today;
        Recount(times);
    }
}

/// <summary>A question a player answered, and how it went the last time.</summary>
public sealed class AnsweredQuestion
{
    private AnsweredQuestion() { }

    internal AnsweredQuestion(long playerId, string questionId)
    {
        PlayerId = playerId;
        QuestionId = questionId;
    }

    public long PlayerId { get; private set; }
    public string QuestionId { get; private set; } = "";
    public bool Known { get; private set; }
    public DateOnly Day { get; private set; }

    internal void Note(bool right, DateOnly today)
    {
        Known = right;
        Day = today;
    }
}

/// <summary>A question asked and not answered yet, with its options in the order shown.</summary>
public sealed class OpenQuestion
{
    private OpenQuestion() { }

    internal OpenQuestion(long playerId, string topicId, string questionId, IReadOnlyList<int> order)
    {
        PlayerId = playerId;
        TopicId = topicId;
        QuestionId = questionId;
        Order = [.. order];
        Id = Guid.NewGuid();
    }

    public long PlayerId { get; private set; }
    public Guid Id { get; private set; }
    public string TopicId { get; private set; } = "";
    public string QuestionId { get; private set; } = "";
    public int[] Order { get; private set; } = [];
}
