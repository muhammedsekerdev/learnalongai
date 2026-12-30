using System.Net;
using System.Net.Http.Headers;
using System.Net.Http.Json;
using System.Text.Json;
using Dojo.Application;
using Dojo.Infrastructure.Packs;
using Microsoft.AspNetCore.Mvc.Testing;

namespace Dojo.Tests;

public class ServerTests(Server server) : IClassFixture<Server>
{
    private static readonly object DotNet = new { roadmaps = new[] { new { track = "dotnet", rank = "junior" } } };

    private sealed record Started(string Id, string Secret, string Code, string Url);
    private sealed record SignedIn(string Key, string Name);

    private HttpClient Browser() => server.CreateClient(new WebApplicationFactoryClientOptions { AllowAutoRedirect = false });

    private static async Task<Started> Start(HttpClient client) =>
        (await (await client.PostAsync("/sign-in", null)).Content.ReadFromJsonAsync<Started>())!;

    private static Task<HttpResponseMessage> Press(HttpClient browser, string id, string answer) =>
        browser.PostAsync($"/sign-in/{id}/answer", new FormUrlEncodedContent([new("answer", answer)]));

    private static Task<HttpResponseMessage> Fetch(HttpClient editor, Started started, string? secret = null) =>
        editor.PostAsJsonAsync($"/sign-in/{started.Id}/session", new { secret = secret ?? started.Secret });

    /// <summary>An editor signed in as this GitHub user.</summary>
    private async Task<HttpClient> SignIn(long id, string name)
    {
        var (editor, browser) = (server.CreateClient(), Browser());
        var started = await Start(editor);
        await browser.GetAsync($"/sign-in/{started.Id}");
        await browser.GetAsync($"/sign-in/github?state={started.Id}&code={id}:{name}");
        await Press(browser, started.Id, "yes");
        var session = await (await Fetch(editor, started)).Content.ReadFromJsonAsync<SignedIn>();
        Assert.Equal(name, session!.Name);
        editor.DefaultRequestHeaders.Authorization = new AuthenticationHeaderValue("Bearer", session.Key);
        return editor;
    }

    private static async Task<AskedQuestion> Next(HttpClient editor)
    {
        var answer = await editor.PostAsJsonAsync("/questions/next", DotNet);
        Assert.Equal(HttpStatusCode.OK, answer.StatusCode);
        return (await answer.Content.ReadFromJsonAsync<AskedQuestion>())!;
    }

    private static Task<HttpResponseMessage> Answer(HttpClient editor, Guid id, int choice) =>
        editor.PostAsJsonAsync($"/questions/{id}/answer", new { choice });

    /// <summary>Which option is right, as someone who read the packs would know.</summary>
    private static int Right(AskedQuestion asked)
    {
        var folder = new DirectoryInfo(AppContext.BaseDirectory);
        while (!File.Exists(Path.Combine(folder!.FullName, "tracks.json"))) folder = folder.Parent;
        var topic = new PackCatalog(Path.Combine(folder.FullName, "packs")).Topic(asked.TopicId)!;
        var question = topic.Questions.Single(q => q.Text == asked.Text && q.Code == asked.Code);
        return asked.Options.ToList().IndexOf(question.Options[question.Answer]);
    }

    private static async Task<int> Score(HttpClient editor) =>
        (await editor.GetFromJsonAsync<JsonElement>("/me")).GetProperty("score").GetInt32();

    [Fact]
    public async Task Signing_in_shows_the_name_and_the_code_and_gives_one_session()
    {
        var (editor, browser) = (server.CreateClient(), Browser());
        var started = await Start(editor);
        Assert.EndsWith($"/sign-in/{started.Id}", started.Url);
        Assert.Equal(HttpStatusCode.Accepted, (await Fetch(editor, started)).StatusCode);

        var toGitHub = await browser.GetAsync($"/sign-in/{started.Id}");
        Assert.Equal($"https://github.test/authorize?state={started.Id}", toGitHub.Headers.Location!.ToString());
        var page = await (await browser.GetAsync($"/sign-in/github?state={started.Id}&code=10:ada")).Content.ReadAsStringAsync();
        Assert.Contains("@ada", page);
        Assert.Contains(started.Code, page);
        Assert.Equal(HttpStatusCode.Accepted, (await Fetch(editor, started)).StatusCode);

        await Press(browser, started.Id, "yes");
        Assert.Equal(HttpStatusCode.Gone, (await Fetch(editor, started, "wrong")).StatusCode);
        Assert.Equal(HttpStatusCode.OK, (await Fetch(editor, started)).StatusCode);
        Assert.Equal(HttpStatusCode.Gone, (await Fetch(editor, started)).StatusCode);
    }

