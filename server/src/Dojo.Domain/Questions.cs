namespace Dojo.Domain;

/// <summary>A text in both languages.</summary>
public sealed record Both(string Tr, string En);

/// <summary>A choice question of a pack. <see cref="Answer"/> is the index of the right option.</summary>
public sealed record Question(string Id, int Level, Both Text, string? Code, IReadOnlyList<Both> Options, int Answer, Both Why);

public sealed record Topic(string Id, Both Title, IReadOnlyList<string> Docs, IReadOnlyList<Question> Questions);

/// <summary>A roadmap a player studies: its language (for one that has them) and the rank they aim for.</summary>
public sealed record Roadmap(string Track, string? Language, string Rank);
