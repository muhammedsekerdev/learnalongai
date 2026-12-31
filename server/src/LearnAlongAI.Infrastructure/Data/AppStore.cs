using LearnAlongAI.Application;
using LearnAlongAI.Domain;
using Microsoft.EntityFrameworkCore;
using Npgsql;

namespace LearnAlongAI.Infrastructure.Data;

public sealed class AppStore(AppDb db) : IAppStore
{
    public Task<Player?> Player(long id, CancellationToken stop) =>
        db.Players.Include(p => p.Topics).Include(p => p.Answered)
            .AsSplitQuery()
            .SingleOrDefaultAsync(p => p.Id == id, stop);

    public void Add(Player player) => db.Add(player);

    // The rest of what's kept about them goes with the row (cascade).
    public Task Delete(long playerId, CancellationToken stop) =>
        db.Players.Where(p => p.Id == playerId).ExecuteDeleteAsync(stop);

    public Task<SignIn?> SignIn(string id, CancellationToken stop) =>
        db.SignIns.SingleOrDefaultAsync(s => s.Id == id, stop);

    public void Add(SignIn signIn) => db.Add(signIn);
    public void Remove(SignIn signIn) => db.Remove(signIn);

    public Task<long?> PlayerOfSession(byte[] key, DateTimeOffset now, CancellationToken stop) =>
        db.Sessions.Where(s => s.Key == key && s.ExpiresAt > now).Select(s => (long?)s.PlayerId).SingleOrDefaultAsync(stop);

    public void Add(Session session) => db.Add(session);

    public Task EndSession(byte[] key, CancellationToken stop) =>
        db.Sessions.Where(s => s.Key == key).ExecuteDeleteAsync(stop);

    public async Task RemoveExpired(DateTimeOffset now, CancellationToken stop)
    {
        await db.SignIns.Where(s => s.ExpiresAt <= now).ExecuteDeleteAsync(stop);
        await db.Sessions.Where(s => s.ExpiresAt <= now).ExecuteDeleteAsync(stop);
        var closed = now - Report.KeptClosed;
        await db.Reports.Where(r => r.ClosedAt <= closed).ExecuteDeleteAsync(stop);
    }

    public async Task Save(CancellationToken stop)
    {
        try
        {
            await db.SaveChangesAsync(stop);
        }
        catch (DbUpdateConcurrencyException e)
        {
            throw new ConflictException(e);
        }
        catch (DbUpdateException e) when (e.InnerException is PostgresException
        {
            SqlState: PostgresErrorCodes.UniqueViolation or PostgresErrorCodes.ForeignKeyViolation,
        })
        {
            throw new ConflictException(e);
        }
    }

    public async Task<IReadOnlyList<Standing>> Best(IReadOnlyCollection<string>? topics, int count, CancellationToken stop)
    {
        var rows = await Scores(topics)
            .OrderByDescending(s => s.Points).ThenBy(s => s.PlayerId)
            .Take(count)
            .Join(db.Players, s => s.PlayerId, p => p.Id, (s, p) => new { p.Id, p.Name, s.Points })
            .ToListAsync(stop);

        // The database may hand the join back in any order.
        var best = new List<Standing>(rows.Count);
        foreach (var row in rows.OrderByDescending(r => r.Points).ThenBy(r => r.Id))
        {
            var place = best.Count > 0 && best[^1].Score == row.Points ? best[^1].Place : best.Count + 1;
            best.Add(new Standing(place, row.Id, row.Name, row.Points));
        }
        return best;
    }

    public async Task<IReadOnlyList<Standing>> Find(string name, IReadOnlyCollection<string>? topics, int count, CancellationToken stop)
    {
        var small = name.ToLowerInvariant();
        var scores = Scores(topics);
        return await scores
            .Join(db.Players, s => s.PlayerId, p => p.Id, (s, p) => new { p.Id, p.Name, s.Points })
            .Where(p => p.Name.ToLower().Contains(small))
            .OrderByDescending(p => p.Points).ThenBy(p => p.Id)
            .Take(count)
            .Select(p => new Standing(scores.Count(s => s.Points > p.Points) + 1, p.Id, p.Name, p.Points))
            .ToListAsync(stop);
    }

    public async Task<Standing?> StandingOf(long playerId, IReadOnlyCollection<string>? topics, CancellationToken stop)
    {
        var name = await db.Players.Where(p => p.Id == playerId).Select(p => p.Name).SingleOrDefaultAsync(stop);
        if (name is null) return null;

        var scores = Scores(topics);
        var mine = await scores.Where(s => s.PlayerId == playerId).Select(s => s.Points).SingleOrDefaultAsync(stop);
        var ahead = await scores.CountAsync(s => s.Points > mine, stop);
        return new Standing(ahead + 1, playerId, name, mine);
    }

    /// <summary>Everyone's points; players without any aren't there.</summary>
    private IQueryable<Score> Scores(IReadOnlyCollection<string>? topics)
    {
        var progress = db.Topics.Where(t => t.Points > 0);
        if (topics is not null) progress = progress.Where(t => topics.Contains(t.TopicId));
        return progress.GroupBy(t => t.PlayerId).Select(g => new Score { PlayerId = g.Key, Points = g.Sum(t => t.Points) });
    }

    private sealed class Score
    {
        public long PlayerId { get; init; }
        public int Points { get; init; }
    }
}
