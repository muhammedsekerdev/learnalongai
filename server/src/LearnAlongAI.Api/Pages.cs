using System.Text;
using System.Text.Encodings.Web;

namespace LearnAlongAI.Api;

/// <summary>
/// The few pages a browser sees while signing in. Both languages are in them;
/// language.js shows the one chosen, learnalongai.css hides the other. They look like
/// LearnAlongAI's panel in the editors: soft colors, a sign on a tile, thin frames.
/// </summary>
public static class Pages
{
    public static IResult Confirm(HttpContext http, string id, string name, string code)
    {
        var (safeId, safeName, safeCode) = (Html(id), Html(name), Html(code));
        return Page(http, "gold", Shield("gold", Stripes), new("Sıralamaya katıl", "Join the ranking"), $"""
            <p>{Say($"<strong>@{safeName}</strong> olarak katılıyorsun.", $"You are joining as <strong>@{safeName}</strong>.")}</p>
            """, $"""
            <p>{Say("LearnAlongAI'ı açtığın uygulamada da bu kod yazıyor mu?", "Does the app you use LearnAlongAI in show this code too?")}</p>
            <p class="code">{safeCode}</p>
            <form method="post" action="/sign-in/{safeId}/answer" class="answers">
              <button name="answer" value="yes" class="soft green">{Tile("", Check)}{Say("Evet, katıl", "Yes, join")}</button>
              <button name="answer" value="no" class="soft red">{Tile("", Cross)}{Say("Hayır", "No")}</button>
            </form>
            <p class="small">{Say(
                "Kod farklıysa ya da girişi sen başlatmadıysan Hayır'a bas.",
                "If the code is different, or you didn't start this, press No.")}</p>
            """, $"""
            <ul class="facts">
              {Fact("teal", Globe, new("Herkes görür", "Everyone sees"), new(
                  "GitHub adın ve puanın.",
                  "Your GitHub name and your score."))}
              {Fact("violet", Up, new("Bize gelir", "We get"), new(
                  "Adın, GitHub Id'n, sorulara verdiğin cevaplar ve konulardaki ilerlemen. Girişten önce biriken ilerlemen de buna dahil.",
                  "Your name, your GitHub ID, your answers to the questions and your progress in each topic, including what you learned before you join."))}
              {Fact("blue", Brackets, new("Bize gelmez", "We never get"), new(
                  "Kodun ve depoların.",
                  "Your code and your repositories."))}
              {Fact("red", Leave, new("Ayrılabilirsin", "You can leave"), new(
                  "İstediğin zaman LearnAlongAI'dan sıralamadan ayrılıp her şeyi silebilirsin.",
                  "Leave the ranking and delete everything from LearnAlongAI at any time."))}
            </ul>
            <p class="small"><a href="/privacy/" target="_blank" rel="noopener">{Say("Gizlilik sayfası", "Privacy page")}</a></p>
            """);
    }

