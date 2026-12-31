using System.Text.Json.Nodes;

namespace LearnAlongAI.Application;

/// <summary>The texts of a question's JSON that people read. Its code isn't one.</summary>
public static class QuestionTexts
{
    /// <summary>Goes over each text of a language, "tr" or "en".</summary>
    public static void Each(JsonObject question, string language, Func<string, string> change)
    {
        foreach (var both in Both(question))
            if ((string?)both[language] is { } text)
                both[language] = change(text);
    }

    /// <summary>Whether two options read the same in a language.</summary>
    public static bool SameOptions(JsonObject question, string language)
    {
        var options = question["options"]?.AsArray().Select(o => (string?)o![language]).ToList() ?? [];
        return options.Distinct().Count() < options.Count;
    }

    private static List<JsonObject> Both(JsonObject question)
    {
        var all = new List<JsonNode?> { question["text"], question["why"] };
        all.AddRange(question["options"]?.AsArray() ?? []);
        all.AddRange(question["points"]?.AsArray() ?? []);
        return [.. all.OfType<JsonObject>()];
    }
}
