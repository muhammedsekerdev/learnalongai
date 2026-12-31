namespace LearnAlongAI.Domain;

/// <summary>A text in both languages.</summary>
public sealed record Both(string Tr, string En);

/// <summary>A choice question, as far as checking an answer needs it. <see cref="Answer"/> is the index of the right option.</summary>
public sealed record Question(string Id, int Level, IReadOnlyList<Both> Options, int Answer);

public sealed record Topic(string Id, Both Title, IReadOnlyList<Question> Questions);

/// <summary>A roadmap a player studies: its language (for one that has them) and the rank they aim for.</summary>
public sealed record Roadmap(string Track, string? Language, string Rank);
