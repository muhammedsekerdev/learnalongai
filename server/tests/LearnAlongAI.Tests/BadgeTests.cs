using System.Net;
using System.Net.Http.Json;
using System.Text.Json;
using System.Text.RegularExpressions;
using System.Xml.Linq;
using LearnAlongAI.Application;
using LearnAlongAI.Domain;
using Microsoft.Extensions.DependencyInjection;

namespace LearnAlongAI.Tests;

/// <summary>What a badge counts, by days alone.</summary>
public class SeenTopicTests
{
    private static readonly DateOnly Start = new(2027, 1, 1);

    /// <summary>Days before each answer: none before the first, then 1, 2, 4 and so on.</summary>
    internal static readonly int[] Waits = [0, .. Enumerable.Range(1, Rules.Repeats).Select(Rules.DaysUntilRepeat)];

    [Fact]
    public void Green_takes_every_repeat_at_its_time()
    {
        var topic = new SeenTopic(1, "t");
        var day = Start;
        topic.Answer(true, day);
        while (!topic.IsGreen)
        {
            // Every day, but only the due ones count.
            day = day.AddDays(1);
            topic.Answer(true, day);
        }
        Assert.Equal(Waits.Sum(), day.DayNumber - Start.DayNumber);
        topic.Answer(false, day.AddDays(1));
        Assert.True(topic.IsGreen);
        Assert.Null(topic.Next);
    }

    [Fact]
    public void A_day_moves_a_topic_once()
    {
        var topic = new SeenTopic(1, "t");
        for (var n = 0; n < 20; n++) topic.Answer(true, Start);
        Assert.Equal(1, topic.Step);
        // Wrong first: the right ones after it that day don't make up for it.
        topic.Answer(true, Start.AddDays(1));
        topic.Answer(false, Start.AddDays(3));
        topic.Answer(true, Start.AddDays(3));
        Assert.Equal((1, Start.AddDays(4)), (topic.Step, topic.Next));
        // Nor does an earlier day.
        topic.Answer(true, Start.AddDays(2));
        Assert.Equal(1, topic.Step);
    }

    [Fact]
    public void A_wrong_first_answer_waits_for_the_next_day()
    {
        var topic = new SeenTopic(1, "t");
        topic.Answer(false, Start);
        topic.Answer(true, Start);
        Assert.Equal((0, Start.AddDays(1)), (topic.Step, topic.Next));
        topic.Answer(true, Start.AddDays(1));
        Assert.Equal(1, topic.Step);
    }
}

public class BadgeTests(Server server) : ServerTest(server)
{
    // The shortest one: an answer a topic must stay below the limit of 120 requests a minute.
    private const string Track = "software-architect";
    private const string Address = $"/me/badges/{Track}/junior";

    private IReadOnlyList<Topic> Topics => Server.Services.GetRequiredService<ICatalog>().TopicsOf([new Roadmap(Track, null, "junior")]);

    private Task<HttpResponseMessage> Send(HttpClient editor, Topic topic, int at, bool aboutCode = false, int daysAgo = 0)
    {
        var question = topic.Questions[at % topic.Questions.Count];
        return editor.PostAsJsonAsync("/answers", new { topic = topic.Id, question = question.Id, choice = question.Answer, aboutCode, day = Today - daysAgo });
    }

    private static async Task<JsonElement> Show(HttpClient editor, string address = Address)
    {
        var answer = await editor.PutAsync(address, null);
        Assert.Equal(HttpStatusCode.OK, answer.StatusCode);
        return await answer.Content.ReadFromJsonAsync<JsonElement>();
    }

    private static string PageOf(JsonElement badge) => new Uri(badge.GetProperty("page").GetString()!).AbsolutePath;
    private static bool IsEarned(JsonElement badge) => badge.GetProperty("earnedOn").ValueKind != JsonValueKind.Null;

    private static async Task<int> StepOf(HttpClient editor, string topic) =>
        (await editor.GetFromJsonAsync<JsonElement>("/me/badges")).GetProperty("topics").EnumerateArray()
        .SingleOrDefault(t => t.GetProperty("id").GetString() == topic) is { ValueKind: JsonValueKind.Object } found ? found.GetProperty("step").GetInt32() : 0;

