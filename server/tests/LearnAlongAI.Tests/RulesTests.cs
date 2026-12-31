using LearnAlongAI.Domain;

namespace LearnAlongAI.Tests;

/// <summary>The same cases as the extension's own tests (extension/engine/src/progress.rs).</summary>
public class RulesTests
{
    private static readonly DateOnly Start = new(2027, 1, 1);
    private static readonly Both Text = new("", "");

    private static Question Q(string id, int level = 1) => new(id, level, [Text, Text, Text], 0);

    private static Player Someone() => new(1, "a", default);

    private static Moved Answer(Player player, string question, bool right, DateOnly day, bool aboutCode = false) =>
        player.Note("linq", Q(question), right ? 0 : 1, aboutCode, 1, day);

    private static Player At(int step, DateOnly last)
    {
        var player = Someone();
        player.BringIn([new Learned("linq", step, 2, last, null, 1, [])]);
        return player;
    }

    [Fact]
    public void Points_double_and_stop_at_64() =>
        Assert.Equal([0, 1, 2, 4, 8, 16, 32, 64, 64], Enumerable.Range(0, 9).Select(Rules.Points));

    [Fact]
    public void Seven_repeats_take_127_days()
    {
        var player = Someone();
        var days = new List<int>();
        for (var day = 0; player.Progress("linq")?.IsGreen != true; day++)
        {
            var today = Start.AddDays(day);
            if (player.Progress("linq") is { } topic && !topic.IsDue(today)) continue;
            Answer(player, $"q{day}", true, today);
            days.Add(day);
        }
        Assert.Equal([0, 1, 3, 7, 15, 31, 63, 127], days);
        Assert.Null(player.Progress("linq")!.Due);
        Assert.Equal(new Moved(false, 8, 8, 0), Answer(player, "last", false, Start.AddDays(500)));
    }

    [Fact]
    public void A_wrong_answer_goes_one_step_back_and_takes_its_points()
    {
        var player = At(7, Start);
        var today = Start.AddDays(64);
        Assert.Equal(new Moved(false, 7, 6, -32), Answer(player, "q", false, today));
        Assert.Equal(today.AddDays(32), player.Progress("linq")!.Due);
        Assert.Equal(new Moved(true, 6, 7, 32), Answer(player, "q", true, today.AddDays(32)));
    }

    [Fact]
    public void The_first_step_is_the_floor_and_a_topic_not_begun_stays_so()
    {
        Assert.Equal(new Moved(false, 0, 0, 0), Answer(Someone(), "q", false, Start));
        Assert.Equal(new Moved(false, 1, 1, 0), Answer(At(1, Start), "q", false, Start.AddDays(1)));
    }

    [Fact]
    public void Code_moves_a_topic_early_but_once_a_day()
    {
        var player = At(3, Start);
        var next = Start.AddDays(1);
        Assert.Equal(new Moved(true, 3, 4, 4), Answer(player, "a", true, next, aboutCode: true));
        Assert.Equal(next.AddDays(8), player.Progress("linq")!.Due);
        Assert.Equal(new Moved(true, 4, 4, 0), Answer(player, "b", true, next, aboutCode: true));
        Assert.Equal(new Moved(true, 4, 5, 8), Answer(player, "c", true, next.AddDays(1), aboutCode: true));
        // Asked for no such reason, it's known and the wait goes on.
        Assert.Equal(new Moved(true, 5, 5, 0), Answer(player, "d", true, next.AddDays(2)));
        Assert.Equal(next.AddDays(1 + 16), player.Progress("linq")!.Due);
    }

    [Fact]
    public void The_same_answer_twice_counts_once()
    {
        var player = At(3, Start);
        var next = Start.AddDays(1);
        Assert.Equal(new Moved(false, 3, 2, -2), Answer(player, "a", false, next));
        Assert.Equal(new Moved(false, 2, 2, 0), Answer(player, "a", false, next));
        // Nor does trying another option until it's right.
        Assert.Equal(new Moved(true, 2, 2, 0), Answer(player, "a", true, next, aboutCode: true));
        Assert.False(player.Answer("a")!.Known);
    }

    [Fact]
    public void Time_does_not_go_back()
    {
        var player = Someone();
        Answer(player, "a", true, Start.AddDays(5));
        Assert.Equal(new Moved(true, 1, 1, 0), Answer(player, "b", true, Start, aboutCode: true));
        Assert.Equal(Start.AddDays(5), player.Progress("linq")!.Last);
    }

    [Fact]
    public void What_was_learned_before_comes_in_once_and_never_lowers_a_topic()
    {
        var player = Someone();
        Answer(player, "a", true, Start);
        player.Note("sql", Q("s"), 0, false, 2, Start);
        player.Note("sql", Q("t"), 0, true, 2, Start.AddDays(1));
        player.BringIn([
            new Learned("linq", 3, 2, Start.AddDays(-1), Start.AddDays(-1), 1, [new(Q("a"), false, Start.AddDays(-1)), new(Q("b"), true, Start)]),
            new Learned("sql", 1, 1, Start, Start, 2, []),
        ]);
        Assert.Equal((3, 4), (player.Progress("linq")!.Step, player.Progress("linq")!.Points));
        Assert.Equal((2, 4), (player.Progress("sql")!.Step, player.Progress("sql")!.Points));
        Assert.True(player.Answer("a")!.Known);
        Assert.True(player.Answer("b")!.Known);

        // Another editor: behind in one topic, further in the other.
        player.BringIn([
            new Learned("linq", 2, 3, Start.AddDays(1), Start.AddDays(1), 1, []),
            new Learned("sql", 4, 1, Start.AddDays(-2), Start.AddDays(-2), 2, []),
        ]);
        Assert.Equal((3, 4), (player.Progress("linq")!.Step, player.Progress("linq")!.Points));
        Assert.Equal((4, 16), (player.Progress("sql")!.Step, player.Progress("sql")!.Points));
        Assert.Equal(Start.AddDays(1), player.Progress("sql")!.Up);
    }

    [Fact]
    public void Days_are_counted_from_1970() => Assert.Equal(new DateOnly(2026, 12, 31), Rules.Day(20818));
}
