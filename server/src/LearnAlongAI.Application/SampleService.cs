using LearnAlongAI.Domain;

namespace LearnAlongAI.Application;

/// <summary>A question to try on the site, without joining.</summary>
public sealed class SampleService(ICatalog catalog)
{
    /// <summary>
    /// One of a roadmap's questions at random, as hard as the rank: Junior's are of levels 1 and 2.
    /// Not <paramref name="not"/>, the one shown now, unless there's no other. None for a roadmap or a rank there isn't.
    /// </summary>
    public Sample? Any(string track, string rank, string? not)
    {
        int[] levels = rank switch
        {
            "junior" => [1, 2],
            "middle" => [3],
            "senior" => [4],
            _ => [],
        };
        if (levels.Length == 0 || !catalog.Tracks.Contains(track)) return null;

        var all = catalog.TopicsOf([new Roadmap(track, null, "senior")])
            .SelectMany(topic => catalog.SamplesOf(topic.Id))
            .Where(question => levels.Contains(question.Level))
            .ToList();
        var others = all.FindAll(question => question.Id != not);
        var from = others.Count > 0 ? others : all;
        return from.Count > 0 ? from[Random.Shared.Next(from.Count)] : null;
    }
}
