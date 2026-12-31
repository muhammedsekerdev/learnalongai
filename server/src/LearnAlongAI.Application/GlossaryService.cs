using System.Text.Json.Nodes;
using LearnAlongAI.Domain;

namespace LearnAlongAI.Application;

/// <summary>The words of the questions, and what they're shown as.</summary>
public sealed class GlossaryService(IBankStore store, IBankReload bank)
{
    private const int MostRows = 300;
    private const int MostSamples = 40;

    // Small words nobody would give another name to.
    private static readonly HashSet<string> Small =
    [
        "ve", "bir", "bu", "de", "da", "mi", "mı", "mu", "mü", "ne", "ile", "için", "ya", "ki", "en", "her", "hangi", "hangisi", "nasıl", "neden",
        "gibi", "daha", "çok", "ama", "olur", "olan", "olarak", "var", "yok", "değil", "kadar", "sonra", "önce", "aynı", "hem", "ise", "veya", "bunu", "şu", "nedir",
        "the", "an", "of", "to", "in", "is", "it", "and", "or", "for", "on", "with", "what", "which", "does", "do", "that", "this", "are", "as", "by", "at", "be",
        "from", "not", "when", "how", "why", "its", "you", "can", "has", "have", "if", "but", "than", "one", "only", "was", "will", "they", "their", "there", "your",
    ];

    /// <summary>The words and pairs used most, before any term is put in.</summary>
    /// <param name="search">Only those with this in them; small words too then.</param>
    public async Task<IReadOnlyList<WordCount>> Words(string language, string? search, bool pairs, bool singles, CancellationToken stop)
    {
        var counts = new Dictionary<string, int>();
        foreach (var question in await Questions(stop))
            QuestionTexts.Each(question.Json, language, text =>
            {
                foreach (var word in Glossary.WordsAndPairs(text, language)) counts[word] = counts.GetValueOrDefault(word) + 1;
                return text;
            });
        var wanted = string.IsNullOrWhiteSpace(search) ? null : Glossary.Lower(search.Trim(), language);
        return [.. counts
            .Where(c => c.Key.Contains(' ') ? pairs : singles)
            .Where(c => wanted is null ? !c.Key.Split(' ').Any(Small.Contains) : c.Key.Contains(wanted, StringComparison.Ordinal))
            .OrderByDescending(c => c.Value).ThenBy(c => c.Key, StringComparer.Ordinal)
            .Take(MostRows)
            .Select(c => new WordCount(c.Key, c.Value))];
    }

    /// <summary>What this term would change, beside the ones there are.</summary>
    public async Task<TermPreview> Preview(Term term, CancellationToken stop)
    {
        var terms = (await store.Terms(stop)).Where(t => t.Language != term.Language || t.From != term.From).ToList();
        var (before, after) = (new Glossary(term.Language, terms), new Glossary(term.Language, [.. terms, term]));
        var (questions, places) = (0, 0);
        var samples = new List<TermSample>();
        var seen = new HashSet<string>();
        var clashes = new List<string>();
        foreach (var (id, json) in await Questions(stop))
        {
            var touched = false;
            QuestionTexts.Each(json, term.Language, text =>
            {
                var (old, made) = (before.Apply(text, out var had), after.Apply(text, out var has));
                if (old == made) return made;
                touched = true;
                places += Math.Max(has - had, 1);
                if (samples.Count < MostSamples && seen.Add(made)) samples.Add(new TermSample(id, old, made));
                return made;
            });
            if (!touched) continue;
            questions++;
            if (QuestionTexts.SameOptions(json, term.Language)) clashes.Add(id);
        }
        return new TermPreview(questions, places, samples, clashes);
    }

    /// <returns>The questions whose options would read the same, when it can't be; else none.</returns>
    public async Task<IReadOnlyList<string>> Put(Term term, CancellationToken stop)
    {
        if ((await Preview(term, stop)).Clashes is { Count: > 0 } clashes) return clashes;
        if ((await store.Terms(stop)).FirstOrDefault(t => t.Language == term.Language && t.From == term.From) is { } there)
            there.Change(term.To, term.Endings, term.Reading);
        else store.Add(term);
        await store.Save(stop);
        await bank.Reload(stop);
        return [];
    }

    public async Task<bool> Remove(int id, CancellationToken stop)
    {
        if ((await store.Terms(stop)).FirstOrDefault(t => t.Id == id) is not { } term) return false;
        store.Remove(term);
        await store.Save(stop);
        await bank.Reload(stop);
        return true;
    }

    private async Task<IEnumerable<(string Id, JsonObject Json)>> Questions(CancellationToken stop) =>
        (await store.Served(stop)).Select(q => (q.Id, JsonNode.Parse(q.Json)!.AsObject()));
}

public sealed record WordCount(string Word, int Count);
public sealed record TermSample(string QuestionId, string Before, string After);

/// <param name="Clashes">Questions where two options would read the same.</param>
public sealed record TermPreview(int Questions, int Places, IReadOnlyList<TermSample> Samples, IReadOnlyList<string> Clashes);
