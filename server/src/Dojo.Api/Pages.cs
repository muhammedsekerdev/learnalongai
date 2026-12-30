using System.Text;
using System.Text.Encodings.Web;

namespace Dojo.Api;

/// <summary>The few pages a browser sees while signing in, in Turkish or English.</summary>
public static class Pages
{
    public static IResult Confirm(HttpContext http, string id, string name, string code)
    {
        var (safeId, safeName, safeCode) = (Html(id), Html(name), Html(code));
        return Page(http, Say(http, "Sıralamaya katıl", "Join the ranking"), $"""
            <p>{Say(http, $"<strong>@{safeName}</strong> olarak katılıyorsun.", $"You are joining as <strong>@{safeName}</strong>.")}</p>
            <p>{Say(http, "Editöründe de bu kod yazıyor mu?", "Does your editor show this code too?")}</p>
            <p class="code">{safeCode}</p>
            <p class="small">{Say(http,
                "Kod farklıysa ya da girişi sen başlatmadıysan Hayır'a bas.",
                "If the code is different, or you didn't start this, press No.")}</p>
            <form method="post" action="/sign-in/{safeId}/answer">
              <button name="answer" value="yes" class="main">{Say(http, "Evet, katıl", "Yes, join")}</button>
              <button name="answer" value="no">{Say(http, "Hayır", "No")}</button>
            </form>
            <p class="small">{Say(http,
                "GitHub adın ve puanın sıralamada herkese açık görünür. Yalnızca adını ve hesap numaranı alırız; kodunu ve depolarını okumayız. İstediğin zaman editörden çıkıp her şeyi silebilirsin.",
                "Your GitHub name and your score are public in the ranking. We only take your name and account number; we don't read your code or repositories. You can leave and delete everything from your editor at any time.")}</p>
            """);
    }

    public static IResult Joined(HttpContext http, string name) => Page(http, Say(http, "Hazırsın", "You're in"),
        $"<p>{Say(http, $"@{Html(name)}, bu sekmeyi kapatıp editörüne dönebilirsin.", $"@{Html(name)}, you can close this tab and go back to your editor.")}</p>");

    public static IResult Cancelled(HttpContext http) => Page(http, Say(http, "Giriş iptal edildi", "Sign-in cancelled"),
        $"<p>{Say(http, "Hiçbir şey kaydedilmedi.", "Nothing was saved.")}</p>");

    public static IResult TooOld(HttpContext http) => Page(http, Say(http, "Bu bağlantı artık geçmiyor", "This link no longer works"),
        $"<p>{Say(http, "Editöründen yeniden giriş yap.", "Sign in again from your editor.")}</p>", StatusCodes.Status410Gone);

    private static IResult Page(HttpContext http, string title, string body, int status = StatusCodes.Status200OK)
    {
        http.Response.Headers.CacheControl = "no-store";
        return Results.Content($"""
            <!doctype html>
            <html lang="{Say(http, "tr", "en")}">
            <head>
              <meta charset="utf-8">
              <meta name="viewport" content="width=device-width, initial-scale=1">
              <title>{title} · Code Dojo</title>
              <link rel="stylesheet" href="/dojo.css">
            </head>
            <body><main class="narrow"><h1>{title}</h1>{body}</main></body>
            </html>
            """, "text/html", Encoding.UTF8, status);
    }

    private static string Say(HttpContext http, string turkish, string english) =>
        http.Request.Headers.AcceptLanguage.ToString().StartsWith("tr", StringComparison.OrdinalIgnoreCase) ? turkish : english;

    private static string Html(string text) => HtmlEncoder.Default.Encode(text);
}
