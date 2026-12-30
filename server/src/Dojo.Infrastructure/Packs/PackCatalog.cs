using System.Text.Json;
using System.Text.Json.Serialization;
using Dojo.Application;
using Dojo.Domain;

namespace Dojo.Infrastructure.Packs;

/// <summary>
/// The packs folder that tools/build.mjs writes, read once at the start. The
/// roadmaps are put together as in extension/engine/src/packs.rs.
/// </summary>
public sealed class PackCatalog : ICatalog
{
    private const int Format = 1;
    private static readonly string[] Ranks = ["junior", "middle", "senior"];

    private static readonly JsonSerializerOptions Json = new(JsonSerializerDefaults.Web)
    {
        Converters = { new JsonStringEnumConverter() },
    };

    private readonly Dictionary<string, Topic> _topics = [];
    private readonly Dictionary<string, TrackFile> _tracks;
    private readonly Dictionary<string, int> _times = [];

    public PackCatalog(string folder)
    {
        var index = Read<IndexFile>(Path.Combine(folder, "index.json"));
        if (index.Format != Format)
            throw new InvalidDataException($"index.json has format {index.Format}, this version reads {Format}.");

        foreach (var pack in index.Packs)
        foreach (var topic in Read<PackFile>(Path.Combine(folder, $"{pack.Id}.json")).Branches.SelectMany(b => b.Topics))
        {
            var questions = topic.Questions
                .Where(q => q.Kind == "choice")
                .Select(q => new Question(q.Id, q.Level, q.Text, q.Code, q.Options!, q.Answer, q.Why!));
            _topics.Add(topic.Id, new Topic(topic.Id, topic.Title, topic.Docs, [.. questions]));
        }

        _tracks = index.Tracks.ToDictionary(t => t.Id);
        // The easiest rank wins if a topic ever has two.
        for (var rank = 0; rank < Ranks.Length; rank++)
        foreach (var id in index.Tracks.SelectMany(t => t.Asks(rank)))
            _times.TryAdd(id, 1 << rank);
    }

    public IReadOnlyList<string> Tracks => [.. _tracks.Keys];

    public Topic? Topic(string id) => _topics.GetValueOrDefault(id);

    public int Times(string topic) => _times.GetValueOrDefault(topic, 1);

    public IReadOnlyList<Topic> TopicsOf(IReadOnlyList<Roadmap> roadmaps)
    {
        var seen = new HashSet<string>();
        var topics = new List<Topic>();
        for (var rank = 0; rank < Ranks.Length; rank++)
        {
            var lists = roadmaps
                .Where(roadmap => Array.IndexOf(Ranks, roadmap.Rank) is var goal && (goal < 0 || goal >= rank))
                .Select(roadmap => Sources(roadmap).SelectMany(t => t.Asks(rank)).ToList())
                .ToList();
            // A topic of each roadmap in turn, so none waits for another to end.
            for (var at = 0; at < lists.Select(l => l.Count).DefaultIfEmpty().Max(); at++)
            foreach (var list in lists.Where(l => at < l.Count))
            {
                if (seen.Add(list[at]) && _topics.TryGetValue(list[at], out var topic)) topics.Add(topic);
            }
        }
        return topics;
    }

    private IEnumerable<TrackFile> Sources(Roadmap roadmap)
    {
        if (!_tracks.TryGetValue(roadmap.Track, out var track)) yield break;
        if (roadmap.Language is { } language && track.Languages?.Contains(language) == true && _tracks.TryGetValue(language, out var spoken))
            yield return spoken;
        yield return track;
    }

    private static T Read<T>(string file)
    {
        using var stream = File.OpenRead(file);
        return JsonSerializer.Deserialize<T>(stream, Json) ?? throw new InvalidDataException($"{file} is empty.");
    }

    private sealed record IndexFile(int Format, List<PackInfo> Packs, List<TrackFile> Tracks);
    private sealed record PackInfo(string Id);

    private sealed record TrackFile(string Id, List<string>? Languages, List<string>? Junior, List<string>? Middle, List<string>? Senior)
    {
        public List<string> Asks(int rank) => (rank switch { 0 => Junior, 1 => Middle, _ => Senior }) ?? [];
    }

    private sealed record PackFile(List<BranchFile> Branches);
    private sealed record BranchFile(List<TopicFile> Topics);
    private sealed record TopicFile(string Id, Both Title, List<string> Docs, List<QuestionFile> Questions);
    private sealed record QuestionFile(string Id, string Kind, int Level, Both Text, string? Code, List<Both>? Options, int Answer, Both? Why);
}