    public static IResult Joined(HttpContext http, string name) => Page(http, "green", Shield("green", Check), new("Hazırsın", "You're in"),
        $"<p>{Say($"<strong>@{Html(name)}</strong>, bu sekmeyi kapatıp LearnAlongAI'a dönebilirsin.", $"<strong>@{Html(name)}</strong>, you can close this tab and go back to LearnAlongAI.")}</p>");

    public static IResult Cancelled(HttpContext http) => Page(http, "red", Shield("red", Cross), new("Giriş iptal edildi", "Sign-in cancelled"),
        $"<p>{Say("Hiçbir şey kaydedilmedi.", "Nothing was saved.")}</p>");

    public static IResult TooOld(HttpContext http) => Page(http, "violet", Shield("violet", Clock), new("Bu bağlantı artık geçmiyor", "This link no longer works"),
        $"<p>{Say("Girişi yeniden başlat.", "Start signing in again.")}</p>", status: StatusCodes.Status410Gone);

    public static IResult NotAdmin(HttpContext http, string name) => Page(http, "red", Shield("red", Cross), new("Bu panel sana açık değil", "This panel isn't open to you"),
        $"<p>{Say($"<strong>@{Html(name)}</strong> yönetici değil.", $"<strong>@{Html(name)}</strong> isn't the admin.")}</p>", status: StatusCodes.Status403Forbidden);

    private sealed record Both(string Turkish, string English);

    /// <param name="about">Under the title, beside the sign.</param>
    /// <param name="body">The rest of the framed part.</param>
    /// <param name="more">Under the frame.</param>
    private static IResult Page(HttpContext http, string color, string sign, Both title, string about, string body = "", string more = "", int status = StatusCodes.Status200OK)
    {
        var turkish = http.Request.Headers.AcceptLanguage.ToString().StartsWith("tr", StringComparison.OrdinalIgnoreCase);
        http.Response.Headers.CacheControl = "no-store";
        return Results.Content($"""
            <!doctype html>
            <html lang="{(turkish ? "tr" : "en")}">
            <head>
              <meta charset="utf-8">
              <meta name="viewport" content="width=device-width, initial-scale=1">
              <title>{(turkish ? title.Turkish : title.English)} · LearnAlongAI</title>
              <link rel="stylesheet" href="/learnalongai.css?v=1">
              <script src="/language.js?v=4"></script>
            </head>
            <body><main class="narrow">
            <div class="top"><a class="brand" href="/">LearnAlongAI</a><button id="language" type="button" class="soft teal">{Tile("", Globe)}<span></span></button></div>
            <section class="panel {color}">
            <div class="hero">{sign}<div><h1>{Say(title.Turkish, title.English)}</h1>{about}</div></div>
            {body}
            </section>
            {more}
            </main></body>
            </html>
            """, "text/html", Encoding.UTF8, status);
    }

    // The signs, drawn as in the panel (claude/hooks/art.ts), on 24 by 24.
    private const string Check = "M6 12.500l4 4 8-9";
    private const string Cross = "M7 7l10 10M17 7L7 17";
    private const string Stripes = "M4 18l8 5 8-5M4 11.500l8 5 8-5M4 5l8 5 8-5";
    private const string Clock = "M12 3.500a8.500 8.500 0 100 17 8.500 8.500 0 000-17zM12 7.500V12l3 2";
    private const string Globe = "M12 3.500a8.500 8.500 0 100 17 8.500 8.500 0 000-17zM3.500 12h17M12 3.500c4.500 5 4.500 12 0 17M12 3.500c-4.500 5-4.500 12 0 17";
    private const string Up = "M12 19V5M6 11l6-6 6 6";
    private const string Brackets = "M9 7l-5 5 5 5M15 7l5 5-5 5";
    private const string Leave = "M10 4H5v16h5M14 8l4 4-4 4M18 12H9";

    private static string Tile(string color, string sign) =>
        $"""<svg class="tile {color}" viewBox="0 0 28 28" aria-hidden="true"><rect x="1" y="1" width="26" height="26" rx="8"/><path transform="translate(5 5) scale(.75)" d="{sign}"/></svg>""";

    private static string Shield(string color, string sign) =>
        $"""<svg class="shield {color}" viewBox="0 0 52 52" aria-hidden="true"><path class="plate" d="M26 5l17 6v14c0 11-7 18-17 22C16 43 9 36 9 25V11z"/><path transform="translate(15.200 14) scale(.9)" d="{sign}"/></svg>""";

    private static string Fact(string color, string sign, Both name, Both text) =>
        $"<li>{Tile(color, sign)}<div><strong>{Say(name.Turkish, name.English)}</strong><p>{Say(text.Turkish, text.English)}</p></div></li>";

    private static string Say(string turkish, string english) =>
        $"""<span class="say" lang="tr">{turkish}</span><span class="say" lang="en">{english}</span>""";

    private static string Html(string text) => HtmlEncoder.Default.Encode(text);
}
