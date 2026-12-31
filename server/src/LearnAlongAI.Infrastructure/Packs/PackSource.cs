using System.Text.Json;
using System.Text.Json.Nodes;
using LearnAlongAI.Application;

namespace LearnAlongAI.Infrastructure.Packs;

/// <summary>
/// The packs folder that tools/build.mjs writes, read once at the start:
/// the roadmaps, branches and topics, and the questions to begin with.
/// </summary>
public sealed class PackSource
{
    private const int Format = 1;

    public PackSource(string folder)
    {
        Index = Read(Path.Combine(folder, "index.json"));
        if ((int?)Index["format"] != Format)
            throw new InvalidDataException($"index.json has format {Index["format"]}, this version reads {Format}.");
        Packs = Index["packs"]!.AsArray().Select(p => (string)p!["id"]!).ToDictionary(id => id, id => Read(Path.Combine(folder, $"{id}.json")));
    }

    public JsonObject Index { get; }
    public IReadOnlyDictionary<string, JsonObject> Packs { get; }

    /// <summary>Every question with its place.</summary>
    public IEnumerable<(string Id, string Pack, string Topic, int Order, string Json)> Questions() =>
        from pack in Packs
        from topic in TopicsOf(pack.Value)
        from question in topic["questions"]!.AsArray().Select((node, order) => (node: node!, order))
        select ((string)question.node["id"]!, pack.Key, (string)topic["id"]!, question.order, question.node.ToJsonString(QuestionEdit.Json));

    internal static IEnumerable<JsonObject> TopicsOf(JsonObject pack) =>
        pack["branches"]!.AsArray().SelectMany(b => b!["topics"]!.AsArray()).Select(t => t!.AsObject());

    private static JsonObject Read(string file)
    {
        using var stream = File.OpenRead(file);
        return JsonNode.Parse(stream)?.AsObject() ?? throw new InvalidDataException($"{file} is empty.");
    }
}
