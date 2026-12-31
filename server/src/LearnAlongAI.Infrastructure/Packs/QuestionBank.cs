using System.Collections.Frozen;
using System.Security.Cryptography;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using LearnAlongAI.Application;
using LearnAlongAI.Domain;
using LearnAlongAI.Infrastructure.Data;
using Microsoft.EntityFrameworkCore;
using Microsoft.Extensions.DependencyInjection;

namespace LearnAlongAI.Infrastructure.Packs;

/// <summary>
/// The packs with the questions of the database, kept in memory: what editors
/// download, and what answers are checked against. A change in the panel
/// makes a new one. The roadmaps are put together as in
/// extension/engine/src/packs.rs.
/// </summary>
public sealed class QuestionBank(PackSource source, IServiceScopeFactory scopes) : ICatalog, IPackFiles, IBankReload
{
    private static readonly string[] Ranks = ["junior", "middle", "senior"];

    private readonly SemaphoreSlim _one = new(1);
    private volatile Shown? _shown;

    private Shown Now => _shown ?? throw new InvalidOperationException("The questions aren't loaded yet.");

    public IReadOnlyList<string> Tracks => Now.TrackIds;
    public IReadOnlyList<TopicInfo> Topics => Now.Infos;
    public PackFile? File(string name) => Now.Files.GetValueOrDefault(name);
    public Topic? Topic(string id) => Now.Topics.GetValueOrDefault(id);
    public IReadOnlyList<Sample> SamplesOf(string topic) => Now.Samples.GetValueOrDefault(topic, []);
    public int Times(string topic) => Now.Times.GetValueOrDefault(topic, 1);

    public IReadOnlyList<Topic> TopicsOf(IReadOnlyList<Roadmap> roadmaps)
    {
        var now = Now;
        var seen = new HashSet<string>();
        var topics = new List<Topic>();
        for (var rank = 0; rank < Ranks.Length; rank++)
        {
            foreach (var roadmap in roadmaps)
            {
                if (Array.IndexOf(Ranks, roadmap.Rank) is >= 0 and var goal && goal < rank) continue;
                foreach (var id in Sources(now, roadmap).SelectMany(track => Asks(track, rank)))
                    if (seen.Add(id) && now.Topics.TryGetValue(id, out var topic)) topics.Add(topic);
            }
        }
        return topics;
    }

    /// <summary>
    /// Takes the packs into the database: new questions come in, changed ones
    /// follow, and those the packs dropped go, unless they were edited or
    /// reported. Edits made in the panel stay.
    /// </summary>
    public async Task Import(AppDb db, CancellationToken stop)
    {
        var stored = await db.Questions.ToDictionaryAsync(q => q.Id, stop);
        foreach (var (id, pack, topic, order, json) in source.Questions())
        {
            if (stored.Remove(id, out var question)) question.Follow(pack, topic, order, json);
            else db.Add(new StoredQuestion(id, pack, topic, order, json));
        }
        var reported = await db.Reports.Select(r => r.QuestionId).Distinct().ToListAsync(stop);
        foreach (var question in stored.Values)
        {
            if (question.Edit is null && !reported.Contains(question.Id)) db.Remove(question);
            else question.Leave();
        }
        await db.SaveChangesAsync(stop);
    }

    public async Task Reload(CancellationToken stop)
    {
        await _one.WaitAsync(stop);
        try
        {
            await using var scope = scopes.CreateAsyncScope();
            var db = scope.ServiceProvider.GetRequiredService<AppDb>();
            var store = scope.ServiceProvider.GetRequiredService<IBankStore>();
            var questions = await store.Served(stop);
            var terms = await store.Terms(stop);
            var weights = await db.Weights.AsNoTracking().ToDictionaryAsync(w => w.TopicId, w => w.Times, stop);
            _shown = Build(questions.ToLookup(q => q.TopicId, q => q.Json), weights, [new("tr", new Glossary("tr", terms)), new("en", new Glossary("en", terms))]);
        }
        finally
        {
            _one.Release();
        }
    }