    /// <summary>Shown, it must say in the picture and on its page that it isn't earned.</summary>
    private async Task IsOnlyOnTheWay(HttpClient editor)
    {
        var badge = await Show(editor);
        Assert.False(IsEarned(badge));
        var anyone = Server.CreateClient();
        foreach (var query in new[] { "?lang=tr", "?lang=en", "?lang=tr&size=small", "?lang=en&theme=light&size=small" })
        {
            var picture = await anyone.GetStringAsync($"{PageOf(badge)}.svg{query}");
            Assert.Contains(query.Contains("tr") ? "Junior yolunda" : "On the way to Junior", picture);
            Assert.DoesNotContain("Doğrulandı", picture);
            Assert.DoesNotContain("Verified", picture);
        }
        var page = await anyone.GetStringAsync(PageOf(badge));
        Assert.Contains("Henüz kazanılmadı", page);
        Assert.DoesNotContain("Alındığı tarih", page);
    }

    [Fact]
    public async Task Repeats_on_the_servers_days_earn_it_and_only_its_player_shows_it()
    {
        var editor = await SignIn(50, "ada");
        foreach (var (wait, at) in SeenTopicTests.Waits.Select((wait, at) => (wait, at)))
        {
            Server.Clock.Advance(TimeSpan.FromDays(wait));
            foreach (var topic in Topics) Assert.Equal(HttpStatusCode.OK, (await Send(editor, topic, at)).StatusCode);
        }

        // Earned, but nobody else sees it yet.
        var mine = (await editor.GetFromJsonAsync<JsonElement>("/me/badges")).GetProperty("badges").EnumerateArray().ToList();
        var earned = Assert.Single(mine, IsEarned);
        Assert.Equal((Track, "junior", false), (earned.GetProperty("track").GetString(), earned.GetProperty("rank").GetString(), earned.GetProperty("public").GetBoolean()));
        Assert.Equal(JsonValueKind.Null, earned.GetProperty("page").ValueKind);

        var badge = await Show(editor);
        var (page, anyone) = (PageOf(badge), Server.CreateClient());
        Assert.Matches("^/b/[A-Za-z0-9_-]{22}$", page);
        Assert.StartsWith("""<a href="http://localhost/b/""", badge.GetProperty("markdown").GetProperty("tr").GetString());
        var picture = await anyone.GetAsync($"{page}.svg?lang=tr");
        Assert.Equal("image/svg+xml", picture.Content.Headers.ContentType!.MediaType);
        Assert.Equal("no-cache", picture.Headers.CacheControl!.ToString());
        var svg = await picture.Content.ReadAsStringAsync();
        Assert.Contains("Doğrulandı", svg);
        Assert.Contains("Yazılım Mimarı", svg);
        Assert.Contains("@ada", svg);
        var words = await anyone.GetStringAsync(page);
        Assert.Contains("@ada", words);
        Assert.Contains("avatars.githubusercontent.com/u/50", words);
        Assert.Contains($"en az {SeenTopicTests.Waits.Sum()} günde", words);
        Assert.Contains("cevaplara bakılıp bakılmadığını bilemeyiz", words);

        // A new name at GitHub shows at the next sign-in; the badge stays with the account.
        await SignIn(50, "ada-new");
        Assert.Contains("@ada-new", await anyone.GetStringAsync($"{page}.svg"));

        // Hidden is the same as never there. Shown again, it has its old address.
        Assert.Equal(HttpStatusCode.NoContent, (await editor.DeleteAsync(Address)).StatusCode);
        await IsGone(anyone, page);
        Assert.Equal(page, PageOf(await Show(editor)));
        Assert.Equal(HttpStatusCode.OK, (await anyone.GetAsync(page)).StatusCode);

        // It goes with the account, and doesn't come back with it.
        Assert.Equal(HttpStatusCode.NoContent, (await editor.DeleteAsync("/me")).StatusCode);
        await IsGone(anyone, page);
        var again = await SignIn(50, "ada");
        Assert.False(IsEarned(await Show(again)));
        await IsGone(anyone, page);
    }

    /// <summary>Without the number each request has of its own.</summary>
    private static async Task<string> Body(HttpResponseMessage answer) =>
        Regex.Replace(await answer.Content.ReadAsStringAsync(), "\"traceId\":\"[^\"]*\"", "");

    [Theory]
    [InlineData("a")]
    [InlineData("AAAAAAAAAAAAAAAAAAAAAAA")]
    [InlineData("AAAAAAAAAAAAAAAAAAAAA%27")]
    [InlineData("%C4%B0AAAAAAAAAAAAAAAAAAAAA")]
    public Task What_cannot_be_a_code_is_the_same_404(string code) => IsGone(Server.CreateClient(), $"/b/{code}");

