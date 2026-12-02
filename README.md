# Laravel for Rust + Vue Starter Kit

This starter kit pairs Laravel for Rust 0.1.4 with the Vue 3, TypeScript, Tailwind CSS, and shadcn-vue layouts from the Laravel Vue starter kit. Rust handles routing, sessions, validation, and persistence. Inertia connects the Rust handlers to the Vue pages. The illustrated welcome page and crate branding come from the Rust + React starter kit. [Upstream Vue kit](https://github.com/laravel/vue-starter-kit/tree/c292d27f62be5f8c2a8c25cc697fc64a97bccf89) · [Rust + React reference](https://github.com/shuvroroy/rust-react-starter-kit)

## Run locally

Use Rust 1.99 or later and Node.js 24.x (24.11 or later). On a fresh checkout, create your local environment file and install the frontend dependencies.

```sh
cp .env.example .env
npm install
cargo run -- key:generate
```

New installations use SQLite. The first migration creates `storage/app/database.sqlite`. To use PostgreSQL, set `DB_CONNECTION=postgres` and point `DATABASE_URL` at your PostgreSQL database in `.env`. Then migrate and start the application.

```sh
cargo run -- migrate
npm run dev
```

Open `http://localhost:8000` and register from the welcome page. The development command runs the Rust server, queue worker, and Vite together. With the default `MAIL_MAILER=log`, the worker prints email links in the terminal. Follow the verification link to open the dashboard. In production, configure a mail provider and run a queue worker for delivery. If you enable Teams, run the scheduler to prune expired invitations.

## Features

| Area | Features |
| --- | --- |
| Welcome and dashboard | Illustrated Rust welcome page with the installed framework version, responsive dashboard, collapsible sidebar, breadcrumbs, and account menu |
| Teams (optional) | Personal teams, team switching, team dashboards, owner/admin/member roles, email invitations, and member management |
| Authentication | Registration, login, remember me, logout, and password reset by email |
| Email verification | Signed links, resend, and verified access to the dashboard |
| Profile | Edit your name or email address, verify a changed address, and delete your account by entering your current password |
| Security | Recent password confirmation before opening Security settings, current-password validation for password changes, and request throttling |
| Appearance | Light, dark, and system themes across pages and tabs, including error pages, with persistent theme and sidebar preferences |
| Layout options | Sidebar and header application layouts, and simple, card, and split authentication layouts |

To switch layouts, change the imported component in [AppLayout.vue](resources/js/layouts/AppLayout.vue) or [AuthLayout.vue](resources/js/layouts/AuthLayout.vue).

Configure authentication and Teams in `.env`.

| Setting | Default | Behavior |
| --- | --- | --- |
| `AUTH_TEAMS` | `false` | Set to `true` to enable personal teams, team dashboards, and invitations. Turning Teams off returns users to `/dashboard` and preserves existing memberships. |
| `AUTH_REGISTRATION` | `true` | Set to `false` to close public sign-up. When Teams is enabled, a recipient can still follow a pending invitation, register with the invited email address, and join the team. |
| `AUTH_EMAIL_VERIFICATION` | `true` | Set to `false` to skip verification emails and allow unverified accounts to access the dashboard and settings. |
| `AUTH_PASSWORD_CONFIRMATION` | `true` | Set to `false` to open Security settings without a separate password prompt. Changing a password and deleting an account still require the current password. |

A successful password confirmation lasts three hours. Production passwords require at least 12 characters, including uppercase and lowercase letters, a number, and a symbol. This port skips authenticator-based two-factor authentication, recovery codes, passkeys, and compromised-password checks.

## Checks

```sh
cargo test
cargo clippy --all-targets -- -D warnings
npm run types:check
npm run check
npm run build:ssr
```

The Rust tests use isolated databases. When testing with PostgreSQL, the configured role needs permission to create databases.

## License

The starter kit is distributed under the [MIT license](LICENSE.md).
