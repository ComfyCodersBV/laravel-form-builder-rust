<script setup lang="ts">
import { Form } from '@form-builder';
import type { FormSchema } from '@form-builder';

defineProps<{
    form: FormSchema;
}>();
</script>

<template>
    <main class="mx-auto max-w-3xl p-8">
        <h1 class="mb-6 text-2xl font-semibold">Shipment</h1>
        <Form :schema="form" />
        <button
            type="submit"
            :form="form.id"
            class="mt-6 rounded-md bg-indigo-600 px-4 py-2 text-sm font-semibold text-white hover:bg-indigo-500"
        >
            Save
        </button>
    </main>
</template>
