using System.Text.Json.Nodes;
using LearnAlongAI.Application;
using LearnAlongAI.Domain;

namespace LearnAlongAI.Api;

/// <summary>What the panel (wwwroot/admin) asks for. Everything here needs the admin.</summary>
public static class AdminEndpoints
{
    private const int PageSize = 50;

    public static void MapAdmin(this IEndpointRouteBuilder app)
    {
        var admin = app.MapGroup("/admin/api").RequireAuthorization(AdminAuth.Policy);

        admin.MapGet("/overview", async (IPackFiles packs, IBankStore store, CancellationToken stop) =>
            Results.Ok(new { packs.Topics, OpenReports = await store.OpenReports(stop) }));

        admin.MapGet("/questions", async (string? text, string? topic, string? pack, QuestionState? state, int? page, IBankStore store, CancellationToken stop) =>
        {
            var filter = new QuestionFilter(text, topic, pack, state, Math.Clamp(page ?? 0, 0, 10_000) * PageSize, PageSize);
            var found = await store.Search(filter, stop);
            return Results.Ok(new { found.Total, PageSize, Questions = found.Questions.Select(q => Shown(q.Question, q.OpenReports)) });
        });

        admin.MapPut("/questions/{id}", async (string id, QuestionRequest body, BankService bank, CancellationToken stop) =>
        {
            if (body.Edit is null) return Results.BadRequest();
            var (found, problem) = await bank.Change(id, body.Edit, body.CloseReports, stop);
            return !found ? Results.NotFound() : problem is null ? Results.NoContent() : Results.UnprocessableEntity(new { problem });
        });

        admin.MapDelete("/questions/{id}/edit", async (string id, BankService bank, CancellationToken stop) =>
            await bank.Restore(id, stop) ? Results.NoContent() : Results.NotFound());

        // Null: back to what its rank gives.
        admin.MapPut("/topics/{id}/times", async (string id, TimesRequest body, BankService bank, CancellationToken stop) =>
        {
            if (body.Times is < 1 or > TopicWeight.Most) return Results.UnprocessableEntity(new { problem = "times" });
            return await bank.Weigh(id, body.Times, stop) ? Results.NoContent() : Results.NotFound();
        });

        admin.MapGet("/reports", async (bool? closed, IBankStore store, CancellationToken stop) =>
            (await store.Reports(closed != true, 200, stop)).Select(r => new
            {
                r.Report.Id, r.Report.QuestionId, r.Report.Note, r.Report.Language, r.Report.SentAt, r.Report.ClosedAt, r.Player,
                Question = r.Question is null ? null : Shown(r.Question, 0),
            }));

        admin.MapPut("/reports/{id:int}/closed", async (int id, BankService bank, CancellationToken stop) =>
            await bank.Close(id, stop) ? Results.NoContent() : Results.NotFound());

        admin.MapGet("/words", async (string language, string? search, bool? pairs, bool? singles, GlossaryService glossary, CancellationToken stop) =>
            Known(language) ? Results.Ok(await glossary.Words(language, search, pairs ?? true, singles ?? true, stop)) : Results.BadRequest());

        admin.MapGet("/terms", (IBankStore store, CancellationToken stop) => store.Terms(stop));

        admin.MapPost("/terms/preview", async (TermRequest body, GlossaryService glossary, CancellationToken stop) =>
            body.Read() is { } term ? Results.Ok(await glossary.Preview(term, stop)) : Results.UnprocessableEntity(new { problem = "term" }));

        admin.MapPut("/terms", async (TermRequest body, GlossaryService glossary, CancellationToken stop) =>
        {
            if (body.Read() is not { } term) return Results.UnprocessableEntity(new { problem = "term" });
            return await glossary.Put(term, stop) is { Count: > 0 } clashes ? Results.UnprocessableEntity(new { problem = "options-same", clashes }) : Results.NoContent();
        });

        admin.MapDelete("/terms/{id:int}", async (int id, GlossaryService glossary, CancellationToken stop) =>
            await glossary.Remove(id, stop) ? Results.NoContent() : Results.NotFound());
    }

    private static bool Known(string? language) => language is "tr" or "en";

    private static object Shown(StoredQuestion q, int reports) => new
    {
        q.Id, q.PackId, q.TopicId, q.Hidden, q.Gone, Edited = q.Edit is not null, Reports = reports,
        Current = JsonNode.Parse(q.Current), Original = q.Edit is null ? null : JsonNode.Parse(q.Original),
    };

    private sealed record QuestionRequest(QuestionEdit? Edit, bool CloseReports);
    private sealed record TimesRequest(int? Times);

    private sealed record TermRequest(string? Language, string? From, string? To, bool Endings, string? Reading)
    {
        public Term? Read() =>
            Known(Language) && Good(From) && Good(To) && !From!.Contains('`') && !To!.Contains('`') && Reading is not { Length: > Term.Longest }
                ? new Term(Language!, string.Join(' ', From.Split((char[]?)null, StringSplitOptions.RemoveEmptyEntries)), To, Endings, Reading)
                : null;

        private static bool Good(string? text) => !string.IsNullOrWhiteSpace(text) && text.Length <= Term.Longest;
    }
}
