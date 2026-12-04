<script setup lang="ts">
import { Form } from '@form-builder';
import type { FormSchema } from '@form-builder';

defineProps<{
    form: FormSchema;
}>();

window.grecaptcha ??= {
    ready: (callback: () => void) => callback(),
    execute: async () => 'demo-token',
};
</script>

<template>
    <main class="mx-auto max-w-3xl p-8">
        <h1 class="mb-6 text-2xl font-semibold">Contact</h1>
        <Form :schema="form" />
    </main>
</template>
