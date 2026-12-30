namespace Dojo.Domain;

/// <summary>
/// The rules of repeats and points. The extension has the same ones in
/// extension/engine/src/progress.rs: change both together.
/// </summary>
public static class Rules
{
    /// <summary>Repeats a topic takes to be green.</summary>
    public const int Repeats = 7;

    public const int Green = Repeats + 1;

    /// <summary>Days between the answer before and repeat <paramref name="step"/>: 1, 2, 4 … 64.</summary>
    public static int DaysUntilRepeat(int step) => 1 << (Math.Clamp(step, 1, Repeats) - 1);

    /// <summary>What a Junior topic on this step is worth: 1, 2, 4 … 64. Green keeps its 64.</summary>
    public static int Points(int step) => step == 0 ? 0 : 1 << (Math.Min(step, Repeats) - 1);
}
