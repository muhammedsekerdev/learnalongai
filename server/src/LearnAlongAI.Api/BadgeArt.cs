using System.Globalization;
using System.Text;

namespace LearnAlongAI.Api;

/// <summary>
/// The badges, drawn as pictures for a README. A README shows them through an
/// img, where no script, style sheet or font from outside works, so everything
/// is in shapes and attributes, and the font is one the reader has.
/// The shield is the panel's own (claude/hooks/art.ts).
/// </summary>
internal static class BadgeArt
{
    private const string Font = "'Segoe UI',-apple-system,'Helvetica Neue',Helvetica,Arial,sans-serif";
    private const string Shield = "M26 5l17 6v14c0 11-7 18-17 22C16 43 9 36 9 25V11z";
    private const string Check = "M3.200 7.300l2.600 2.600 5-5.600";

    /// <summary>The Ninja's is drawn, but nobody can earn it yet: see <see cref="Application.BadgeService"/>.</summary>
    public static readonly string[] Ranks = ["Junior", "Middle", "Senior", "Ninja"];

    // Not from the system: a server without languages installed has no Turkish months.
    private static readonly string[] TurkishMonths = ["Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim", "Kasım", "Aralık"];
    private static readonly string[] EnglishMonths = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

    /// <summary>Metal: the shield's, and the words' on a dark and on a light plate.</summary>
    private static readonly (string Metal, string OnDark, string OnLight)[] Metals =
        [("#d08a4e", "#eeb088", "#8a4a17"), ("#b3c0d1", "#d5deea", "#4c5a6e"), ("#f3c552", "#f7d272", "#7a5400"), ("#d96bff", "#e4a5ff", "#8420ad")];

    private sealed record Plate(string Back, string Text, string Dim, string Good, string Line);
    private static readonly Plate Dark = new("#1d1f27", "#f0f1f6", "#b1b5c3", "#7fd08c", "#5b6072");
    private static readonly Plate Light = new("#ffffff", "#191b24", "#575b69", "#23703a", "#9296a6");

    /// <summary>The large one: 96 high.</summary>
    public static string Card(int rankAt, string trackName, string name, DateOnly earned, bool turkish, bool light)
    {
        var plate = light ? Light : Dark;
        var (metal, dark, onLight) = Metals[rankAt];
        var ink = light ? onLight : dark;
        var rank = Ranks[rankAt];
        var proof = turkish ? "Doğrulandı" : "Verified";
        var foot = $"@{name} · {Date(earned, turkish)}";
        var top = Wide(rank, 25, true) + 28 + Wide(proof, 12.5, true) + 18;
        var width = (int)Math.Ceiling(98 + Math.Max(top, Math.Max(Wide(trackName, 16, true), Wide(foot, 13, false))) + 18);
        var frame = rankAt == 3 ? "url(#edge)" : metal;
        return Svg(width, 96, $"LearnAlongAI: {rank}, {trackName}, @{name}", $"""
            {Defs(metal, rankAt)}
            <rect x="1" y="1" width="{width - 2}" height="94" rx="14" fill="{plate.Back}"/>
            <rect x="1" y="1" width="{width - 2}" height="94" rx="14" fill="url(#tint)" stroke="{frame}" stroke-width="{(rankAt >= 2 ? 2 : 1.5).ToString(CultureInfo.InvariantCulture)}"/>
            <g transform="translate(10 11) scale(1.420)">{Medal(rankAt, metal, full: true)}</g>
            {Text(98, 36, 25, 800, ink, rank)}
            <g transform="translate({N(width - 18 - Wide(proof, 12.5, true) - 18)} 20.500)"><circle cx="7" cy="7" r="7" fill="{plate.Good}"/><path d="{Check}" stroke="{plate.Back}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></g>
            {Text(width - 18 - Wide(proof, 12.5, true), 32, 12.5, 600, plate.Good, proof)}
            {Text(98, 59, 16, 600, plate.Text, trackName)}
            {Text(98, 80, 13, 400, plate.Dim, foot)}
            """);
    }

