using System.Security.Claims;
using Dojo.Application;
using Dojo.Domain;

namespace Dojo.Api;

public static class QuizEndpoints
{
    public static void MapQuiz(this IEndpointRouteBuilder app)
    {
        var quiz = app.MapGroup("/questions").RequireAuthorization();

        // 204: nothing to ask today.
        quiz.MapPost("/next", async (NextRequest body, ClaimsPrincipal user, QuizService questions, CancellationToken stop) =>
        {
            if (body.Roadmaps is not { Count: > 0 and <= 20 } || body.Off?.Count > 1000) return Results.BadRequest();
            var asked = await questions.Next(user.PlayerId(), body.Roadmaps, body.Off?.ToHashSet() ?? [], stop);
            return asked is null ? Results.NoContent() : Results.Ok(asked);
        });

        quiz.MapPost("/{id:guid}/answer", async (Guid id, AnswerRequest body, ClaimsPrincipal user, QuizService questions, CancellationToken stop) =>
            await questions.Answer(user.PlayerId(), id, body.Choice, stop) is { } result ? Results.Ok(result) : Results.NotFound());
    }

    private sealed record NextRequest(List<Roadmap>? Roadmaps, List<string>? Off);
    private sealed record AnswerRequest(int Choice);
}
