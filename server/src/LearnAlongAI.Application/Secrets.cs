using System.Buffers.Text;
using System.Security.Cryptography;
using System.Text;

namespace LearnAlongAI.Application;

/// <summary>Random keys, and the hashes the database keeps in their place.</summary>
public static class Secrets
{
    // No letters or digits that look alike.
    private const string CodeLetters = "ABCDEFGHJKMNPQRSTUVWXYZ23456789";

    public static string New() => Base64Url.EncodeToString(RandomNumberGenerator.GetBytes(32));

    /// <summary>A short code to compare by eye: "K7Q-2MP".</summary>
    public static string NewCode()
    {
        var letters = RandomNumberGenerator.GetString(CodeLetters, 6);
        return $"{letters[..3]}-{letters[3..]}";
    }

    public static byte[] Hash(string secret) => SHA256.HashData(Encoding.UTF8.GetBytes(secret));

    public static bool Matches(string? secret, byte[]? hash) =>
        secret is not null && hash is not null && CryptographicOperations.FixedTimeEquals(Hash(secret), hash);
}