    /// <summary>The small one, to stand in a row with others: 28 high.</summary>
    public static string Strip(int rankAt, string trackName, string name, bool turkish, bool light)
    {
        var plate = light ? Light : Dark;
        var (metal, dark, onLight) = Metals[rankAt];
        var (rank, at) = (Ranks[rankAt], $"@{name}");
        var track = 32 + Wide(rank, 13, true) + 8;
        var who = track + Wide(trackName, 13, false) + 10;
        var width = (int)Math.Ceiling(who + Wide(at, 13, false) + 10);
        return Svg(width, 28, $"LearnAlongAI: {rank}, {trackName}, {at}", $"""
            {Defs(metal, rankAt)}
            <rect x=".75" y=".75" width="{N(width - 1.5)}" height="26.500" rx="7" fill="{plate.Back}"/>
            <rect x=".75" y=".75" width="{N(width - 1.5)}" height="26.500" rx="7" fill="url(#tint)" stroke="{(rankAt == 3 ? "url(#edge)" : metal)}" stroke-width="1.500"/>
            <g transform="translate(4 1) scale(.5)">{Medal(rankAt, metal, full: false)}</g>
            {Text(32, 18.5, 13, 700, light ? onLight : dark, rank)}
            {Text(track, 18.5, 13, 400, plate.Text, trackName)}
            {Text(who, 18.5, 13, 400, plate.Dim, at)}
            """);
    }

    /// <summary>On the way: no metal, no tick, a broken frame, and it says so in words.</summary>
    public static string OnTheWay(int rank, string trackName, string name, int green, int of, int percent, bool turkish, bool light)
    {
        var plate = light ? Light : Dark;
        var title = turkish ? $"{Ranks[rank]} yolunda" : $"On the way to {Ranks[rank]}";
        var foot = $"@{name} · {green} / {of} {(turkish ? "konu" : "topics")} · {Percent(percent, turkish)}";
        var width = (int)Math.Ceiling(98 + Math.Max(150, Math.Max(Wide(title, 17, true), Math.Max(Wide(trackName, 15, false), Wide(foot, 13, false)))) + 18);
        var bar = width - 98 - 18;
        return Svg(width, 96, $"LearnAlongAI: {title}, {trackName}, @{name}", $"""
            <rect x="1" y="1" width="{width - 2}" height="94" rx="14" fill="{plate.Back}" stroke="{plate.Line}" stroke-width="1.500" stroke-dasharray="5 5"/>
            <path transform="translate(10 11) scale(1.420)" d="{Shield}" stroke="{plate.Line}" stroke-width="1.800" stroke-dasharray="3.500 3.500" stroke-linejoin="round"/>
            {Text(98, 29, 17, 600, plate.Text, title)}
            {Text(98, 48, 15, 400, plate.Dim, trackName)}
            <rect x="98" y="57" width="{bar}" height="6" rx="3" fill="{plate.Line}" fill-opacity=".4"/>
            <rect x="98" y="57" width="{N(bar * percent / 100.0)}" height="6" rx="3" fill="{plate.Dim}"/>
            {Text(98, 82, 13, 400, plate.Dim, foot)}
            """);
    }

    /// <summary>The small one on the way.</summary>
    public static string OnTheWayStrip(int rank, string trackName, string name, int percent, bool turkish, bool light)
    {
        var plate = light ? Light : Dark;
        var title = turkish ? $"{Ranks[rank]} yolunda" : $"On the way to {Ranks[rank]}";
        var who = $"@{name} · {Percent(percent, turkish)}";
        var track = 32 + Wide(title, 13, true) + 8;
        var last = track + Wide(trackName, 13, false) + 10;
        var width = (int)Math.Ceiling(last + Wide(who, 13, false) + 10);
        return Svg(width, 28, $"LearnAlongAI: {title}, {trackName}, @{name}", $"""
            <rect x=".75" y=".75" width="{N(width - 1.5)}" height="26.500" rx="7" fill="{plate.Back}" stroke="{plate.Line}" stroke-width="1.500" stroke-dasharray="4 4"/>
            <path transform="translate(4 1) scale(.5)" d="{Shield}" stroke="{plate.Line}" stroke-width="3" stroke-dasharray="6 5" stroke-linejoin="round"/>
            {Text(32, 18.5, 13, 600, plate.Text, title)}
            {Text(track, 18.5, 13, 400, plate.Dim, trackName)}
            {Text(last, 18.5, 13, 400, plate.Dim, who)}
            """);
    }

    public static string Percent(int percent, bool turkish) => turkish ? $"%{percent}" : $"{percent}%";

