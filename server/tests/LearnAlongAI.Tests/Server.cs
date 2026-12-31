using LearnAlongAI.Application;
using Microsoft.AspNetCore.Hosting;
using Microsoft.AspNetCore.Mvc.Testing;
using Microsoft.AspNetCore.TestHost;
using Microsoft.Extensions.DependencyInjection;
using Microsoft.Extensions.Time.Testing;
using Testcontainers.PostgreSql;

namespace LearnAlongAI.Tests;

/// <summary>The real server on a real PostgreSQL and the real packs. Only GitHub and the clock are stand-ins.</summary>
public sealed class Server : WebApplicationFactory<Program>, IAsyncLifetime
{
    private readonly PostgreSqlContainer _database = new PostgreSqlBuilder("postgres:16-alpine").Build();

    public const long Admin = 99;

    public FakeTimeProvider Clock { get; } = new(new DateTimeOffset(2027, 1, 1, 12, 0, 0, TimeSpan.Zero));

    protected override void ConfigureWebHost(IWebHostBuilder web)
    {
        web.UseSetting("ConnectionStrings:Database", _database.GetConnectionString());
        web.UseSetting("Admin:GitHubId", Admin.ToString());
        web.ConfigureTestServices(services =>
        {
            services.AddSingleton<TimeProvider>(Clock);
            services.AddSingleton<IGitHub, FakeGitHub>();
        });
    }

    public Task InitializeAsync() => _database.StartAsync();

    async Task IAsyncLifetime.DisposeAsync()
    {
        await base.DisposeAsync();
        await _database.DisposeAsync();
    }

    /// <summary>The code GitHub "sends back" is the user: "7:ada".</summary>
    private sealed class FakeGitHub : IGitHub
    {
        public bool Ready => true;

        public Uri SignInPage(string state) => new($"https://github.test/authorize?state={state}");

        public Task<GitHubUser?> WhoIs(string code, CancellationToken stop) =>
            Task.FromResult(code.Split(':') is [var id, var name] ? new GitHubUser(long.Parse(id), name) : null);
    }
}
