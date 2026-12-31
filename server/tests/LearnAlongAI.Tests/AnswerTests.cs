using System.Net;
using System.Net.Http.Json;
using LearnAlongAI.Application;
using LearnAlongAI.Domain;

namespace LearnAlongAI.Tests;

public class AnswerTests(Server server) : ServerTest(server)
{
    [Fact]
    public async Task Card_answers_count_and_the_server_checks_them()
    {
        var editor = await SignIn(20, "deniz");
        Assert.Equal(new Moved(true, 0, 1, 1), await Read(Answer(editor, 0)));
        Assert.Equal(new Moved(false, 0, 0, 0), await Read(Answer(editor, 1, right: false)));
        // Right, but not due and not about the code being written.
        Server.Clock.Advance(TimeSpan.FromDays(1));
        Assert.Equal(new Moved(true, 1, 2, 1), await Read(Answer(editor, 0, at: 1)));
        Server.Clock.Advance(TimeSpan.FromDays(1));
        Assert.Equal(new Moved(true, 2, 2, 0), await Read(Answer(editor, 0, at: 2)));
        Assert.Equal(new Moved(true, 2, 3, 2), await Read(Answer(editor, 0, at: 3, aboutCode: true)));
        Assert.Equal(4, await Score(editor));

        var unknown = new { topic = DotNet[0].Id, question = "none", choice = 0, aboutCode = true, day = Today };
        Assert.Equal(HttpStatusCode.NotFound, (await editor.PostAsJsonAsync("/answers", unknown)).StatusCode);
        Assert.Equal(HttpStatusCode.BadRequest, (await editor.PostAsJsonAsync("/answers", new { choice = 0 })).StatusCode);
    }

    [Fact]
    public async Task The_same_answer_sent_twice_counts_once()
    {
        var editor = await SignIn(21, "ece");
        var twice = await Task.WhenAll(Answer(editor, 0), Answer(editor, 0));
        Assert.All(twice, a => Assert.Contains(a.StatusCode, new[] { HttpStatusCode.OK, HttpStatusCode.Conflict }));
        Assert.Equal(1, await Score(editor));
        Assert.Equal(new Moved(true, 1, 1, 0), await Read(Answer(editor, 0)));
    }

    [Fact]
    public async Task An_answer_given_offline_keeps_its_day_for_a_week()
    {
        var editor = await SignIn(22, "firat");
        // Three days ago, so its first repeat is due today.
        await Read(Answer(editor, 0, daysAgo: 3));
        Assert.Equal(2, (await Read(Answer(editor, 0, at: 1))).To);
        // Neither the far past nor the future is believed.
        await Read(Answer(editor, 1, daysAgo: 5000));
        await Read(Answer(editor, 1, at: 1, aboutCode: true, daysAgo: -5000));
        Assert.Equal(2, (await Read(Answer(editor, 1, at: 2, aboutCode: true))).To);
    }

    [Fact]
    public async Task What_was_learned_before_joining_is_brought_in_once()
    {
        var editor = await SignIn(23, "gizem");
        await Read(Answer(editor, 0));
        var known = DotNet[1].Questions[0].Id;
        var progress = new
        {
            topics = new object[]
            {
                new { id = DotNet[1].Id, step = 3, level = 1, last = Today, up = Today, questions = new[] { new { id = known, known = true, day = Today } } },
                new { id = DotNet[2].Id, step = 99, level = 9, last = Today + 900, questions = new[] { new { id = "none", known = true, day = 0 } } },
                new { id = "no-such-topic", step = 5, level = 1, last = Today },
            },
        };
        Assert.Equal(HttpStatusCode.NoContent, (await editor.PostAsJsonAsync("/me/progress", progress)).StatusCode);
        Assert.Equal(1 + 4 + 64, await Score(editor));
        Assert.Equal(new Moved(true, 3, 3, 0), await Read(Answer(editor, 1, aboutCode: true)));

        // Again changes nothing.
        Assert.Equal(HttpStatusCode.NoContent, (await editor.PostAsJsonAsync("/me/progress", progress)).StatusCode);
        Assert.Equal(1 + 4 + 64, await Score(editor));

        // Another editor joins, behind in one topic and further in another.
        var other = await SignIn(23, "gizem");
        Assert.Equal(HttpStatusCode.NoContent, (await other.PostAsJsonAsync("/me/progress", new
        {
            topics = new object[]
            {
                new { id = DotNet[1].Id, step = 1, level = 1, last = Today, up = Today },
                new { id = DotNet[3].Id, step = 2, level = 1, last = Today - 1, up = Today - 1 },
            },
        })).StatusCode);
        Assert.Equal(1 + 4 + 64 + 2, await Score(editor));
        Assert.Equal(HttpStatusCode.BadRequest, (await editor.PostAsJsonAsync("/me/progress", new { })).StatusCode);
    }

    [Fact]
    public async Task What_is_learned_in_one_editor_shows_in_another()
    {
        var (kuana, desktop) = (await SignIn(24, "hakan"), await SignIn(24, "hakan"));
        Assert.Empty((await Known(desktop)));
        await Read(Answer(kuana, 0));
        await Read(Answer(kuana, 1, right: false));
        var known = await Known(desktop);
        Assert.Equal(2, known.Count);
        var (first, second) = (known.Single(t => t.Id == DotNet[0].Id), known.Single(t => t.Id == DotNet[1].Id));
        Assert.Equal((1, 1, Today, (int?)Today), (first.Step, first.Level, first.Last, first.Up));
        Assert.Equal(new EditorQuestion(DotNet[0].Questions[0].Id, true, Today), Assert.Single(first.Questions!));
        Assert.Equal((0, (int?)null, false), (second.Step, second.Up, Assert.Single(second.Questions!).Known));

        // It goes on from there.
        Server.Clock.Advance(TimeSpan.FromDays(1));
        await Read(Answer(desktop, 0, at: 1));
        Assert.Equal(2, (await Known(kuana)).Single(t => t.Id == DotNet[0].Id).Step);
        Assert.Equal(HttpStatusCode.Unauthorized, (await Server.CreateClient().GetAsync("/me/progress")).StatusCode);
    }

    private sealed record Progress(List<EditorTopic> Topics);

    private static async Task<List<EditorTopic>> Known(HttpClient editor) => (await editor.GetFromJsonAsync<Progress>("/me/progress"))!.Topics;
}
