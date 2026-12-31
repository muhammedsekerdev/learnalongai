using System.Net;
using System.Net.Http.Json;
using System.Security.Cryptography;
using System.Text.Json;
using System.Text.Json.Nodes;
using LearnAlongAI.Application;
using LearnAlongAI.Domain;
using LearnAlongAI.Infrastructure.Data;
using LearnAlongAI.Infrastructure.Packs;
using Microsoft.EntityFrameworkCore;
using Microsoft.Extensions.DependencyInjection;

namespace LearnAlongAI.Tests;

public class AdminTests(Server server) : ServerTest(server)
{
    private async Task<HttpResponseMessage> SignInAsAdmin(HttpClient browser, long id)
    {
        var state = (await browser.GetAsync("/admin/sign-in")).Headers.Location!.Query.Split("state=")[1];
        return await browser.GetAsync($"/sign-in/github?state={state}&code={id}:someone");
    }

    private async Task<HttpClient> Admin()
    {
        var browser = Browser();
        Assert.Equal("/admin/", (await SignInAsAdmin(browser, Server.Admin)).Headers.Location!.ToString());
        return browser;
    }

    /// <summary>A question as editors download it, once the index is checked against its pack.</summary>
    private async Task<JsonObject?> Downloaded(string question)
    {
        var editor = Server.CreateClient();
        var index = JsonNode.Parse(await editor.GetStringAsync("/packs/index.json"))!;
        foreach (var info in index["packs"]!.AsArray())
        {
            var bytes = await editor.GetByteArrayAsync($"/packs/{info!["id"]}.json");
            Assert.Equal((string)info["sha256"]!, Convert.ToHexStringLower(SHA256.HashData(bytes)));
            Assert.Equal((int)info["bytes"]!, bytes.Length);
            var questions = JsonNode.Parse(bytes)!["branches"]!.AsArray().SelectMany(b => b!["topics"]!.AsArray()).SelectMany(t => t!["questions"]!.AsArray()).ToList();
            Assert.Equal((int)info["questions"]!, questions.Count);
            if (questions.FirstOrDefault(q => (string)q!["id"]! == question) is { } found) return found.AsObject();
        }
        return null;
    }

    private static JsonObject EditOf(JsonObject question) => new()
    {
        ["level"] = (int)question["level"]!, ["text"] = question["text"]!.DeepClone(), ["code"] = question["code"]?.DeepClone(),
        ["options"] = question["options"]!.DeepClone(), ["answer"] = (int)question["answer"]!, ["why"] = question["why"]!.DeepClone(), ["hidden"] = false,
    };

    private static async Task<string?> Problem(Task<HttpResponseMessage> answer)
    {
        var got = await answer;
        Assert.Equal(HttpStatusCode.UnprocessableEntity, got.StatusCode);
        return (string?)(await got.Content.ReadFromJsonAsync<JsonObject>())!["problem"];
    }

    [Fact]
    public async Task Only_the_admin_gets_in()
    {
        var stranger = Browser();
        Assert.Equal(HttpStatusCode.Unauthorized, (await stranger.GetAsync("/admin/api/overview")).StatusCode);
        Assert.Equal(HttpStatusCode.Forbidden, (await SignInAsAdmin(stranger, 98)).StatusCode);
        Assert.Equal(HttpStatusCode.Unauthorized, (await stranger.GetAsync("/admin/api/overview")).StatusCode);
        // A player's key opens nothing here, not even the admin's own.
        var editor = await SignIn(Server.Admin, "owner");
        Assert.Equal(HttpStatusCode.Unauthorized, (await editor.GetAsync("/admin/api/overview")).StatusCode);
        // A state another browser started.
        var state = (await Browser().GetAsync("/admin/sign-in")).Headers.Location!.Query.Split("state=")[1];
        Assert.Equal(HttpStatusCode.Gone, (await stranger.GetAsync($"/sign-in/github?state={state}&code={Server.Admin}:owner")).StatusCode);

        var admin = await Admin();
        Assert.Equal(HttpStatusCode.OK, (await admin.GetAsync("/admin/api/overview")).StatusCode);
        await admin.PutAsync("/admin/api/sign-out", null);
        Assert.Equal(HttpStatusCode.Unauthorized, (await admin.GetAsync("/admin/api/overview")).StatusCode);
    }

