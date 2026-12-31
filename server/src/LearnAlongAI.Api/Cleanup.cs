using LearnAlongAI.Application;

namespace LearnAlongAI.Api;

/// <summary>Once an hour, deletes what the privacy page says isn't kept any longer.</summary>
public sealed class Cleanup(IServiceScopeFactory scopes, TimeProvider clock, ILogger<Cleanup> log) : BackgroundService
{
    protected override async Task ExecuteAsync(CancellationToken stop)
    {
        using var timer = new PeriodicTimer(TimeSpan.FromHours(1), clock);
        do
        {
            try
            {
                await using var scope = scopes.CreateAsyncScope();
                await scope.ServiceProvider.GetRequiredService<IAppStore>().RemoveExpired(clock.GetUtcNow(), stop);
            }
            catch (Exception e) when (e is not OperationCanceledException)
            {
                // The database may be away for a moment: the next hour does it.
                log.LogWarning(e, "What's too old wasn't deleted");
            }
        }
        while (await timer.WaitForNextTickAsync(stop));
    }
}
