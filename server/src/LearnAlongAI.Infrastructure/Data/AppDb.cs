using LearnAlongAI.Domain;
using Microsoft.EntityFrameworkCore;

namespace LearnAlongAI.Infrastructure.Data;

public sealed class AppDb(DbContextOptions<AppDb> options) : DbContext(options)
{
    public DbSet<Player> Players => Set<Player>();
    public DbSet<TopicProgress> Topics => Set<TopicProgress>();
    public DbSet<SignIn> SignIns => Set<SignIn>();
    public DbSet<Session> Sessions => Set<Session>();
    public DbSet<StoredQuestion> Questions => Set<StoredQuestion>();
    public DbSet<TopicWeight> Weights => Set<TopicWeight>();
    public DbSet<Term> Terms => Set<Term>();
    public DbSet<Report> Reports => Set<Report>();

    protected override void OnModelCreating(ModelBuilder model)
    {
        model.ApplyConfiguration<SeenTopic>(new BadgeTables()).ApplyConfiguration<Badge>(new BadgeTables());
        model.Entity<Player>(player =>
        {
            player.ToTable("players");
            player.Property(p => p.Id).ValueGeneratedNever();
            player.Property(p => p.Name).HasMaxLength(100);
            player.Property<uint>("xmin").IsRowVersion();
            player.HasMany(p => p.Topics).WithOne().HasForeignKey(t => t.PlayerId);
            player.HasMany(p => p.Answered).WithOne().HasForeignKey(a => a.PlayerId);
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
            // Two answers at once: the second one is told to try again.
            topic.Property<uint>("xmin").IsRowVersion();
        });
        model.Entity<AnsweredQuestion>(answered =>
        {
            answered.ToTable("answered_questions");
            answered.HasKey(a => new { a.PlayerId, a.QuestionId });
            answered.Property(a => a.QuestionId).HasMaxLength(40);
            answered.Property<uint>("xmin").IsRowVersion();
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
        model.Entity<StoredQuestion>(question =>
        {
            question.ToTable("questions");
            question.Property(q => q.Id).HasMaxLength(40);
            question.Property(q => q.PackId).HasMaxLength(100);
            question.Property(q => q.TopicId).HasMaxLength(100);
            question.HasIndex(q => q.TopicId);
            question.Property<uint>("xmin").IsRowVersion();
        });
        model.Entity<TopicWeight>(weight =>
        {
            weight.ToTable("topic_weights");
            weight.HasKey(w => w.TopicId);
            weight.Property(w => w.TopicId).HasMaxLength(100);
        });
        model.Entity<Term>(term =>
        {
            term.ToTable("terms");
            term.Property(t => t.Language).HasMaxLength(2);
            term.Property(t => t.From).HasMaxLength(Term.Longest);
            term.Property(t => t.To).HasMaxLength(Term.Longest);
            term.Property(t => t.Reading).HasMaxLength(Term.Longest);
            term.HasIndex(t => new { t.Language, t.From }).IsUnique();
        });
        model.Entity<Report>(report =>
        {
            report.ToTable("reports");
            report.Property(r => r.QuestionId).HasMaxLength(40);
            report.Property(r => r.Note).HasMaxLength(Report.LongestNote);
            report.Property(r => r.Language).HasMaxLength(2);
            report.HasIndex(r => r.QuestionId);
            // Who leaves the ranking leaves their reports without a name.
            report.HasOne<Player>().WithMany().HasForeignKey(r => r.PlayerId).OnDelete(DeleteBehavior.SetNull);
        });
    }
}
