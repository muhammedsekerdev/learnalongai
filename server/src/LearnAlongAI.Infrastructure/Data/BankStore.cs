using LearnAlongAI.Application;
using LearnAlongAI.Domain;
using Microsoft.EntityFrameworkCore;

namespace LearnAlongAI.Infrastructure.Data;

public sealed class BankStore(AppDb db) : IBankStore
{
    public Task<StoredQuestion?> Question(string id, CancellationToken stop) => db.Questions.SingleOrDefaultAsync(q => q.Id == id, stop);

    public async Task<Found> Search(QuestionFilter filter, CancellationToken stop)
    {
        var open = db.Reports.Where(r => r.ClosedAt == null);
        var found = db.Questions.AsNoTracking();
        if (!string.IsNullOrWhiteSpace(filter.Text))
        {
            var text = filter.Text.Trim();
            // In the JSON a quote or a backslash has a backslash before it.
            var like = $"%{Escape(text.Replace("\\", "\\\\").Replace("\"", "\\\""))}%";
            found = found.Where(q => q.Id == text || EF.Functions.ILike(q.Edit ?? q.Original, like, "!"));
        }
        if (filter.Topic is { } topic) found = found.Where(q => q.TopicId == topic);
        if (filter.Pack is { } pack) found = found.Where(q => q.PackId == pack);
        found = filter.State switch
        {
            QuestionState.Edited => found.Where(q => q.Edit != null),
            QuestionState.Hidden => found.Where(q => q.Hidden),
            QuestionState.Gone => found.Where(q => q.Gone),
            QuestionState.Reported => found.Where(q => open.Any(r => r.QuestionId == q.Id)),
            _ => found,
        };
        var total = await found.CountAsync(stop);
        var page = await found.OrderBy(q => q.PackId).ThenBy(q => q.TopicId).ThenBy(q => q.Order).ThenBy(q => q.Id)
            .Skip(filter.Skip).Take(filter.Count)
            .Select(q => new FoundQuestion(q, open.Count(r => r.QuestionId == q.Id)))
            .ToListAsync(stop);
        return new Found(total, page);
    }

    private static string Escape(string text) => text.Replace("!", "!!").Replace("%", "!%").Replace("_", "!_");

    public Task<TopicWeight?> Weight(string topic, CancellationToken stop) => db.Weights.SingleOrDefaultAsync(w => w.TopicId == topic, stop);
    public void Add(TopicWeight weight) => db.Add(weight);
    public void Remove(TopicWeight weight) => db.Remove(weight);

    public void Add(Report report) => db.Add(report);
    public Task<Report?> Report(int id, CancellationToken stop) => db.Reports.SingleOrDefaultAsync(r => r.Id == id, stop);
    public Task<int> OpenReports(CancellationToken stop) => db.Reports.CountAsync(r => r.ClosedAt == null, stop);

    public async Task<IReadOnlyList<SentReport>> Reports(bool open, int count, CancellationToken stop) =>
        await (from report in db.Reports.AsNoTracking().Where(r => (r.ClosedAt == null) == open).OrderByDescending(r => r.SentAt).Take(count)
               join player in db.Players on report.PlayerId equals (long?)player.Id into players
               from player in players.DefaultIfEmpty()
               join question in db.Questions on report.QuestionId equals question.Id into questions
               from question in questions.DefaultIfEmpty()
               orderby report.SentAt descending
               select new SentReport(report, player == null ? null : player.Name, question)).ToListAsync(stop);

    public async Task<IReadOnlyList<Report>> OpenReportsOf(string question, CancellationToken stop) =>
        await db.Reports.Where(r => r.QuestionId == question && r.ClosedAt == null).ToListAsync(stop);

    public async Task<IReadOnlyList<ServedQuestion>> Served(CancellationToken stop) =>
        await db.Questions.AsNoTracking().Where(q => !q.Hidden && !q.Gone).OrderBy(q => q.Order)
            .Select(q => new ServedQuestion(q.Id, q.TopicId, q.Edit ?? q.Original)).ToListAsync(stop);

    public async Task<IReadOnlyList<Term>> Terms(CancellationToken stop) => await db.Terms.OrderBy(t => t.From).ToListAsync(stop);
    public void Add(Term term) => db.Add(term);
    public void Remove(Term term) => db.Remove(term);

    public async Task Recount(string topic, int times, CancellationToken stop)
    {
        for (var step = 0; step <= Rules.Green; step++)
        {
            var (at, points) = (step, Rules.Points(step) * times);
            await db.Topics.Where(t => t.TopicId == topic && t.Step == at).ExecuteUpdateAsync(set => set.SetProperty(t => t.Points, points), stop);
        }
    }

    public Task Save(CancellationToken stop) => db.SaveChangesAsync(stop);
}
