using LearnAlongAI.Application;
using LearnAlongAI.Domain;
using Microsoft.EntityFrameworkCore;
using Microsoft.EntityFrameworkCore.Metadata.Builders;

namespace LearnAlongAI.Infrastructure.Data;

public sealed class BadgeStore(AppDb db) : IBadgeStore
{
    public Task<SeenTopic?> Seen(long playerId, string topicId, CancellationToken stop) =>
        db.Set<SeenTopic>().SingleOrDefaultAsync(t => t.PlayerId == playerId && t.TopicId == topicId, stop);

    public async Task<IReadOnlyList<SeenTopic>> Seen(long playerId, CancellationToken stop) =>
        await db.Set<SeenTopic>().Where(t => t.PlayerId == playerId).ToListAsync(stop);

    public void Add(SeenTopic topic) => db.Add(topic);

    public async Task<IReadOnlyList<Badge>> Badges(long playerId, CancellationToken stop) =>
        await db.Set<Badge>().Where(b => b.PlayerId == playerId).ToListAsync(stop);

    public void Add(Badge badge) => db.Add(badge);

    public async Task<(Badge Badge, string Name)?> Shown(string code, CancellationToken stop)
    {
        var found = await db.Set<Badge>().AsNoTracking().Where(b => b.Code == code && b.Public)
            .Join(db.Players, b => b.PlayerId, p => p.Id, (b, p) => new { Badge = b, p.Name })
            .SingleOrDefaultAsync(stop);
        return found is null ? null : (found.Badge, found.Name);
    }
}

/// <summary>Both tables go with their player (cascade).</summary>
public sealed class BadgeTables : IEntityTypeConfiguration<SeenTopic>, IEntityTypeConfiguration<Badge>
{
    public void Configure(EntityTypeBuilder<SeenTopic> topic)
    {
        topic.ToTable("seen_topics");
        topic.HasKey(t => new { t.PlayerId, t.TopicId });
        topic.Property(t => t.TopicId).HasMaxLength(100);
        topic.Property<uint>("xmin").IsRowVersion();
        topic.HasOne<Player>().WithMany().HasForeignKey(t => t.PlayerId);
    }

    public void Configure(EntityTypeBuilder<Badge> badge)
    {
        badge.ToTable("badges");
        badge.HasKey(b => b.Code);
        badge.Property(b => b.Code).HasMaxLength(22);
        badge.Property(b => b.Track).HasMaxLength(100);
        badge.Property(b => b.Language).HasMaxLength(100);
        badge.Property(b => b.Rank).HasMaxLength(20);
        badge.HasIndex(b => new { b.PlayerId, b.Track, b.Language, b.Rank }).IsUnique();
        badge.Property<uint>("xmin").IsRowVersion();
        badge.HasOne<Player>().WithMany().HasForeignKey(b => b.PlayerId);
    }
}
