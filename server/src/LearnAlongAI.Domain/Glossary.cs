using System.Globalization;
using System.Text;
using System.Text.RegularExpressions;

namespace LearnAlongAI.Domain;

/// <summary>"değer tipi" is shown as "Value Type" in all questions of a language.</summary>
public sealed class Term
{
    public const int Longest = 100;

    private Term() { }

    public Term(string language, string from, string to, bool endings, string? reading = null)
    {
        (Language, From) = (language, Glossary.Lower(from.Trim(), language));
        Change(to, endings, reading);
    }

    public int Id { get; private set; }

    /// <summary>"tr" or "en".</summary>
    public string Language { get; private set; } = "";

    /// <summary>One or more words, in small letters.</summary>
    public string From { get; private set; } = "";

    public string To { get; private set; } = "";

    /// <summary>Also with an ending: "değer tipinin" becomes "Value Type'ın".</summary>
    public bool Endings { get; private set; }

    /// <summary>How <see cref="To"/> is read in Turkish ("tayp"), where its letters don't say so.</summary>
    public string? Reading { get; private set; }

    public void Change(string to, bool endings, string? reading) =>
        (To, Endings, Reading) = (to.Trim(), endings, string.IsNullOrWhiteSpace(reading) ? null : reading.Trim());
}

/// <summary>
/// Puts the terms of one language into a text, in one go: the longest first,
/// and never into what another one put there. `Code` in backticks stays.
/// </summary>
public sealed partial class Glossary
{
    private const string EnglishEnding = "(?:e?s|['’]s)?";

    private readonly List<Term> _terms;
    private readonly Regex? _any;
    private readonly string _language;

    public Glossary(string language, IEnumerable<Term> terms)
    {
        _language = language;
        _terms = [.. terms.Where(t => t.Language == language).OrderByDescending(t => t.From.Length)];
        if (_terms.Count == 0) return;
        var words = _terms.Select((term, ix) => $"(?<t{ix}>{Pattern(term, ix)})");
        _any = new Regex($"(?<code>`[^`]*`)|(?<![\\p{{L}}\\p{{N}}_])(?:{string.Join('|', words)})(?![\\p{{L}}\\p{{N}}_])", RegexOptions.CultureInvariant, TimeSpan.FromSeconds(2));
    }

    private static string Pattern(Term term, int ix)
    {
        static string Words(string from) => string.Join("\\s+", from.Split(' ', StringSplitOptions.RemoveEmptyEntries).Select(Regex.Escape));

        var word = Words(term.From);
        if (!term.Endings) return word;
        if (term.Language != "tr") return $"{word}(?<e{ix}>{EnglishEnding})";
        var whole = $"{word}(?<e{ix}>['’]?{TurkishEnding.Any})";
        // "değer tipi" is "değer tipleri" when there are more.
        return term.From.Contains(' ') && term.From[^1] is 'ı' or 'i' or 'u' or 'ü'
            ? $"{whole}|{Words(term.From[..^1])}(?<p{ix}>l[ae]r[ıi]{TurkishEnding.Any})"
            : whole;
    }

    public string Apply(string text) => Apply(text, out _);

    /// <param name="places">How many were put in.</param>
    public string Apply(string text, out int places)
    {
        places = 0;
        if (_any is null) return text;
        // Small letters one for one, so that a place in one is the same in the other.
        var lower = Lower(text, _language);
        var made = new StringBuilder();
        var at = 0;
        foreach (Match match in _any.Matches(lower))
        {
            if (match.Groups["code"].Success) continue;
            var word = match.Groups.Cast<Group>().First(g => g.Success && g.Name[0] == 't');
            var term = _terms[int.Parse(word.Name[1..], CultureInfo.InvariantCulture)];
            var (ending, plural) = (match.Groups[$"e{word.Name[1..]}"].Value, match.Groups[$"p{word.Name[1..]}"].Value);
            made.Append(text, at, match.Index - at).Append(term.To);
            if (_language != "tr") made.Append(ending);
            else if ((ending + plural).TrimStart('\'', '’') is { Length: > 0 } end)
                made.Append('\'').Append(TurkishEnding.For(end, term.Reading ?? term.To, plural.Length > 0));
            at = match.Index + match.Length;
            places++;
        }
        return places == 0 ? text : made.Append(text, at, text.Length - at).ToString();
    }

    /// <summary>Small letters, one for one, the Turkish way for Turkish: I is ı there.</summary>
    public static string Lower(string text, string language) => string.Create(text.Length, (text, turkish: language == "tr"), static (to, from) =>
    {
        for (var ix = 0; ix < to.Length; ix++)
            to[ix] = from.text[ix] switch
            {
                'İ' => 'i',
                'I' when from.turkish => 'ı',
                var letter => char.ToLowerInvariant(letter),
            };
    });

    /// <summary>The words of a text in small letters, and the pairs that stand side by side.</summary>
    public static IEnumerable<string> WordsAndPairs(string text, string language)
    {
        var lower = Code().Replace(Lower(text, language), "|");
        Match? before = null;
        foreach (Match word in Word().Matches(lower))
        {
            yield return word.Value;
            if (before is not null && word.Index == before.Index + before.Length + 1 && lower[word.Index - 1] == ' ')
                yield return $"{before.Value} {word.Value}";
            before = word;
        }
    }

    [GeneratedRegex("`[^`]*`")]
    private static partial Regex Code();

    [GeneratedRegex(@"\p{L}[\p{L}\p{N}_]+(?:['’]\p{L}+)?")]
    private static partial Regex Word();
}
