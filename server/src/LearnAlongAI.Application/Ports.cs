using LearnAlongAI.Domain;

namespace LearnAlongAI.Application;

// What the application needs from outside. Infrastructure has the real ones.

/// <summary>The question packs and roadmaps.</summary>
public interface ICatalog
{
    IReadOnlyList<string> Tracks { get; }

    /// <summary>The topics of these roadmaps up to their ranks: easier ranks first, each once.</summary>
    IReadOnlyList<Topic> TopicsOf(IReadOnlyList<Roadmap> roadmaps);

    Topic? Topic(string id);

    /// <summary>What a topic's rank multiplies its points by: Junior 1, Middle 2, Senior 4.</summary>
    int Times(string topic);

    /// <summary>A topic's choice questions, whole.</summary>
    IReadOnlyList<Sample> SamplesOf(string topic);
}

/// <summary>A question with all that's shown of it, as in the packs.</summary>
public sealed record Sample(string Id, Both Topic, int Level, Both Text, string? Code, string? Since, IReadOnlyList<Both> Options, int Answer, Both Why);

public interface IGitHub
{
    /// <summary>False until the server has the keys of its GitHub app.</summary>
    bool Ready { get; }

    /// <summary>Where the browser goes to sign in. Asks for no permissions.</summary>
    Uri SignInPage(string state);

    /// <summary>Who came back with <paramref name="code"/>; none when GitHub doesn't accept it. The token isn't kept.</summary>
    Task<GitHubUser?> WhoIs(string code, CancellationToken stop);
}

public sealed record GitHubUser(long Id, string Name);

public interface IAppStore
{
    /// <summary>A player with their topics and answers.</summary>
    Task<Player?> Player(long id, CancellationToken stop);
    void Add(Player player);

    /// <summary>Deletes a player and all that's kept about them.</summary>
    Task Delete(long playerId, CancellationToken stop);

    Task<SignIn?> SignIn(string id, CancellationToken stop);
    void Add(SignIn signIn);
    void Remove(SignIn signIn);

    Task<long?> PlayerOfSession(byte[] key, DateTimeOffset now, CancellationToken stop);
    void Add(Session session);
    Task EndSession(byte[] key, CancellationToken stop);

    /// <summary>Deletes sign-ins and sessions past their time, and reports closed long ago.</summary>
    Task RemoveExpired(DateTimeOffset now, CancellationToken stop);

    /// <exception cref="ConflictException">Another request changed the same thing first.</exception>
    Task Save(CancellationToken stop);

    /// <summary>The best players by the points of <paramref name="topics"/>, or of all when null.</summary>
    Task<IReadOnlyList<Standing>> Best(IReadOnlyCollection<string>? topics, int count, CancellationToken stop);

    /// <summary>The players with <paramref name="name"/> in their names, whichever case, with their places among everyone.</summary>
    Task<IReadOnlyList<Standing>> Find(string name, IReadOnlyCollection<string>? topics, int count, CancellationToken stop);

    /// <summary>One player's place; none when they aren't in the ranking.</summary>
    Task<Standing?> StandingOf(long playerId, IReadOnlyCollection<string>? topics, CancellationToken stop);
}

/// <summary>A row of the ranking. Players with equal scores share a place.</summary>
public sealed record Standing(int Place, long GitHubId, string Name, int Score);

public sealed class ConflictException(Exception inner) : Exception("Someone else changed it first.", inner);
