using System.Security.Claims;
using LearnAlongAI.Application;

namespace LearnAlongAI.Api;

public static class AnswerEndpoints
{
    private const int MostTopics = 2000;

    public static void MapAnswers(this IEndpointRouteBuilder app)
    {
        // 404: the packs here don't have that question.
        app.MapPost("/answers", async (CardAnswer body, ClaimsPrincipal user, AnswerService answers, CancellationToken stop) =>
        {
            if (body.Topic is null || body.Question is null) return Results.BadRequest();
            return await answers.Note(user.PlayerId(), body, stop) is { } moved ? Results.Ok(moved) : Results.NotFound();
        }).RequireAuthorization();

        // What they know now, whichever editor they learned it in.
        app.MapGet("/me/progress", async (ClaimsPrincipal user, AnswerService answers, CancellationToken stop) =>
            await answers.Progress(user.PlayerId(), stop) is { } topics ? Results.Ok(new { topics }) : Results.NotFound()).RequireAuthorization();

        // After joining in an editor: what was learned there before.
        app.MapPost("/me/progress", async (ProgressRequest body, ClaimsPrincipal user, AnswerService answers, CancellationToken stop) =>
        {
            if (body.Topics is not { Count: <= MostTopics } topics) return Results.BadRequest();
            if (topics.Any(t => t?.Id is null || t.Questions?.Any(q => q?.Id is null) == true)) return Results.BadRequest();
            await answers.BringIn(user.PlayerId(), topics, stop);
            return Results.NoContent();
        }).RequireAuthorization();
    }

    private sealed record ProgressRequest(List<EditorTopic>? Topics);
}
