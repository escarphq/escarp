<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { getLocale } from '#lib/paraglide/runtime.js';
	import { m } from '#lib/paraglide/messages.js';

	const LARGE_DOCUMENT_ELEMENTS = 1_500;

	let { elementCount }: { elementCount: number } = $props();
</script>

<div class="notices">
	<p>
		<strong>{m.studio_alpha_notice_title()}</strong>
		{m.studio_alpha_notice_text()}
	</p>
	{#if elementCount > LARGE_DOCUMENT_ELEMENTS}
		<p class="large">
			{m.studio_alpha_notice_large({
				count: elementCount.toLocaleString(getLocale()),
				limit: LARGE_DOCUMENT_ELEMENTS.toLocaleString(getLocale())
			})}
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