    private static async Task IsGone(HttpClient anyone, string page)
    {
        const string never = "/b/AAAAAAAAAAAAAAAAAAAAAA";
        foreach (var end in new[] { "", ".svg" })
        {
            var (gone, not) = (await anyone.GetAsync(page + end), await anyone.GetAsync(never + end));
            Assert.Equal((HttpStatusCode.NotFound, HttpStatusCode.NotFound), (gone.StatusCode, not.StatusCode));
            Assert.Equal(await Body(not), await Body(gone));
            Assert.Equal(not.Headers.CacheControl?.ToString(), gone.Headers.CacheControl?.ToString());
        }
    }

    [Fact]
    public async Task Progress_sent_by_an_editor_earns_nothing()
    {
        var editor = await SignIn(51, "eve");
        var topics = Topics.Select(t => new { id = t.Id, step = Rules.Green, level = 4, last = Today, up = Today }).ToArray();
        Assert.Equal(HttpStatusCode.NoContent, (await editor.PostAsJsonAsync("/me/progress", new { topics })).StatusCode);
        Assert.True(await Score(editor) > 0);
        await IsOnlyOnTheWay(editor);
        // Nor does one real answer on top of it.
        await Read(Send(editor, Topics[0], 0));
        Assert.Equal(1, await StepOf(editor, Topics[0].Id));
        await IsOnlyOnTheWay(editor);
    }

    [Fact]
    public async Task Back_dated_answers_count_as_one_day()
    {
        var editor = await SignIn(52, "mallory");
        Moved last = null!;
        for (var ago = 7; ago >= 0; ago--) last = await Read(Send(editor, Topics[0], 7 - ago, aboutCode: true, daysAgo: ago));
        // The ranking lets them through; the badge doesn't.
        Assert.Equal(Rules.Green, last.To);
        Assert.Equal(1, await StepOf(editor, Topics[0].Id));
        await IsOnlyOnTheWay(editor);
    }

    [Fact]
    public async Task Repeats_on_one_day_and_early_ones_about_code_do_not_count()
    {
        var editor = await SignIn(53, "bob");
        for (var at = 0; at < 8; at++) await Read(Send(editor, Topics[0], at, aboutCode: true));
        Assert.Equal(1, await StepOf(editor, Topics[0].Id));
        // One a day about code: 8 days in the ranking, but by day 7 a badge has seen only three repeats due.
        for (var at = 1; at < 8; at++)
        {
            Server.Clock.Advance(TimeSpan.FromDays(1));
            await Read(Send(editor, Topics[0], at, aboutCode: true));
        }
        Assert.Equal(4, await StepOf(editor, Topics[0].Id));
        await IsOnlyOnTheWay(editor);
    }

    [Fact]
    public async Task Only_its_player_turns_a_badge_on_and_Ninja_cannot_be_had()
    {
        Assert.Equal(HttpStatusCode.Unauthorized, (await Server.CreateClient().PutAsync(Address, null)).StatusCode);
        Assert.Equal(HttpStatusCode.Unauthorized, (await Server.CreateClient().GetAsync("/me/badges")).StatusCode);
        var editor = await SignIn(54, "can");
        foreach (var wrong in new[] { $"{Track}/ninja", $"{Track}/boss", "cobol/junior", "backend/junior", "backend/junior?language=cobol" })
            Assert.Equal(HttpStatusCode.NotFound, (await editor.PutAsync($"/me/badges/{wrong}", null)).StatusCode);
        var backend = await Show(editor, "/me/badges/backend/junior?language=dotnet");
        Assert.Equal("Backend Developer · C# / .NET", backend.GetProperty("title").GetProperty("en").GetString());
        // Another player's list has nothing of it.
        var other = await SignIn(55, "dia");
        Assert.DoesNotContain((await other.GetFromJsonAsync<JsonElement>("/me/badges")).GetProperty("badges").EnumerateArray(), b => b.GetProperty("public").GetBoolean());
    }

    [Fact]
    public async Task A_name_cannot_put_anything_into_the_picture_or_the_page()
    {
        var editor = await SignIn(56, "<script>'\"");
        var page = PageOf(await Show(editor));
        var anyone = Server.CreateClient();
        foreach (var query in new[] { "", "?size=small", "?lang=%3Cscript%3E&theme=%22" })
        {
            var names = XDocument.Parse(await anyone.GetStringAsync($"{page}.svg{query}")).Descendants().Select(e => e.Name.LocalName).ToHashSet();
            Assert.Empty(names.Except(["svg", "title", "rect", "path", "text"]));
        }
        Assert.DoesNotContain("<script>'", await anyone.GetStringAsync(page));
    }
}
