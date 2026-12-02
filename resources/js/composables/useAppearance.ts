import { useMounted } from '@vueuse/core';
import { computed, ref } from 'vue';
import type { ComputedRef } from 'vue';
import type { Appearance, ResolvedAppearance } from '@/types';

export type { Appearance, ResolvedAppearance };

export type UseAppearanceReturn = {
    appearance: ComputedRef<Appearance>;
    resolvedAppearance: ComputedRef<ResolvedAppearance>;
    updateAppearance: (value: Appearance) => void;
};

const appearance = ref<Appearance>('system');
const resolvedAppearance = ref<ResolvedAppearance>('light');

export function updateTheme(value: Appearance): void {
    if (typeof window === 'undefined') return;

    const dark = value === 'dark' || (value === 'system' && window.matchMedia('(prefers-color-scheme: dark)').matches);
    appearance.value = value;
    resolvedAppearance.value = dark ? 'dark' : 'light';

    const root = document.documentElement;
    root.dataset.appearance = value;
    root.classList.toggle('dark', dark);
    root.style.colorScheme = resolvedAppearance.value;
}

function updateAppearance(value: Appearance): void {
    localStorage.setItem('appearance', value);
    document.cookie = `appearance=${value};path=/;max-age=31536000;SameSite=Lax`;
    updateTheme(value);
}

function restoreTheme(): void {
    const saved = localStorage.getItem('appearance');
    if (saved === 'dark' || saved === 'light' || saved === 'system') {
        updateTheme(saved);
    } else {
        updateAppearance('system');
    }
}

export function initializeTheme(): void {
    if (typeof window === 'undefined') return;

    restoreTheme();
    window.addEventListener('storage', (event) => {
        if (event.storageArea === localStorage && (event.key === 'appearance' || event.key === null)) {
            restoreTheme();
        }
    });
    window.addEventListener('pageshow', (event) => {
        if (event.persisted) restoreTheme();
    });
    window.matchMedia('(prefers-color-scheme: dark)').addEventListener('change', () => updateTheme(appearance.value));
}

export function useAppearance(): UseAppearanceReturn {
    const mounted = useMounted();
    return {
        appearance: computed(() => (mounted.value ? appearance.value : 'system')),
        resolvedAppearance: computed(() => (mounted.value ? resolvedAppearance.value : 'light')),
        updateAppearance,
    };
}
