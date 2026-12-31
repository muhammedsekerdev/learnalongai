using System.Text.Json.Nodes;
using LearnAlongAI.Application;
using LearnAlongAI.Domain;

namespace LearnAlongAI.Infrastructure.Packs;

/// <summary>The roadmaps in the packs, by the names badges have.</summary>
public sealed class Roads : IRoads
{
    public Roads(PackSource source)
    {
        var tracks = source.Index["tracks"]!.AsArray().ToDictionary(t => (string)t!["id"]!, t => t!);
        All = [.. tracks.SelectMany(track => RoadsOf(track.Key, track.Value))];

        IEnumerable<Road> RoadsOf(string id, JsonNode track)
        {
            var title = Read(track["title"]!);
            if (track["languages"]?.AsArray() is not { Count: > 0 } languages) return [new Road(id, null, title)];
            return languages.Select(l => (string)l!).Select(language =>
            {
                var spoken = Read(tracks[language]["language"]!);
                return new Road(id, language, new Both($"{title.Tr} · {spoken.Tr}", $"{title.En} · {spoken.En}"));
            });
        }
    }

    public IReadOnlyList<Road> All { get; }

    private static Both Read(JsonNode text) => new((string)text["tr"]!, (string)text["en"]!);
}