    private static string Defs(string metal, int rank) => $"""
        <defs><linearGradient id="fill" x1="0" y1="0" x2="0" y2="1"><stop stop-color="{metal}"/><stop offset="1" stop-color="{metal}" stop-opacity=".45"/></linearGradient>
        <linearGradient id="tint" x1="0" y1="0" x2="1" y2="0"><stop stop-color="{metal}" stop-opacity="{(rank == 3 ? ".34" : ".22")}"/><stop offset=".75" stop-color="{metal}" stop-opacity="0"/></linearGradient>
        <linearGradient id="edge" x1="0" y1="0" x2="1" y2="1"><stop stop-color="#d96bff"/><stop offset="1" stop-color="#5b8cff"/></linearGradient></defs>
        """;

    /// <summary>A stripe for each rank, leaves around the Senior's, and a throwing star for the Ninja.</summary>
    private static string Medal(int rank, string metal, bool full)
    {
        var stroke = full ? "3" : "4";
        var sign = rank == 3
            ? """<path d="M26 11l3.600 9.400L39 24l-9.400 3.600L26 37l-3.600-9.400L13 24l9.400-3.600z" fill="#fff"/><circle cx="26" cy="24" r="2.600" fill="#5a2a75"/>"""
            : string.Concat(Enumerable.Range(0, rank + 1).Select(ix =>
                $"""<path d="M18 {N(23 + rank * 3.2 - ix * 6.8)}l8 5 8-5" stroke="#fff" stroke-width="{stroke}" stroke-linecap="round" stroke-linejoin="round"/>"""));
        var leaves = rank == 2 && full
            ? """<g fill="#f3c552"><path id="l" d="M6.500 16c-3.500 1.500-4 5-2.500 7.500 2.500-1.500 3.500-4.500 2.500-7.500zM6.500 25.500c-3.500.5-5 3.500-4 6.500 3-.8 4.500-3.500 4-6.500zM10 34.500c-3.500-.5-6 1.500-6 4.500 3 .5 5.500-1.200 6-4.500zM16 41.500c-3-1.500-6-.5-7 2.500 2.800 1.200 5.500.2 7-2.500z"/><use href="#l" transform="matrix(-1 0 0 1 52 0)"/></g>"""
            : "";
        return $"""{leaves}<path d="{Shield}" fill="#1d1f27"/><path d="{Shield}" fill="url(#fill)" stroke="{metal}" stroke-width="2.200" stroke-linejoin="round"/>{sign}""";
    }

    private static string Svg(int width, int height, string title, string body) =>
        $"""<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}" fill="none" role="img"><title>{Escape(title)}</title>{body}</svg>""";

    private static string Text(double x, double y, double size, int weight, string color, string words) =>
        $"""<text x="{N(x)}" y="{N(y)}" font-family="{Font}" font-size="{N(size)}" font-weight="{weight}" fill="{color}">{Escape(words)}</text>""";

    /// <summary>About how wide the words are: a little more than in any of the fonts, so nothing is cut.</summary>
    private static double Wide(string words, double size, bool bold) => size * (bold ? 1.07 : 1) * words.Sum(c => c switch
    {
        'i' or 'l' or 'j' or 'ı' or '.' or ' ' or '·' or '-' or '/' => 0.32,
        'f' or 't' or 'r' or 'I' => 0.42,
        'm' or 'w' or 'M' or 'W' => 0.92,
        '@' => 1.02,
        _ when char.IsUpper(c) => 0.72,
        _ => 0.59,
    });

    public static string Date(DateOnly day, bool turkish) => $"{day.Day} {(turkish ? TurkishMonths : EnglishMonths)[day.Month - 1]} {day.Year}";

    private static string N(double number) => number.ToString("0.##", CultureInfo.InvariantCulture);

    /// <summary>For text and attributes; characters XML doesn't allow at all are left out.</summary>
    private static string Escape(string words)
    {
        var safe = new StringBuilder(words.Length);
        foreach (var rune in words.EnumerateRunes())
            safe.Append(rune.Value switch
            {
                '&' => "&amp;", '<' => "&lt;", '>' => "&gt;", '"' => "&quot;", '\'' => "&#39;",
                < 0x20 or 0xFFFE or 0xFFFF => "",
                _ => rune.ToString(),
            });
        return safe.ToString();
    }
}