    [Fact]
    public async Task Another_browser_cannot_finish_a_sign_in()
    {
        var (editor, browser, other) = (server.CreateClient(), Browser(), Browser());
        var started = await Start(editor);
        await browser.GetAsync($"/sign-in/{started.Id}");
        Assert.Equal(HttpStatusCode.Gone, (await other.GetAsync($"/sign-in/github?state={started.Id}&code=11:eve")).StatusCode);
        await browser.GetAsync($"/sign-in/github?state={started.Id}&code=12:bob");
        Assert.Equal(HttpStatusCode.Gone, (await Press(other, started.Id, "yes")).StatusCode);
        Assert.Equal(HttpStatusCode.Accepted, (await Fetch(editor, started)).StatusCode);
    }

    [Fact]
    public async Task No_means_no()
    {
        var (editor, browser) = (server.CreateClient(), Browser());
        var started = await Start(editor);
        await browser.GetAsync($"/sign-in/{started.Id}");
        await browser.GetAsync($"/sign-in/github?state={started.Id}&code=13:cem");
        await Press(browser, started.Id, "no");
        Assert.Equal(HttpStatusCode.Gone, (await Fetch(editor, started)).StatusCode);
    }

    [Fact]
    public async Task Answers_count_once_and_only_on_their_day()
    {
        var editor = await SignIn(20, "deniz");
        var asked = await Next(editor);
        Assert.Equal(asked.Id, (await Next(editor)).Id);

        // Twice at the same time: one of them counts.
        var twice = await Task.WhenAll(Answer(editor, asked.Id, Right(asked)), Answer(editor, asked.Id, Right(asked)));
        Assert.Single(twice, a => a.StatusCode == HttpStatusCode.OK);
        Assert.Equal(1, await Score(editor));

        var next = await Next(editor);
        Assert.NotEqual(asked.TopicId, next.TopicId);
        var wrong = (Right(next) + 1) % next.Options.Count;
        var result = await (await Answer(editor, next.Id, wrong)).Content.ReadFromJsonAsync<AnswerResult>();
        Assert.False(result!.Right);
        Assert.Equal(Right(next), result.RightChoice);
        Assert.Equal(1, await Score(editor));

        server.Clock.Advance(TimeSpan.FromDays(1));
        var repeat = await Next(editor);
        Assert.Equal(asked.TopicId, repeat.TopicId);
        await Answer(editor, repeat.Id, Right(repeat));
        Assert.Equal(2, await Score(editor));
    }

    [Fact]
    public async Task The_ranking_is_public_and_leaving_removes_everything()
    {
        var (first, second) = (await SignIn(30, "elif"), await SignIn(31, "fatih"));
        foreach (var (editor, count) in new[] { (first, 2), (second, 1) })
        {
            for (var n = 0; n < count; n++)
            {
                var asked = await Next(editor);
                await Answer(editor, asked.Id, Right(asked));
            }
        }

        var anyone = server.CreateClient();
        async Task<List<string>> Names(string query) =>
            [.. (await anyone.GetFromJsonAsync<List<Standing>>($"/ranking{query}"))!.Select(s => s.Name).Where(n => n is "elif" or "fatih")];
        Assert.Equal(["elif", "fatih"], await Names(""));
        Assert.Equal(["elif", "fatih"], await Names("?track=dotnet"));
        Assert.Empty(await Names("?track=go"));
        Assert.Equal(HttpStatusCode.NotFound, (await anyone.GetAsync("/ranking?track=cobol")).StatusCode);

        Assert.Equal(HttpStatusCode.NoContent, (await first.DeleteAsync("/me")).StatusCode);
        Assert.Equal(["fatih"], await Names(""));
        Assert.Equal(HttpStatusCode.Unauthorized, (await first.GetAsync("/me")).StatusCode);
    }

    [Fact]
    public async Task Signing_out_ends_only_this_session()
    {
        var (home, work) = (await SignIn(40, "gul"), await SignIn(40, "gul"));
        await home.DeleteAsync("/session");
        Assert.Equal(HttpStatusCode.Unauthorized, (await home.GetAsync("/me")).StatusCode);
        Assert.Equal(HttpStatusCode.OK, (await work.GetAsync("/me")).StatusCode);
        Assert.Equal(HttpStatusCode.Unauthorized, (await server.CreateClient().PostAsJsonAsync("/questions/next", DotNet)).StatusCode);
    }
}
