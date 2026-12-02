# Laravel for Rust + Vue Starter Kit

This starter kit pairs Laravel for Rust 0.1.4 with the Vue 3, TypeScript, Tailwind CSS, and shadcn-vue layouts from the [Laravel Vue starter kit](https://github.com/laravel/vue-starter-kit/tree/c292d27f62be5f8c2a8c25cc697fc64a97bccf89). Rust handles routing, sessions, validation, and persistence. Inertia connects the Rust handlers to the Vue pages.

## Run locally

Use Rust 1.99 or later and Node.js 24 LTS (24.11 or later). On a fresh checkout, create your local environment file and install the frontend dependencies.

```sh
cp .env.example .env
npm install
cargo run -- key:generate
```

New installations use a local SQLite file and serve at `http://localhost:8000`. To use PostgreSQL, set `DB_CONNECTION=postgres` and `DATABASE_URL` to your PostgreSQL URL in `.env`. Then migrate and start the application.

```sh
cargo run -- migrate
npm run dev
```

The development command runs the Rust server, queue worker, and Vite together. Register from the welcome page, then follow the verification link in the worker output to open the dashboard. Locally, `MAIL_MAILER=log` writes email links to the application log. Configure a mail provider and run a queue worker for delivery in production.

## Features

| Area | Features |
| --- | --- |
| Welcome and dashboard | Illustrated Rust welcome page with the installed framework version, responsive dashboard, collapsible sidebar, breadcrumbs, and account menu |
| Authentication | Registration, login, remember me, logout, and password resets by email |
| Email verification | Signed links, resend, and verified access to the dashboard |
| Profile | Edit name and email, verify a changed address, and delete the account after entering the current password |
| Security | Recent password confirmation, password changes, and request throttling |
| Appearance | Light, dark, and system themes with persistent theme and sidebar preferences |
| Layout options | Sidebar and header application layouts, and simple, card, and split authentication layouts |
| Teams (optional) | Personal teams, team switching, team dashboards, member roles, and email invitations |

To switch the application or authentication layout, change the layout import in [AppLayout.vue](resources/js/layouts/AppLayout.vue) or [AuthLayout.vue](resources/js/layouts/AuthLayout.vue).

Three settings in `.env` control the optional authentication flows. All default to `true`.

| Setting | Effect when set to `false` |
| --- | --- |
| `AUTH_REGISTRATION` | Closes public sign-up. Existing users can still log in. If Teams is enabled, invitees can register with the invited address through their emailed link. |
| `AUTH_EMAIL_VERIFICATION` | Allows dashboard and settings access before email verification and skips verification mail. |
| `AUTH_PASSWORD_CONFIRMATION` | Opens Security settings without a separate password prompt. Changing a password and deleting an account still require the current password. |

Teams is off by default. Set `AUTH_TEAMS=true` in `.env` to enable it, and run the scheduler in production to prune expired invitations. Turning Teams off preserves existing memberships.

The production password rule requires at least 12 characters with mixed case, a number, and a symbol. This kit skips authenticator-based two-factor authentication, recovery codes, passkeys, and compromised-password checks.

## Checks

```sh
cargo test
cargo clippy --all-targets -- -D warnings
npm run types:check
npm run check
npm run build:ssr
```

The Rust tests use isolated databases. When running tests against PostgreSQL, the configured role needs permission to create databases.

## License

The starter kit is distributed under the [MIT license](LICENSE.md).
