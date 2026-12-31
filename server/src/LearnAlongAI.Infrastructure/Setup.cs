using System.Net.Http.Headers;
using LearnAlongAI.Application;
using LearnAlongAI.Infrastructure.Data;
using LearnAlongAI.Infrastructure.GitHub;
using LearnAlongAI.Infrastructure.Packs;
using Microsoft.EntityFrameworkCore;
using Microsoft.Extensions.Configuration;
using Microsoft.Extensions.DependencyInjection;

namespace LearnAlongAI.Infrastructure;

public static class Setup
{
    public static IServiceCollection AddInfrastructure(this IServiceCollection services, IConfiguration settings, string root)
    {
        services.AddDbContext<AppDb>(db => db.UseNpgsql(settings.GetConnectionString("Database")));
        services.AddScoped<IAppStore, AppStore>().AddScoped<IBankStore, BankStore>().AddScoped<IBadgeStore, BadgeStore>();

        var packs = Path.GetFullPath(settings["Packs"] ?? "packs", root);
        services.AddSingleton(_ => new PackSource(packs)).AddSingleton<QuestionBank>().AddSingleton<IRoads, Roads>();
        services.AddSingleton<ICatalog>(s => s.GetRequiredService<QuestionBank>());
        services.AddSingleton<IPackFiles>(s => s.GetRequiredService<QuestionBank>());
        services.AddSingleton<IBankReload>(s => s.GetRequiredService<QuestionBank>());

        services.Configure<GitHubOptions>(settings.GetSection("GitHub"));
        services.AddHttpClient<IGitHub, GitHubClient>(http =>
        {
            http.Timeout = TimeSpan.FromSeconds(10);
            http.DefaultRequestHeaders.UserAgent.Add(new ProductInfoHeaderValue("learnalongai", "1.0"));
        });
        return services;
    }

    /// <summary>Brings the database up to date, and the points if a topic's rank changed in the packs.</summary>
    public static async Task PrepareDatabase(this IServiceProvider services)
    {
        await using var scope = services.CreateAsyncScope();
        var db = scope.ServiceProvider.GetRequiredService<AppDb>();
        var bank = scope.ServiceProvider.GetRequiredService<QuestionBank>();
        await db.Database.MigrateAsync();
        await bank.Import(db, default);
        db.ChangeTracker.Clear();
        await bank.Reload(default);
        await foreach (var topic in db.Topics.AsAsyncEnumerable())
            topic.Recount(bank.Times(topic.TopicId));
        await db.SaveChangesAsync();
    }
}
