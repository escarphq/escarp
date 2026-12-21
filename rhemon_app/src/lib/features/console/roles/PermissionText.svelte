<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { CatalogPermission } from './api.ts';
	import { describePermission } from './permission-texts.ts';

	interface Props {
		permission: CatalogPermission;
		note?: string;
	}

	let { permission, note }: Props = $props();

	const CATALOG_LANGUAGE = 'en';

	const text = $derived(describePermission(permission));
</script>

<span class="permission">
	<span class="label">{text.label}</span>
	<span class="description" lang={text.translated ? undefined : CATALOG_LANGUAGE}>
		{text.description}
	</span>
	{#if note}
		<span class="note">{note}</span>
	{/if}
</span>

<style>
	.permission {
		display: grid;
		gap: var(--space-1);
		min-inline-size: 0;
		overflow-wrap: anywhere;
	}

	.label {
		font-weight: var(--font-weight-medium);
	}

	.description,
	.note {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.note {
		font-style: italic;
	}
</style>
