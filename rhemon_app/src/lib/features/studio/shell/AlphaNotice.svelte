<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	const LARGE_DOCUMENT_ELEMENTS = 1_500;

	let { elementCount }: { elementCount: number } = $props();
</script>

<div class="notices">
	<p>
		<strong>Public alpha.</strong>
		This Studio interface is temporary and will change. Save important work elsewhere too.
	</p>
	{#if elementCount > LARGE_DOCUMENT_ELEMENTS}
		<p class="large">
			This document has {elementCount.toLocaleString('en')} elements. Editing can become slow above {LARGE_DOCUMENT_ELEMENTS.toLocaleString(
				'en'
			)}.
		</p>
	{/if}
</div>

<style>
	.notices {
		display: flex;
		flex-wrap: wrap;
		gap: var(--studio-gap-1) var(--studio-gap-6);
		padding: var(--studio-gap-2) var(--studio-gap-4);
		border-block-end: 1px solid var(--studio-border);
		background-color: var(--studio-chrome);
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
	}

	p {
		margin: 0;
	}

	strong {
		color: var(--studio-text);
	}

	.large {
		color: var(--studio-warning);
	}
</style>