    [Fact]
    public async Task An_edit_reaches_the_packs_and_stays_when_they_are_read_again()
    {
        var admin = await Admin();
        var id = DotNet[0].Questions[0].Id;
        var before = (await Downloaded(id))!;
        var edit = EditOf(before);
        edit["text"]!["tr"] = "Yeni \"soru\" %1_?";
        edit["answer"] = ((int)before["answer"]! + 1) % 3;
        Assert.Equal(HttpStatusCode.NoContent, (await admin.PutAsJsonAsync($"/admin/api/questions/{id}", new { edit, closeReports = false })).StatusCode);

        using (var scope = Server.Services.CreateScope())
        {
            var bank = scope.ServiceProvider.GetRequiredService<QuestionBank>();
            await bank.Import(scope.ServiceProvider.GetRequiredService<AppDb>(), default);
            await bank.Reload(default);
        }
        var after = (await Downloaded(id))!;
        Assert.Equal("Yeni \"soru\" %1_?", (string?)after["text"]!["tr"]);
        Assert.Equal((string?)before["text"]!["en"], (string?)after["text"]!["en"]);
        Assert.Equal((int)edit["answer"]!, DotNet[0].Questions.Single(q => q.Id == id).Answer);
        // The site's question to try is the edited one too.
        var catalog = Server.Services.GetRequiredService<ICatalog>();
        Assert.Equal("Yeni \"soru\" %1_?", catalog.SamplesOf(DotNet[0].Id).Single(q => q.Id == id).Text.Tr);
        var found = await admin.GetFromJsonAsync<JsonElement>($"/admin/api/questions?state=Edited&text={Uri.EscapeDataString("\"SORU\" %1_")}");
        Assert.Equal(1, found.GetProperty("total").GetInt32());

        edit["options"]![1] = edit["options"]![0]!.DeepClone();
        Assert.Equal("options-same", await Problem(admin.PutAsJsonAsync($"/admin/api/questions/{id}", new { edit })));

        Assert.Equal(HttpStatusCode.NoContent, (await admin.DeleteAsync($"/admin/api/questions/{id}/edit")).StatusCode);
        Assert.Equal(before.ToJsonString(), (await Downloaded(id))!.ToJsonString());

