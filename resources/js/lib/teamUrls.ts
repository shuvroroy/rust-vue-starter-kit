import type { Team } from '@/types';

export function dashboardUrl(team?: Team | null): string {
    return team ? `/${encodeURIComponent(team.slug)}/dashboard` : '/dashboard';
}

export function teamSettingsUrl(team: Team): string {
    return `/settings/teams/${encodeURIComponent(team.slug)}`;
}
