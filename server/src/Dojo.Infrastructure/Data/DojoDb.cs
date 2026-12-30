using Dojo.Domain;
using Microsoft.EntityFrameworkCore;

namespace Dojo.Infrastructure.Data;

public sealed class DojoDb(DbContextOptions<DojoDb> options) : DbContext(options)
{
    public DbSet<Player> Players => Set<Player>();
    public DbSet<TopicProgress> Topics => Set<TopicProgress>();
    public DbSet<SignIn> SignIns => Set<SignIn>();
    public DbSet<Session> Sessions => Set<Session>();

    protected override void OnModelCreating(ModelBuilder model)
    {
        model.Entity<Player>(player =>
        {
            player.ToTable("players");
            player.Property(p => p.Id).ValueGeneratedNever();
            player.Property(p => p.Name).HasMaxLength(100);
            player.HasMany(p => p.Topics).WithOne().HasForeignKey(t => t.PlayerId);
            player.HasMany(p => p.Answered).WithOne().HasForeignKey(a => a.PlayerId);
            player.HasOne(p => p.Open).WithOne().HasForeignKey<OpenQuestion>(o => o.PlayerId);
            player.HasMany<Session>().WithOne().HasForeignKey(s => s.PlayerId);
            player.Navigation(p => p.Topics).UsePropertyAccessMode(PropertyAccessMode.Field);
            player.Navigation(p => p.Answered).UsePropertyAccessMode(PropertyAccessMode.Field);
        });
        model.Entity<TopicProgress>(topic =>
        {
            topic.ToTable("topic_progress");
            topic.HasKey(t => new { t.PlayerId, t.TopicId });
            topic.Property(t => t.TopicId).HasMaxLength(100);
            topic.HasIndex(t => t.TopicId);
        });
        model.Entity<AnsweredQuestion>(answered =>
        {
            answered.ToTable("answered_questions");
            answered.HasKey(a => new { a.PlayerId, a.QuestionId });
            answered.Property(a => a.QuestionId).HasMaxLength(40);
        });
        // One per player: two requests at once can't open two questions, and
        // an answer that removes it can't be given twice.
        model.Entity<OpenQuestion>(open =>
        {
            open.ToTable("open_questions");
            open.HasKey(o => o.PlayerId);
            open.Property(o => o.PlayerId).ValueGeneratedNever();
            open.Property(o => o.TopicId).HasMaxLength(100);
            open.Property(o => o.QuestionId).HasMaxLength(40);
            open.Property(o => o.Id).IsConcurrencyToken();
        });
        model.Entity<SignIn>(signIn =>
        {
            signIn.ToTable("sign_ins");
            signIn.Property(s => s.Id).HasMaxLength(64);
            signIn.Property(s => s.Code).HasMaxLength(10);
            signIn.Property(s => s.GitHubName).HasMaxLength(100);
            signIn.HasIndex(s => s.ExpiresAt);
            signIn.Property<uint>("xmin").IsRowVersion();
        });
        model.Entity<Session>(session =>
        {
            session.ToTable("sessions");
            session.HasKey(s => s.Key);
            session.HasIndex(s => s.ExpiresAt);
        });
    }
}
