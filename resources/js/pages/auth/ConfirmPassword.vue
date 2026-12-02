<script setup lang="ts">
import { Form, Head } from '@inertiajs/vue3';
import InputError from '@/components/InputError.vue';
import PasswordInput from '@/components/PasswordInput.vue';
import { Button } from '@/components/ui/button';
import { Label } from '@/components/ui/label';
import { Spinner } from '@/components/ui/spinner';

defineOptions({
    layout: {
        title: 'Confirm password',
        description: 'This is a secure area of the application. Please confirm your password before continuing.',
    },
});
</script>

<template>
    <Head title="Confirm password" />

    <Form
        action="/user/confirm-password"
        method="post"
        :reset-on-success="['password']"
        v-slot="{ errors, processing }"
    >
        <div class="space-y-6">
            <div class="grid gap-2">
                <Label for="password">Password</Label>
                <PasswordInput
                    id="password"
                    name="password"
                    placeholder="Password"
                    autocomplete="current-password"
                    autofocus
                />
                <InputError :message="errors.password" />
            </div>
            <Button type="submit" class="w-full" :disabled="processing" data-test="confirm-password-button">
                <Spinner v-if="processing" />
                Confirm password
            </Button>
        </div>
    </Form>
</template>
