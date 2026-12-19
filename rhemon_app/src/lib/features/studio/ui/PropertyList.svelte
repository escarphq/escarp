<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts" module>
	export interface Property {
		label: string;
		value: string;
		muted?: boolean;
	}
</script>

<script lang="ts">
	interface Props {
		properties: readonly Property[];
	}

	let { properties }: Props = $props();
</script>

<dl class="property-list">
	{#each properties as property (property.label)}
		<dt>{property.label}</dt>
		<dd class={{ muted: property.muted }}>{property.value}</dd>
	{/each}
</dl>

<style>
	.property-list {
		display: grid;
		grid-template-columns: var(--studio-field-label-width) minmax(0, 1fr);
		column-gap: var(--studio-gap-4);
		row-gap: var(--studio-gap-3);
		align-items: baseline;
		margin: 0;
		line-height: var(--line-height-snug);
	}

	dt {
		color: var(--studio-text-muted);
		font-size: var(--studio-font-size-sm);
	}

	dd {
		margin: 0;
		color: var(--studio-text);
		overflow-wrap: anywhere;
	}

	.muted {
		color: var(--studio-text-subtle);
	}
</style>