        var hide = EditOf(before);
        hide["hidden"] = true;
        await admin.PutAsJsonAsync($"/admin/api/questions/{id}", new { edit = hide });
        Assert.Null(await Downloaded(id));
        Assert.DoesNotContain(catalog.SamplesOf(DotNet[0].Id), q => q.Id == id);
        await admin.DeleteAsync($"/admin/api/questions/{id}/edit");
        Assert.NotNull(await Downloaded(id));
        Assert.Equal(HttpStatusCode.NotFound, (await admin.PutAsJsonAsync("/admin/api/questions/none", new { edit })).StatusCode);
    }

    [Fact]
    public async Task A_topics_weight_counts_everyones_points_again()
    {
        var admin = await Admin();
        var editor = await SignIn(50, "hale");
        await Read(Answer(editor, 5));
        await Read(Answer(editor, 6));
        Assert.Equal(2, await Score(editor));

        var times = $"/admin/api/topics/{DotNet[5].Id}/times";
        Assert.Equal(HttpStatusCode.NoContent, (await admin.PutAsJsonAsync(times, new { times = 5 })).StatusCode);
        Assert.Equal(6, await Score(editor));
        var index = JsonNode.Parse(await editor.GetStringAsync("/packs/index.json"))!;
        Assert.Equal(5, (int)index["times"]![DotNet[5].Id]!);
        Assert.Equal("times", await Problem(admin.PutAsJsonAsync(times, new { times = 0 })));

        await admin.PutAsJsonAsync(times, new { times = (int?)null });
        Assert.Equal(2, await Score(editor));
    }

    [Fact]
    public async Task Reports_come_to_the_panel_and_an_edit_closes_them()
    {
        var admin = await Admin();
        var id = DotNet[2].Questions[0].Id;
        var player = await SignIn(51, "irem");
        var report = new { question = id, note = " İki doğru cevap var. ", language = "tr" };
        Assert.Equal(HttpStatusCode.NoContent, (await player.PostAsJsonAsync("/reports", report)).StatusCode);
        Assert.Equal(HttpStatusCode.NoContent, (await Server.CreateClient().PostAsJsonAsync("/reports", report)).StatusCode);
        Assert.Equal(HttpStatusCode.NotFound, (await player.PostAsJsonAsync("/reports", report with { question = "none" })).StatusCode);
        Assert.Equal(HttpStatusCode.BadRequest, (await player.PostAsJsonAsync("/reports", report with { note = "" })).StatusCode);

        async Task<List<JsonElement>> Open() => (await admin.GetFromJsonAsync<List<JsonElement>>("/admin/api/reports"))!;
        var open = await Open();
        Assert.Equal(2, open.Count);
        Assert.All(open, r => Assert.Equal("İki doğru cevap var.", r.GetProperty("note").GetString()));
        Assert.Equal([null, "irem"], open.Select(r => r.GetProperty("player").GetString()).Order());

        // Who leaves takes their name away, not the report.
        await player.DeleteAsync("/me");
        Assert.All(await Open(), r => Assert.Null(r.GetProperty("player").GetString()));
        await admin.PutAsync($"/admin/api/reports/{open[0].GetProperty("id").GetInt32()}/closed", null);
        Assert.Single(await Open());
        await admin.PutAsJsonAsync($"/admin/api/questions/{id}", new { edit = EditOf((await Downloaded(id))!), closeReports = true });
        Assert.Empty(await Open());
    }

    [Fact]
    public async Task A_term_changes_what_all_questions_of_a_language_read()
    {
        var admin = await Admin();
        var words = (await admin.GetFromJsonAsync<List<JsonElement>>("/admin/api/words?language=tr&singles=false"))!;
        Assert.NotEmpty(words);
        Assert.All(words, w => Assert.Contains(' ', w.GetProperty("word").GetString()!));

        var term = new { language = "tr", from = "Değer  tipi", to = "Value Type", endings = true };
        var preview = await (await admin.PostAsJsonAsync("/admin/api/terms/preview", term)).Content.ReadFromJsonAsync<JsonElement>();
        var sample = preview.GetProperty("samples")[0];
        var id = sample.GetProperty("questionId").GetString()!;
        Assert.DoesNotContain("Value Type", (await Downloaded(id))!.ToString());

        Assert.Equal(HttpStatusCode.NoContent, (await admin.PutAsJsonAsync("/admin/api/terms", term)).StatusCode);
        var after = JsonSerializer.Serialize(await Downloaded(id), Application.QuestionEdit.Json);
        Assert.Contains(JsonSerializer.Serialize(sample.GetProperty("after").GetString(), Application.QuestionEdit.Json), after);

        // Saved again under the same word: one term, with the new text.
        await admin.PutAsJsonAsync("/admin/api/terms", term with { to = "ValueType" });
        var terms = (await admin.GetFromJsonAsync<List<JsonElement>>("/admin/api/terms"))!;
        Assert.Equal("ValueType", Assert.Single(terms).GetProperty("to").GetString());
        await admin.DeleteAsync($"/admin/api/terms/{terms[0].GetProperty("id").GetInt32()}");
        Assert.DoesNotContain("ValueType", (await Downloaded(id))!.ToString());
        Assert.Equal("term", await Problem(admin.PutAsJsonAsync("/admin/api/terms", term with { to = " " })));
    }

    [Fact]
    public async Task What_is_too_old_is_deleted()
    {
        var now = Server.Clock.GetUtcNow();
        await using var scope = Server.Services.CreateAsyncScope();
        var db = scope.ServiceProvider.GetRequiredService<AppDb>();
        Report Sent(string note, DateTimeOffset? closed)
        {
            var report = new Report("q", note, "en", null, now.AddDays(-400));
            if (closed is { } at) report.Close(at);
            return report;
        }
        // Begun a quarter of an hour ago and never finished.
        db.Add(new Domain.SignIn("left", "AAA-BBB", [1], now - Domain.SignIn.Lifetime));
        db.AddRange(Sent("open for long", null), Sent("closed lately", now.AddDays(-89)), Sent("closed long ago", now.AddDays(-91)));
        await db.SaveChangesAsync();

        // The hour is over: nobody has to do anything.
        Server.Clock.Advance(TimeSpan.FromHours(1));
        for (var i = 0; i < 100 && (await db.SignIns.AnyAsync(s => s.Id == "left") || await db.Reports.AnyAsync(r => r.Note == "closed long ago")); i++) await Task.Delay(50);

        Assert.False(await db.SignIns.AnyAsync(s => s.Id == "left"));
        var left = await db.Reports.AsNoTracking().Where(r => r.QuestionId == "q").Select(r => r.Note).Order().ToListAsync();
        Assert.Equal(["closed lately", "open for long"], left);
        await db.Reports.Where(r => r.QuestionId == "q").ExecuteDeleteAsync();
    }
}
