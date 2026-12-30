using System.Threading.RateLimiting;
using Dojo.Api;
using Dojo.Application;
using Dojo.Infrastructure;

var builder = WebApplication.CreateBuilder(args);
builder.Services.AddInfrastructure(builder.Configuration, builder.Environment.ContentRootPath);
builder.Services.AddSingleton(TimeProvider.System);
builder.Services.AddScoped<SignInService>().AddScoped<QuizService>().AddScoped<RankingService>();

builder.Services.AddAuthentication(SessionAuth.Scheme).AddScheme<SessionAuthOptions, SessionAuth>(SessionAuth.Scheme, null);
builder.Services.AddAuthorization();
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
});

var app = builder.Build();
await app.Services.PrepareDatabase();

app.UseExceptionHandler();
app.UseStatusCodePages();
app.Use((http, next) =>
{
    http.Response.Headers.ContentSecurityPolicy =
        "default-src 'none'; style-src 'self'; script-src 'self'; connect-src 'self'; img-src https://avatars.githubusercontent.com; form-action 'self'; frame-ancestors 'none'; base-uri 'none'";
    http.Response.Headers.XContentTypeOptions = "nosniff";
    // The sign-in's address must not reach another site.
    http.Response.Headers["Referrer-Policy"] = "no-referrer";
    return next(http);
});
app.UseDefaultFiles();
app.UseStaticFiles();
app.UseRouting();
app.UseCors();
app.UseAuthentication();
app.UseRateLimiter();
app.UseAuthorization();

app.MapGet("/health", () => "ok");
app.MapSignIn();
app.MapQuiz();
app.MapRanking();
app.Run();

public partial class Program;
