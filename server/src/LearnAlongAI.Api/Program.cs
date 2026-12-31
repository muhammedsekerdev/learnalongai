using System.Text.Json.Serialization;
using System.Threading.RateLimiting;
using LearnAlongAI.Api;
using LearnAlongAI.Application;
using LearnAlongAI.Infrastructure;

var builder = WebApplication.CreateBuilder(args);
builder.Services.AddInfrastructure(builder.Configuration, builder.Environment.ContentRootPath);
builder.Services.AddSingleton(TimeProvider.System);
builder.Services.AddScoped<SignInService>().AddScoped<AnswerService>().AddScoped<RankingService>()
    .AddScoped<SampleService>().AddScoped<BankService>().AddScoped<BadgeService>().AddScoped<GlossaryService>();

builder.Services.AddAuthentication(SessionAuth.Scheme).AddScheme<SessionAuthOptions, SessionAuth>(SessionAuth.Scheme, null);
builder.Services.AddAuthorization();
builder.AddAdmin();
builder.Services.AddHostedService<Cleanup>();
builder.Services.ConfigureHttpJsonOptions(json => json.SerializerOptions.Converters.Add(new JsonStringEnumConverter()));
builder.Services.AddProblemDetails();
builder.Services.AddExceptionHandler<ConflictHandler>();

// The ranking is public, so pages elsewhere may read it. Nothing else.
builder.Services.AddCors(cors => cors.AddPolicy(RankingEndpoints.Public, p => p.AllowAnyOrigin().WithMethods("GET")));

builder.Services.AddRateLimiter(limits =>
{
    limits.RejectionStatusCode = StatusCodes.Status429TooManyRequests;
    // Per player when signed in, else per address.
    limits.GlobalLimiter = PartitionedRateLimiter.Create<HttpContext, string>(http =>
        RateLimitPartition.GetFixedWindowLimiter(
            http.User.Identity?.Name ?? http.Connection.RemoteIpAddress?.ToString() ?? "",
            _ => new FixedWindowRateLimiterOptions { PermitLimit = 120, Window = TimeSpan.FromMinutes(1) }));
    limits.AddPolicy(SignInEndpoints.StartLimit, http =>
        RateLimitPartition.GetFixedWindowLimiter(
            http.Connection.RemoteIpAddress?.ToString() ?? "",
            _ => new FixedWindowRateLimiterOptions { PermitLimit = 10, Window = TimeSpan.FromMinutes(10) }));
    limits.AddPolicy(PackEndpoints.ReportLimit, http =>
        RateLimitPartition.GetFixedWindowLimiter(
            http.Connection.RemoteIpAddress?.ToString() ?? "",
            _ => new FixedWindowRateLimiterOptions { PermitLimit = 10, Window = TimeSpan.FromMinutes(10) }));
});

var app = builder.Build();
await app.Services.PrepareDatabase();

app.UseExceptionHandler();
app.UseStatusCodePages();
app.Use((http, next) =>
{
    http.Response.Headers.ContentSecurityPolicy =
        "default-src 'none'; style-src 'self'; script-src 'self'; connect-src 'self'; img-src 'self' https://avatars.githubusercontent.com; form-action 'self'; frame-ancestors 'none'; base-uri 'none'";
    http.Response.Headers.XContentTypeOptions = "nosniff";
    // The sign-in's address must not reach another site.
    http.Response.Headers["Referrer-Policy"] = "no-referrer";
    return next(http);
});
app.UseDefaultFiles();
app.UseStaticFiles(new StaticFileOptions
{
    // Asked for again each time (a 304 when it's the same): a page must not
    // meet the styles of an older one. "private" keeps Cloudflare from
    // setting hours of its own.
    OnPrepareResponse = file => file.Context.Response.Headers.CacheControl = "private, no-cache",
});
app.UseRouting();
app.UseCors();
app.UseAuthentication();
app.UseRateLimiter();
app.UseAuthorization();

app.MapGet("/health", () => "ok");
app.MapSignIn();
app.MapAnswers();
app.MapRanking();
app.MapBadges();
app.MapPacks();
app.MapAdminSignIn();
app.MapAdmin();
app.Run();

public partial class Program;
