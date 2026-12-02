import type { Directive } from 'vue';
import type { Auth, FlashToast } from '@/types';

declare module '@inertiajs/core' {
    interface InertiaConfig {
        sharedPageProps: {
            name: string;
            auth: Auth;
            canRegister: boolean;
            sidebarOpen: boolean;
            status: string | null;
        };
        flashDataType: { toast?: FlashToast };
    }
}

declare module 'vue' {
    interface GlobalDirectives {
        vFocus: Directive<HTMLElement, boolean | undefined>;
    }
}
