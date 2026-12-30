using Dojo.Domain;

namespace Dojo.Tests;

/// <summary>The same cases as the extension's own tests (extension/engine/src/progress.rs).</summary>
public class RulesTests
{
    private static readonly DateOnly Start = new(2027, 1, 1);
    private static readonly Both Text = new("", "");
    private static readonly Topic Linq = new("linq", Text, [], [.. Enumerable.Range(0, 12).Select(n => Q($"q{n}", 1 + n / 3))]);

    private static Question Q(string id, int level) => new(id, level, Text, null, [Text, Text, Text], 0, Text);

    private static Moved Answer(Player player, Question question, bool right, DateOnly today)
    {
        player.Ask(Linq, question, [2, 0, 1]);
        return player.AnswerOpen(question, right ? 1 : 0, 1, today);
    }

    [Fact]
    public void Points_double_and_stop_at_64() =>
        Assert.Equal([0, 1, 2, 4, 8, 16, 32, 64, 64], Enumerable.Range(0, 9).Select(Rules.Points));

    [Fact]
    public void Seven_repeats_take_127_days()
    {
        var player = new Player(1, "a", default);
        var days = new List<int>();
        for (var day = 0; player.Progress("linq")?.IsGreen != true; day++)
        {
            if (Chooser.Next([Linq], player, Start.AddDays(day)) is not { } next) continue;
            Answer(player, next.Question, true, Start.AddDays(day));
            days.Add(day);
        }
        Assert.Equal([0, 1, 3, 7, 15, 31, 63, 127], days);
        Assert.Null(player.Progress("linq")!.Due);
        Assert.Null(Chooser.Next([Linq], player, Start.AddDays(1000)));
    }

    [Fact]
    public void A_wrong_answer_goes_one_step_back_and_takes_its_points()
    {
        var player = new Player(1, "a", default);
        var today = Start;
        for (var n = 0; n < 4; n++)
        {
            Answer(player, Linq.Questions[n], true, today);
            today = player.Progress("linq")!.Due!.Value;
        }
        Assert.Equal(new Moved(false, 4, 3, -4), Answer(player, Linq.Questions[4], false, today));
        Assert.Equal(today.AddDays(4), player.Progress("linq")!.Due);
    }

    [Fact]
    public void The_first_step_is_the_floor_and_a_topic_not_begun_stays_so()
    {
        var player = new Player(1, "a", default);
        Assert.Equal(new Moved(false, 0, 0, 0), Answer(player, Linq.Questions[0], false, Start));
        Answer(player, Linq.Questions[1], true, Start);
        Assert.Equal(new Moved(false, 1, 1, 0), Answer(player, Linq.Questions[2], false, Start.AddDays(1)));
    }

    [Fact]
    public void Nothing_is_asked_before_its_day()
    {
        var player = new Player(1, "a", default);
        Answer(player, Linq.Questions[0], true, Start);
        Assert.Null(Chooser.Next([Linq], player, Start));
        Assert.NotNull(Chooser.Next([Linq], player, Start.AddDays(1)));
    }

    [Fact]
    public void Harder_levels_open_one_by_one()
    {
        var player = new Player(1, "a", default);
        Assert.Equal(1, Chooser.Next([Linq], player, Start)!.Value.Question.Level);
        var other = new Topic("other", Text, [], [Q("o1", 1)]);
        Answer(player, Linq.Questions[0], true, Start);
        Assert.Equal("other", Chooser.Next([Linq, other], player, Start)!.Value.Topic.Id);
    }
}
