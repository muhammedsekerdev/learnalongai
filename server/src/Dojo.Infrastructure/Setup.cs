using System.Net.Http.Headers;
using Dojo.Application;
using Dojo.Infrastructure.Data;
using Dojo.Infrastructure.GitHub;
using Dojo.Infrastructure.Packs;
using Microsoft.EntityFrameworkCore;
using Microsoft.Extensions.Configuration;
using Microsoft.Extensions.DependencyInjection;

namespace Dojo.Infrastructure;

public static class Setup
{
    public static IServiceCollection AddInfrastructure(this IServiceCollection services, IConfiguration settings, string root)
    {
        services.AddDbContext<DojoDb>(db => db.UseNpgsql(settings.GetConnectionString("Dojo")));
        services.AddScoped<IDojoStore, DojoStore>();

        var packs = Path.GetFullPath(settings["Packs"] ?? "packs", root);
        services.AddSingleton<ICatalog>(_ => new PackCatalog(packs));

        services.Configure<GitHubOptions>(settings.GetSection("GitHub"));
        services.AddHttpClient<IGitHub, GitHubClient>(http =>
        {
            http.Timeout = TimeSpan.FromSeconds(10);
            http.DefaultRequestHeaders.UserAgent.Add(new ProductInfoHeaderValue("code-dojo", "1.0"));
        });
        return services;
    }

    /// <summary>Brings the database up to date, and the points if a topic's rank changed in the packs.</summary>
    public static async Task PrepareDatabase(this IServiceProvider services)
    {
        await using var scope = services.CreateAsyncScope();
        var db = scope.ServiceProvider.GetRequiredService<DojoDb>();
        var catalog = scope.ServiceProvider.GetRequiredService<ICatalog>();
        await db.Database.MigrateAsync();
        await foreach (var topic in db.Topics.AsAsyncEnumerable())
            topic.Recount(catalog.Times(topic.TopicId));
        await db.SaveChangesAsync();
    }
}
