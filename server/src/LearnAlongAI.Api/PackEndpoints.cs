using LearnAlongAI.Application;
using LearnAlongAI.Domain;
using Microsoft.Net.Http.Headers;

namespace LearnAlongAI.Api;

/// <summary>What every editor uses, in the ranking or not: the question packs, and reports about questions.</summary>
public static class PackEndpoints
{
    public const string ReportLimit = "report";

    public static void MapPacks(this IEndpointRouteBuilder app)
    {
        app.MapGet("/packs/{name}.json", (string name, IPackFiles packs, HttpContext http) =>
        {
            if (packs.File(name) is not { } file) return Results.NotFound();
            // Kept, but asked about each time: the index names the packs' hashes.
            http.Response.Headers.CacheControl = "no-cache";
            return Results.Bytes(file.Bytes, "application/json", entityTag: new EntityTagHeaderValue($"\"{file.Sha256}\""));
        });

        // Without a name unless they're signed in.
        app.MapPost("/reports", async (ReportRequest body, HttpContext http, BankService bank, CancellationToken stop) =>
        {
            var note = body.Note?.Trim() ?? "";
            if (body.Question is not { Length: > 0 and <= 40 } question || note.Length is < 3 or > Report.LongestNote || body.Language is not ("tr" or "en"))
                return Results.BadRequest();
            long? player = http.User.Identity?.IsAuthenticated == true ? http.User.PlayerId() : null;
            return await bank.Send(question, note, body.Language, player, stop) switch
            {
                BankService.Outcome.Done => Results.NoContent(),
                BankService.Outcome.NotFound => Results.NotFound(),
                _ => Results.StatusCode(StatusCodes.Status503ServiceUnavailable),
            };
        }).RequireRateLimiting(ReportLimit);
    }

    private sealed record ReportRequest(string? Question, string? Note, string? Language);
}
