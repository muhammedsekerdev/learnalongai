using LearnAlongAI.Domain;
using System.Net;
using System.Net.Http.Json;
using LearnAlongAI.Application;

namespace LearnAlongAI.Tests;

public class ServerTests(Server server) : ServerTest(server)
{
    [Fact]
    public async Task Signing_in_shows_the_name_and_the_code_and_gives_one_session()
    {
        var (editor, browser) = (Server.CreateClient(), Browser());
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
        var (editor, browser, other) = (Server.CreateClient(), Browser(), Browser());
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
        var (editor, browser) = (Server.CreateClient(), Browser());
        var started = await Start(editor);
        await browser.GetAsync($"/sign-in/{started.Id}");
        await browser.GetAsync($"/sign-in/github?state={started.Id}&code=13:cem");
        await Press(browser, started.Id, "no");
        Assert.Equal(HttpStatusCode.Gone, (await Fetch(editor, started)).StatusCode);
    }

    [Fact]
    public async Task The_ranking_is_public_and_leaving_removes_everything()
    {
        var (first, second) = (await SignIn(30, "elif"), await SignIn(31, "fatih"));
        foreach (var (editor, count) in new[] { (first, 2), (second, 1) })
        {
            for (var n = 0; n < count; n++) await Read(Answer(editor, n));
        }

        var anyone = Server.CreateClient();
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
        Assert.Equal(HttpStatusCode.Unauthorized, (await Server.CreateClient().PostAsJsonAsync("/answers", new { })).StatusCode);
    }

    [Fact]
    public async Task The_privacy_page_is_there_in_both_languages()
    {
        var browser = Server.CreateClient();
        Assert.Contains("/privacy/", await browser.GetStringAsync("/"));
        var page = await browser.GetStringAsync("/privacy");
        Assert.Contains("<article class=\"say\" lang=\"tr\">", page);
        Assert.Contains("<article class=\"say\" lang=\"en\">", page);
        // What it says of the times is what the code does.
        Assert.Contains($"{Domain.Session.Lifetime.TotalDays:0} gün", page);
        Assert.Contains($"{Domain.Session.Lifetime.TotalDays:0} days", page);
        Assert.Contains($"sonra {Report.KeptClosed.TotalDays:0} gün", page);
        Assert.Contains($"then {Report.KeptClosed.TotalDays:0} days", page);
        Assert.Contains($"{Domain.SignIn.Lifetime.TotalMinutes:0} dakika", page);
        Assert.Contains($"{Domain.SignIn.Lifetime.TotalMinutes:0} minutes", page);
    }
}
