<script setup lang="ts">
defineOptions({ inheritAttrs: false });
defineProps<{
    error: {
        status: number;
        message: string;
    };
}>();
</script>

<template>
    <div class="flex min-h-screen items-center justify-center bg-background px-6 text-foreground">
        <main class="flex items-center gap-4 text-muted-foreground">
            <span class="border-r pr-4 text-lg font-medium text-foreground">
                {{ error.status }}
            </span>
            <p class="text-sm">{{ error.message }}</p>
        </main>
    </div>
</template>
