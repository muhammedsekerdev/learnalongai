using System.Text.Encodings.Web;
using System.Text.Json;
using System.Text.Json.Nodes;
using LearnAlongAI.Domain;

namespace LearnAlongAI.Application;

/// <summary>What the panel changes about a question. The kind and the id stay.</summary>
public sealed record QuestionEdit(
    int Level, Both? Text, string? Code, IReadOnlyList<Both?>? Options, int? Answer, Both? Why, IReadOnlyList<Both?>? Points, bool Hidden)
{
    private const int LongestText = 4000;

    /// <summary>As the packs have it: letters as they are, so that they can be searched.</summary>
    public static readonly JsonSerializerOptions Json = new(JsonSerializerDefaults.Web) { Encoder = JavaScriptEncoder.UnsafeRelaxedJsonEscaping };

    /// <summary>
    /// Goes over <paramref name="current"/>. The rules are those of tools/build.mjs.
    /// </summary>
    /// <returns>The new JSON, or what's wrong ("options-same").</returns>
    public (string? Json, string? Problem) Over(string current)
    {
        var question = JsonNode.Parse(current)!.AsObject();
        if (Level is < 1 or > Rules.Hardest) return (null, "level");
        if (!Good(Text)) return (null, "text");
        if (Code?.Length > LongestText) return (null, "code");
        question["level"] = Level;
        question["text"] = Node(Clean(Text!));
        if (string.IsNullOrWhiteSpace(Code)) question.Remove("code");
        else question["code"] = Code.ReplaceLineEndings("\n").TrimEnd();

        if ((string?)question["kind"] == "choice")
        {
            if (Options is not { Count: >= 3 and <= 6 } || !Options.All(Good)) return (null, "options");
            var options = Options.Select(o => Clean(o!)).ToList();
            if (options.DistinctBy(o => o.Tr).Count() < options.Count || options.DistinctBy(o => o.En).Count() < options.Count) return (null, "options-same");
            if (Answer is not { } answer || answer < 0 || answer >= options.Count) return (null, "answer");
            if (!Good(Why)) return (null, "why");
            question["options"] = Node(options);
            question["answer"] = answer;
            question["why"] = Node(Clean(Why!));
        }
        else
        {
            if (Points is not { Count: >= 2 and <= 12 } || !Points.All(Good)) return (null, "points");
            question["points"] = Node(Points.Select(p => Clean(p!)));
        }
        return (question.ToJsonString(Json), null);
    }

    private static bool Good(Both? both) =>
        both is not null && !string.IsNullOrWhiteSpace(both.Tr) && !string.IsNullOrWhiteSpace(both.En)
        && both.Tr.Length <= LongestText && both.En.Length <= LongestText;

    private static Both Clean(Both both) => new(both.Tr.Trim(), both.En.Trim());

    private static JsonNode Node<T>(T value) => JsonSerializer.SerializeToNode(value, Json)!;
}
