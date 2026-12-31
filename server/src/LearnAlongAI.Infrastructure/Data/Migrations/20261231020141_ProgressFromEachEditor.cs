using Microsoft.EntityFrameworkCore.Migrations;

#nullable disable

namespace LearnAlongAI.Infrastructure.Data.Migrations
{
    /// <inheritdoc />
    public partial class ProgressFromEachEditor : Migration
    {
        /// <inheritdoc />
        protected override void Up(MigrationBuilder migrationBuilder)
        {
            migrationBuilder.DropColumn(
                name: "BroughtIn",
                table: "players");
        }

        /// <inheritdoc />
        protected override void Down(MigrationBuilder migrationBuilder)
        {
            migrationBuilder.AddColumn<bool>(
                name: "BroughtIn",
                table: "players",
                type: "boolean",
                nullable: false,
                defaultValue: false);
        }
    }
}
