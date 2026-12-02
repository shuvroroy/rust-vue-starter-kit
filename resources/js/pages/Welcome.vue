<script setup lang="ts">
import { onMounted, onUnmounted, ref, useTemplateRef } from 'vue';

import laravel from '../../images/laravel.svg';
import sky from '../../images/sky.webp';

defineOptions({ inheritAttrs: false });
defineProps<{ laravelVersion: string }>();

const canvas = useTemplateRef<HTMLCanvasElement>('canvas');
const rendering = ref(false);
let stopTerrain: (() => void) | undefined;

onMounted(async () => {
    try {
        const { renderTerrain } = await import('../welcome/terrain');
        if (!canvas.value) return;

        const dispose = await renderTerrain(canvas.value);
        if (!canvas.value) {
            dispose();
            return;
        }

        stopTerrain = dispose;
        rendering.value = true;
    } catch {
        // The sky stays visible when WebGPU is unavailable.
    }
});

onUnmounted(() => stopTerrain?.());
</script>

<template>
    <div
        class="relative flex min-h-screen flex-col items-center justify-center overflow-hidden bg-white text-[#706f6c]"
    >
        <div
            v-if="!rendering"
            class="absolute inset-0 bg-cover bg-top bg-no-repeat opacity-20"
            :style="{ backgroundImage: `url(${sky})` }"
        />
        <canvas ref="canvas" aria-hidden="true" class="pointer-events-none absolute inset-0 size-full" />

        <footer class="absolute inset-x-0 bottom-6 flex items-center justify-center gap-4">
            <img
                :src="laravel"
                alt="Laravel"
                :title="`Laravel for Rust v${laravelVersion}`"
                class="h-6 w-auto opacity-65"
            />
            <a
                href="https://laravel.com/rust/docs"
                target="_blank"
                class="font-medium text-zinc-450 underline decoration-zinc-500/30 underline-offset-4 transition hover:decoration-zinc-500 text-[11px]"
            >
                Documentation
            </a>
        </footer>
    </div>
</template>