    private Shown Build(ILookup<string, string> questions, Dictionary<string, int> weights, KeyValuePair<string, Glossary>[] glossaries)
    {
        var index = source.Index.DeepClone().AsObject();
        var tracks = index["tracks"]!.AsArray().Select(t => t!.AsObject()).ToList();

        // The easiest rank wins if a topic ever has two.
        var rankTimes = new Dictionary<string, int>();
        for (var rank = 0; rank < Ranks.Length; rank++)
        foreach (var id in tracks.SelectMany(t => Asks(t, rank)))
            rankTimes.TryAdd(id, 1 << rank);

        var files = new Dictionary<string, PackFile>();
        var topics = new Dictionary<string, Topic>();
        var samples = new Dictionary<string, IReadOnlyList<Sample>>();
        var infos = new List<TopicInfo>();
        var times = new Dictionary<string, int>();
        foreach (var info in index["packs"]!.AsArray().Select(p => p!.AsObject()))
        {
            var id = (string)info["id"]!;
            var pack = source.Packs[id].DeepClone().AsObject();
            var count = 0;
            foreach (var topic in PackSource.TopicsOf(pack))
            {
                var topicId = (string)topic["id"]!;
                var nodes = questions[topicId].Select(json =>
                {
                    var question = JsonNode.Parse(json)!.AsObject();
                    foreach (var (language, glossary) in glossaries) QuestionTexts.Each(question, language, glossary.Apply);
                    return (JsonNode?)question;
                }).ToArray();
                topic["questions"] = new JsonArray(nodes);
                count += nodes.Length;

                var read = topic.Deserialize<TopicJson>(QuestionEdit.Json)!;
                var choices = read.Questions.Where(q => q.Kind == "choice").ToList();
                topics.Add(topicId, new Topic(topicId, read.Title, [.. choices.Select(q => new Question(q.Id, q.Level, q.Options!, q.Answer))]));
                samples.Add(topicId, [.. choices.Select(q => new Sample(q.Id, read.Title, q.Level, q.Text, q.Code, q.Since, q.Options!, q.Answer, q.Why!))]);
                var byRank = rankTimes.GetValueOrDefault(topicId, 1);
                times[topicId] = weights.GetValueOrDefault(topicId, byRank);
                infos.Add(new TopicInfo(topicId, id, read.Title, nodes.Length, byRank, times[topicId]));
            }
            var file = Pack(pack);
            files.Add(id, file);
            (info["questions"], info["bytes"], info["sha256"]) = (count, file.Bytes.Length, file.Sha256);
        }
        // Only the topics whose points were changed here; the editor knows the ranks'.
        index["times"] = new JsonObject(weights.Where(w => times.ContainsKey(w.Key)).OrderBy(w => w.Key, StringComparer.Ordinal)
            .Select(w => KeyValuePair.Create(w.Key, (JsonNode?)JsonValue.Create(w.Value))));
        files.Add("index", Pack(index));

        return new Shown(files.ToFrozenDictionary(), topics.ToFrozenDictionary(), samples.ToFrozenDictionary(), times.ToFrozenDictionary(), infos,
            [.. tracks.Select(t => (string)t["id"]!)], tracks.ToFrozenDictionary(t => (string)t["id"]!));
    }

    private static PackFile Pack(JsonObject json)
    {
        var bytes = Encoding.UTF8.GetBytes(json.ToJsonString(QuestionEdit.Json));
        return new PackFile(bytes, Convert.ToHexStringLower(SHA256.HashData(bytes)));
    }

    private static IEnumerable<string> Asks(JsonObject track, int rank) =>
        track[Ranks[rank]]?.AsArray().Select(id => (string)id!) ?? [];

    private static IEnumerable<JsonObject> Sources(Shown now, Roadmap roadmap)
    {
        if (!now.Tracks.TryGetValue(roadmap.Track, out var track)) yield break;
        if (roadmap.Language is { } language && track["languages"]?.AsArray().Any(l => (string?)l == language) == true && now.Tracks.TryGetValue(language, out var spoken))
            yield return spoken;
        yield return track;
    }

    private sealed record Shown(
        FrozenDictionary<string, PackFile> Files, FrozenDictionary<string, Topic> Topics,
        FrozenDictionary<string, IReadOnlyList<Sample>> Samples, FrozenDictionary<string, int> Times,
        IReadOnlyList<TopicInfo> Infos, IReadOnlyList<string> TrackIds, FrozenDictionary<string, JsonObject> Tracks);

    private sealed record TopicJson(string Id, Both Title, List<QuestionJson> Questions);
    private sealed record QuestionJson(string Id, string Kind, int Level, Both Text, string? Code, string? Since, List<Both>? Options, int Answer, Both? Why);
}
