using Microsoft.EntityFrameworkCore.Migrations;

#nullable disable

namespace LearnAlongAI.Infrastructure.Data.Migrations
{
    /// <inheritdoc />
    public partial class SixRepeats : Migration
    {
        /// <inheritdoc />
        protected override void Up(MigrationBuilder migrationBuilder)
        {
            // Green takes six repeats now, not seven: step 7, once the last wait, is
            // green, and so is the old green, 8. The points follow at the start,
            // when every topic is counted again.
            migrationBuilder.Sql("""UPDATE topic_progress SET "Step" = 7 WHERE "Step" > 7;""");
        }

        /// <inheritdoc />
        protected override void Down(MigrationBuilder migrationBuilder)
        {
            // Which of them were 8 is gone.
        }
    }
}
