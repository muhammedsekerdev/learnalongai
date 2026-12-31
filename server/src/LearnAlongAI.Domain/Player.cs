namespace LearnAlongAI.Domain;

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

    public void Rename(string name) => Name = name;

    public TopicProgress? Progress(string topic) => _topics.Find(t => t.TopicId == topic);

    public AnsweredQuestion? Answer(string question) => _answered.Find(a => a.QuestionId == question);

    /// <summary>
    /// Notes the answer to a card. A question counts once a day, so an answer
    /// that arrives twice changes nothing the second time.
    /// </summary>
    /// <param name="aboutCode">It was asked about the code being written, so it needn't be due.</param>
    /// <param name="day">The day it was answered.</param>
    public Moved Note(string topicId, Question question, int choice, bool aboutCode, int times, DateOnly day)
    {
        var right = choice == question.Answer;
        var topic = Progress(topicId);
        var answered = Answer(question.Id);
        if (answered?.Day >= day)
        {
            var step = topic?.Step ?? 0;
            return new Moved(right, step, step, 0);
        }

        topic ??= Begin(topicId);
        var (from, before) = (topic.Step, topic.Points);
        topic.Answer(right, question.Level, aboutCode, times, day);
        (answered ?? Begin(question)).Note(right, day);
        return new Moved(right, from, topic.Step, topic.Points - before);
    }

    /// <summary>
    /// Takes in what was learned in an editor before joining there. In each topic
    /// what's further stays, so the same thing taken in again changes nothing.
    /// </summary>
    public void BringIn(IEnumerable<Learned> learned)
    {
        foreach (var one in learned)
        {
            var topic = Progress(one.TopicId) ?? Begin(one.TopicId);
            if ((one.Step, one.Last).CompareTo((topic.Step, topic.Last)) > 0) topic.TakeOver(one);
            foreach (var (question, known, day) in one.Questions)
            {
                var answered = Answer(question.Id);
                if (answered is null || answered.Day < day) (answered ?? Begin(question)).Note(known, day);
            }
        }
    }

    private TopicProgress Begin(string topicId)
    {
        var topic = new TopicProgress(Id, topicId);
        _topics.Add(topic);
        return topic;
    }

    private AnsweredQuestion Begin(Question question)
    {
        var answered = new AnsweredQuestion(Id, question.Id);
        _answered.Add(answered);
        return answered;
    }
}

/// <summary>What an answer did to its topic.</summary>
public sealed record Moved(bool Right, int From, int To, int Points);

/// <summary>A topic as the editor had it before its user joined.</summary>
public sealed record Learned(string TopicId, int Step, int Level, DateOnly Last, DateOnly? Up, int Times, IReadOnlyList<LearnedQuestion> Questions);

public sealed record LearnedQuestion(Question Question, bool Known, DateOnly Day);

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

    /// <summary>0 not begun, 1 to 6 waiting for that repeat, 7 green for good.</summary>
    public int Step { get; private set; }

    /// <summary>The highest level answered right.</summary>
    public int Level { get; private set; }

    /// <summary>The day the wait for the next repeat counts from.</summary>
    public DateOnly Last { get; private set; }

    /// <summary>The day it last went a step up: one a day at most.</summary>
    public DateOnly? Up { get; private set; }

    /// <summary>Kept with the step, so the database can add up and sort scores.</summary>
    public int Points { get; private set; }

    public bool IsGreen => Step >= Rules.Green;

    /// <summary>The day of the next repeat; none before the first right answer and once green.</summary>
    public DateOnly? Due => Step is >= 1 and <= Rules.Repeats ? Last.AddDays(Rules.DaysUntilRepeat(Step)) : null;

    public bool IsDue(DateOnly today) => Due <= today;

    /// <summary>Counts the points again, for when a topic's rank changed in the packs.</summary>
    public void Recount(int times) => Points = Rules.Points(Step) * times;

    /// <summary>
    /// Right: one step up when it's the topic's first, its repeat is due or it
    /// was about the code being written, once a day; otherwise the step stays.
    /// Wrong: one step back, never below the first.
    /// </summary>
    internal void Answer(bool right, int level, bool aboutCode, int times, DateOnly day)
    {
        if (IsGreen) return;
        // Another computer may have sent a later day already: time doesn't go back.
        if (day < Last) day = Last;
        if (right)
        {
            Level = Math.Max(Level, level);
            if (Up != day && (Step == 0 || IsDue(day) || aboutCode))
            {
                Step++;
                Up = Last = day;
            }
        }
        else
        {
            Step = Math.Max(Step - 1, Math.Min(Step, 1));
            Last = day;
        }
        Recount(times);
    }

    internal void TakeOver(Learned learned)
    {
        // The later day it went up: still one step a day, whichever editor it was in.
        var up = Up is null || learned.Up > Up ? learned.Up : Up;
        (Step, Level, Last, Up) = (learned.Step, Math.Max(Level, learned.Level), learned.Last, up);
        Recount(learned.Times);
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

    internal void Note(bool right, DateOnly day)
    {
        Known = right;
        Day = day;
    }
}
