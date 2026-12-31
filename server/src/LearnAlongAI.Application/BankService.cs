using LearnAlongAI.Domain;

namespace LearnAlongAI.Application;

/// <summary>What the panel does, and the reports that come to it.</summary>
public sealed class BankService(IBankStore store, IBankReload bank, IPackFiles packs, ICatalog catalog, TimeProvider clock)
{
    /// <summary>So that nobody can fill the disk with reports.</summary>
    private const int MostOpenReports = 5000;

    public enum Outcome { Done, NotFound, Full }

    /// <summary>Changes a question for everyone; closes its reports when asked to.</summary>
    public async Task<(bool Found, string? Problem)> Change(string id, QuestionEdit edit, bool closeReports, CancellationToken stop)
    {
        if (await store.Question(id, stop) is not { } question) return (false, null);
        var (json, problem) = edit.Over(question.Original);
        if (problem is not null) return (true, problem);
        question.Change(json == Normal(question.Original) ? null : json, edit.Hidden);
        if (closeReports) await CloseAll(id, stop);
        await store.Save(stop);
        await bank.Reload(stop);
        return (true, null);
    }

    /// <summary>Takes the change back: the question is as in the packs again.</summary>
    public async Task<bool> Restore(string id, CancellationToken stop)
    {
        if (await store.Question(id, stop) is not { } question) return false;
        question.Change(null, false);
        await store.Save(stop);
        await bank.Reload(stop);
        return true;
    }

    /// <param name="times">None: what its rank gives.</param>
    public async Task<bool> Weigh(string topic, int? times, CancellationToken stop)
    {
        if (packs.Topics.FirstOrDefault(t => t.Id == topic) is not { } info) return false;
        var weight = await store.Weight(topic, stop);
        if (times is null || times == info.RankTimes)
        {
            if (weight is not null) store.Remove(weight);
        }
        else if (weight is null) store.Add(new TopicWeight(topic, times.Value));
        else weight.Change(times.Value);
        await store.Save(stop);
        await bank.Reload(stop);
        await store.Recount(topic, catalog.Times(topic), stop);
        return true;
    }

    public async Task<Outcome> Send(string question, string note, string language, long? player, CancellationToken stop)
    {
        if (await store.Question(question, stop) is null) return Outcome.NotFound;
        if (await store.OpenReports(stop) >= MostOpenReports) return Outcome.Full;
        store.Add(new Report(question, note, language, player, clock.GetUtcNow()));
        await store.Save(stop);
        return Outcome.Done;
    }

    public async Task<bool> Close(int report, CancellationToken stop)
    {
        if (await store.Report(report, stop) is not { } sent) return false;
        sent.Close(clock.GetUtcNow());
        await store.Save(stop);
        return true;
    }

    private async Task CloseAll(string question, CancellationToken stop)
    {
        foreach (var report in await store.OpenReportsOf(question, stop)) report.Close(clock.GetUtcNow());
    }

    private static string Normal(string json) => System.Text.Json.Nodes.JsonNode.Parse(json)!.ToJsonString(QuestionEdit.Json);
}
