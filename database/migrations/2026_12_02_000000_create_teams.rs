use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("teams", |table| {
            table.id();
            table.string("name");
            table.string("slug").length(300).unique();
            table.boolean("is_personal").default(false);
            table.timestamps();
            table.soft_deletes();
        })
        .await?;

    tx.schema()
        .create("team_members", |table| {
            table.id();
            table.foreign_id("team_id").constrained().cascade_on_delete();
            table
                .foreign_id("user_id")
                .index()
                .references("users")
                .cascade_on_delete();
            table.string("role");
            table.timestamps();
            table.unique(["team_id", "user_id"]);
        })
        .await?;

    tx.schema()
        .create("team_invitations", |table| {
            table.id();
            table.string("code").length(64).unique();
            table.foreign_id("team_id").constrained().cascade_on_delete();
            table.string("email").index();
            table.string("role");
            table.foreign_id("invited_by").references("users").cascade_on_delete();
            table.timestamp("expires_at").nullable();
            table.timestamp("accepted_at").nullable();
            table.timestamps();
        })
        .await?;

    tx.query("CREATE UNIQUE INDEX team_members_owner ON team_members (team_id) WHERE role = 'owner'")
        .statement()
        .await?;
    tx.query("CREATE UNIQUE INDEX team_invitations_pending_email ON team_invitations (team_id, email) WHERE accepted_at IS NULL").statement().await?;
    tx.query("ALTER TABLE users ADD COLUMN current_team_id BIGINT REFERENCES teams(id) ON DELETE SET NULL")
        .statement()
        .await?;
    tx.query("CREATE INDEX users_current_team_id_index ON users (current_team_id)")
        .statement()
        .await?;

    Ok(())
}
