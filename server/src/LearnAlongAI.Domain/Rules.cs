namespace LearnAlongAI.Domain;

/// <summary>
/// The rules of repeats and points. The extension has the same ones in
/// extension/engine/src/progress.rs: change both together.
/// </summary>
public static class Rules
{
    /// <summary>Repeats a topic takes to be green.</summary>
    public const int Repeats = 7;

    public const int Green = Repeats + 1;

    /// <summary>The hardest level a question has.</summary>
    public const int Hardest = 4;

    /// <summary>Days between the answer before and repeat <paramref name="step"/>: 1, 2, 4 … 64.</summary>
    public static int DaysUntilRepeat(int step) => 1 << (Math.Clamp(step, 1, Repeats) - 1);

    /// <summary>What a Junior topic on this step is worth: 1, 2, 4 … 64. Green keeps its 64.</summary>
    public static int Points(int step) => step == 0 ? 0 : 1 << (Math.Min(step, Repeats) - 1);

    /// <summary>A day as the editor counts them: whole days since 1970 (UTC).</summary>
    public static DateOnly Day(int since1970) =>
        DateOnly.FromDayNumber((int)Math.Clamp((long)Epoch + since1970, 0, DateOnly.MaxValue.DayNumber));

    /// <summary>The other way: days since 1970.</summary>
    public static int Since1970(DateOnly day) => day.DayNumber - Epoch;

    private static readonly int Epoch = new DateOnly(1970, 1, 1).DayNumber;
}
