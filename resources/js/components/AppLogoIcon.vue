<script setup lang="ts">
import type { HTMLAttributes } from 'vue';
import { cn } from '@/lib/utils';

const props = defineProps<{ class?: HTMLAttributes['class'] }>();
const logoUrl = '/favicon.svg?v=2';
</script>

<template>
    <span
        aria-hidden="true"
        :class="cn('inline-grid size-8 place-items-center rounded-[22%] bg-[#302920]', props.class)"
    >
        <img :src="logoUrl" alt="" width="24" height="24" class="size-3/4" />
    </span>
</template>
