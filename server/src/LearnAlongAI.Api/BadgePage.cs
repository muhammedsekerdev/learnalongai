using LearnAlongAI.Application;
using LearnAlongAI.Domain;
using static LearnAlongAI.Api.Pages;
using Both = LearnAlongAI.Api.Pages.Both;

namespace LearnAlongAI.Api;

/// <summary>Where a badge leads: whose it is, how it was earned, and what it doesn't prove.</summary>
internal static class BadgePage
{
    private static readonly string[] Colors = ["bronze", "silver", "gold", "violet"];

    private static readonly string More = $"""<p class="small"><a href="/">{Say("LearnAlongAI nedir?", "What is LearnAlongAI?")}</a></p>""";

    /// <summary>Its place in <see cref="BadgeArt.Ranks"/>.</summary>
    public static int RankAt(string rank) => Array.FindIndex(BadgeArt.Ranks, r => r.Equals(rank, StringComparison.OrdinalIgnoreCase));

    public static IResult Shown(HttpContext http, string code, ShownBadge shown)
    {
        var (badge, name, at) = (shown.Badge, Html(shown.Name), RankAt(shown.Badge.Rank));
        var rank = BadgeArt.Ranks[at];
        var title = badge.EarnedOn is null
            ? new Both($"{rank} yolunda · {badge.Road.Title.Tr}", $"On the way to {rank} · {badge.Road.Title.En}")
            : new Both($"{rank} · {badge.Road.Title.Tr}", $"{rank} · {badge.Road.Title.En}");
        var topics = $"{badge.Green} / {badge.Topics}";
        var facts = badge.EarnedOn is { } day
            ? $"""
                {Fact("gold", Calendar, new("Alındığı tarih", "Earned on"), new(BadgeArt.Date(day, true), BadgeArt.Date(day, false)))}
                {Fact("green", Check, new("Tamamlanan konular", "Topics completed"), new(topics, topics))}
                {Fact("blue", Clock, new("Nasıl doğrulandı", "How it was verified"), new(
                    $"Her konuda sorular, sunucumuzun saatiyle artan aralıklarla, en az {FewestDays} günde doğru cevaplandı.",
                    $"Questions on every topic were answered correctly, at growing intervals by our server's clock, over at least {FewestDays} days."))}
                """
            : $"""
                {Fact("silver", Clock, new("Nasıl kazanılır", "How it is earned"), new(
                    $"Her konuda sorular, sunucumuzun saatiyle artan aralıklarla, en az {FewestDays} günde doğru cevaplanınca.",
                    $"Once questions on every topic are answered correctly, at growing intervals by our server's clock, over at least {FewestDays} days."))}
                {Fact("silver", Stripes, new("Tamamlanan konular", "Topics completed"), new(topics, topics))}
                {Fact("silver", Stripes, new("Tamamlanan tekrarlar", "Repeats completed"), new(BadgeArt.Percent(badge.Percent, true), BadgeArt.Percent(badge.Percent, false)))}
                """;
        var yet = badge.EarnedOn is null ? $"""<p class="yet">{Say("Henüz kazanılmadı", "Not earned yet")}</p>""" : "";
        return Whole(http, new Both(Html(title.Turkish), Html(title.English)), $"""
            <section class="panel {(badge.EarnedOn is null ? "silver" : Colors[at])}">
            {yet}
            {Say(Picture(code, "tr", title.Turkish), Picture(code, "en", title.English))}
            <div class="hero"><img class="face" src="https://avatars.githubusercontent.com/u/{shown.GitHubId}?s=144" alt=""><div><h1><a href="https://github.com/{Uri.EscapeDataString(shown.Name)}" rel="nofollow noopener">@{name}</a></h1><p>{Say(Html(title.Turkish), Html(title.English))}</p></div></div>
            <ul class="facts">{facts}</ul>
            <p class="limit">{Say(
                "Sorular ve cevaplar herkese açıktır; cevaplara bakılıp bakılmadığını bilemeyiz.",
                "The questions and answers are public; we can't know whether someone looked them up.")}</p>
            </section>
            {More}
            """);
    }

    /// <summary>For a hidden or deleted badge and an address that never was: it doesn't say which.</summary>
    public static IResult None(HttpContext http) => Whole(http, new("404", "404"), $"""
        <section class="panel silver">
        <div class="hero">{Shield("silver", "")}<div><h1>{Say("Bu adreste açık bir rozet yok", "There is no public badge here")}</h1></div></div>
        </section>
        {More}
        """, StatusCodes.Status404NotFound);

    /// <summary>From the first answer to the last repeat.</summary>
    private static readonly int FewestDays = Enumerable.Range(1, Rules.Repeats).Sum(Rules.DaysUntilRepeat);

    private static string Picture(string code, string language, string words) =>
        $"""<picture class="badge"><source srcset="/b/{code}.svg?lang={language}&amp;theme=light" media="(prefers-color-scheme: light)"><img src="/b/{code}.svg?lang={language}" alt="{Html(words)}" loading="lazy"></picture>""";
}
