using System.Text;
using System.Text.RegularExpressions;

namespace LearnAlongAI.Domain;

/// <summary>
/// What Turkish adds to a noun: plural, whose, which case, "-dir". Taken off
/// one word and made again for another, by how that one sounds:
/// "tipinde" → "Type'ta" for one that's read "tayp".
/// </summary>
internal static partial class TurkishEnding
{
    /// <summary>Not every ending, so that "değerlendirme" isn't taken for "değer".</summary>
    public const string Any =
        "(?:l[ae]r)?(?:s?[ıiuü])?(?:n?[ıiuü]n|[yn]?[ae]|[yn][ıiuü]|n?[dt][ae]n?|y?l[ae])?(?:ki)?(?:[dt][ıiuü]r|y?[dt][ıiuü]|y?s[ae])?";

    /// <param name="plural">Of a pair like "değer tipi": in "değer tipleri" the last letter only repeats the pair's own.</param>
    public static string For(string ending, string reading, bool plural)
    {
        var parts = Parts().Match(ending);
        if (!parts.Success) return ending;
        var made = new Maker(reading);
        bool Has(string part) => parts.Groups[part].Success;

        if (Has("plural")) made.Add("lAr");
        var whose = Has("whose") && !plural;
        // Alone it may also be the accusative, which has another letter after a vowel.
        if (whose) made.Add("I", parts.Groups["whose"].Value.StartsWith('s') || Has("case") ? 's' : 'y');
        var after = whose ? 'n' : 'y';
        if (Has("of")) made.Add("In", 'n');
        else if (Has("to")) made.Add("A", after);
        else if (Has("it")) made.Add("I", after);
        else if (Has("from")) made.Add("DAn", whose ? 'n' : null);
        else if (Has("at")) made.Add("DA", whose ? 'n' : null);
        else if (Has("with")) made.Add("lA", 'y');
        if (Has("ki")) made.Add("ki");
        if (Has("is")) made.Add("DIr");
        else if (Has("was")) made.Add("DI", 'y');
        else if (Has("when")) made.Add("sA", 'y');
        return made.ToString();
    }

    private sealed class Maker(string reading)
    {
        private const string Vowels = "aıoueiöü";
        private readonly StringBuilder _made = new();
        private string _sound = Glossary.Lower(reading, "tr");

        /// <param name="between">The letter that comes between two vowels; before a consonant only 'n' does.</param>
        public void Add(string ending, char? between = null)
        {
            var open = _sound.Length > 0 && Vowels.Contains(_sound[^1]);
            if (between is { } letter && open) Put(letter);
            foreach (var sound in ending)
            {
                var vowel = _sound.LastOrDefault(Vowels.Contains, 'e');
                Put(sound switch
                {
                    'A' => "aıou".Contains(vowel) ? 'a' : 'e',
                    'I' => vowel switch { 'a' or 'ı' => 'ı', 'o' or 'u' => 'u', 'ö' or 'ü' => 'ü', _ => 'i' },
                    'D' => _sound.Length > 0 && "fstkçşhpx".Contains(_sound[^1]) ? 't' : 'd',
                    _ => sound,
                });
            }
        }

        private void Put(char letter)
        {
            _made.Append(letter);
            _sound += letter;
        }

        public override string ToString() => _made.ToString();
    }

    [GeneratedRegex("^(?<plural>l[ae]r)?(?<whose>s?[ıiuü])?(?<case>(?<of>n?[ıiuü]n)|(?<to>[yn]?[ae])|(?<it>[yn][ıiuü])|(?<from>n?[dt][ae]n)|(?<at>n?[dt][ae])|(?<with>y?l[ae]))?(?<ki>ki)?(?:(?<is>[dt][ıiuü]r)|(?<was>y?[dt][ıiuü])|(?<when>y?s[ae]))?$")]
    private static partial Regex Parts();
}
