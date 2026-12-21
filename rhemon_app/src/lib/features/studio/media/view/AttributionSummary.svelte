<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import type { MediaAttribution } from '#lib/features/media/library-api.ts';
	import { describeLicense } from '#lib/features/media/licenses.ts';

	interface Props {
		attribution: MediaAttribution;
	}

	let { attribution }: Props = $props();

	const license = $derived(
		attribution.license === null
			? m.studio_attribution_not_chosen()
			: describeLicense(attribution.license)
	);
</script>

{#snippet externalLink(url: string, text: string)}
	<!-- eslint-disable-next-line svelte/no-navigation-without-resolve -->
	<a href={url} target="_blank" rel="noopener noreferrer">{text}</a>
{/snippet}

<dl>
	{#if attribution.description !== ''}
		<dt>{m.studio_attribution_description()}</dt>
		<dd class="description">{attribution.description}</dd>
	{/if}
	<dt>{m.studio_attribution_creator()}</dt>
	<dd class={{ muted: attribution.creator === '' }}>
		{attribution.creator || m.studio_attribution_not_stated()}
	</dd>
	<dt>{m.studio_attribution_license()}</dt>
	<dd class={{ muted: attribution.license === null }}>
		{#if attribution.licenseUrl !== null}
			{@render externalLink(attribution.licenseUrl, license)}
		{:else}
			{license}
		{/if}
	</dd>
	<dt>{m.studio_attribution_source()}</dt>
	<dd class={{ muted: attribution.sourceUrl === null }}>
		{#if attribution.sourceUrl !== null}
			{@render externalLink(attribution.sourceUrl, new URL(attribution.sourceUrl).hostname)}
		{:else}
			{m.studio_attribution_not_stated()}
		{/if}
	</dd>
</dl>

<style>
	dl {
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

	.description {
		white-space: pre-line;
	}

	.muted {
		color: var(--studio-text-subtle);
	}

	a {
		color: var(--studio-accent-text);
	}
</style>
