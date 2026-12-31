using System.Net;
using System.Net.Http.Headers;
using System.Net.Http.Json;
using System.Text.Json;
using LearnAlongAI.Application;
using LearnAlongAI.Domain;
using Microsoft.AspNetCore.Mvc.Testing;
using Microsoft.Extensions.DependencyInjection;

namespace LearnAlongAI.Tests;

/// <summary>What the server's tests share. Each class has a server and a database of its own.</summary>
public abstract class ServerTest(Server server) : IClassFixture<Server>
{
    protected Server Server { get; } = server;

    /// <summary>Junior topics of the .NET roadmap: a point for the first right answer.</summary>
    protected IReadOnlyList<Topic> DotNet => Server.Services.GetRequiredService<ICatalog>().TopicsOf([new Roadmap("dotnet", null, "junior")]);

    protected sealed record Started(string Id, string Secret, string Code, string Url);
    protected sealed record SignedIn(string Key, string Name);

    protected HttpClient Browser() => Server.CreateClient(new WebApplicationFactoryClientOptions { AllowAutoRedirect = false });

    protected static async Task<Started> Start(HttpClient client) =>
        (await (await client.PostAsync("/sign-in", null)).Content.ReadFromJsonAsync<Started>())!;

    protected static Task<HttpResponseMessage> Press(HttpClient browser, string id, string answer) =>
        browser.PostAsync($"/sign-in/{id}/answer", new FormUrlEncodedContent([new("answer", answer)]));

    protected static Task<HttpResponseMessage> Fetch(HttpClient editor, Started started, string? secret = null) =>
        editor.PostAsJsonAsync($"/sign-in/{started.Id}/session", new { secret = secret ?? started.Secret });

    /// <summary>An editor signed in as this GitHub user.</summary>
    protected async Task<HttpClient> SignIn(long id, string name)
    {
        var (editor, browser) = (Server.CreateClient(), Browser());
        var started = await Start(editor);
        await browser.GetAsync($"/sign-in/{started.Id}");
        await browser.GetAsync($"/sign-in/github?state={started.Id}&code={id}:{name}");
        await Press(browser, started.Id, "yes");
        var session = await (await Fetch(editor, started)).Content.ReadFromJsonAsync<SignedIn>();
        Assert.Equal(name, session!.Name);
        editor.DefaultRequestHeaders.Authorization = new AuthenticationHeaderValue("Bearer", session.Key);
        return editor;
    }

    protected int Today => (int)(Server.Clock.GetUtcNow() - DateTimeOffset.UnixEpoch).TotalDays;

    /// <summary>Answers a topic's question number <paramref name="at"/>.</summary>
    protected Task<HttpResponseMessage> Answer(HttpClient editor, int topic, int at = 0, bool right = true, bool aboutCode = false, int daysAgo = 0)
    {
        var question = DotNet[topic].Questions[at];
        var choice = right ? question.Answer : (question.Answer + 1) % question.Options.Count;
        return editor.PostAsJsonAsync("/answers", new { topic = DotNet[topic].Id, question = question.Id, choice, aboutCode, day = Today - daysAgo });
    }

    protected static async Task<Moved> Read(Task<HttpResponseMessage> answer)
    {
        var got = await answer;
        Assert.Equal(HttpStatusCode.OK, got.StatusCode);
        return (await got.Content.ReadFromJsonAsync<Moved>())!;
    }

    protected static async Task<int> Score(HttpClient editor) =>
        (await editor.GetFromJsonAsync<JsonElement>("/me")).GetProperty("score").GetInt32();
}
