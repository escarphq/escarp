<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import type { ImageCredit } from './types.ts';

	interface Props {
		credit: ImageCredit;
	}

	let { credit }: Props = $props();

	const SEPARATOR = ', ';

	const hasOrigin = $derived(credit.author !== '' || credit.sourceUrl !== undefined);
</script>

{#if credit.author && credit.sourceUrl}
	<a href={credit.sourceUrl} rel="external noopener noreferrer">{credit.author}</a>
{:else if credit.author}
	{credit.author}
{:else if credit.sourceUrl}
	<a href={credit.sourceUrl} rel="external noopener noreferrer">{m.reader_credit_source()}</a>
{/if}{#if hasOrigin}{SEPARATOR}{/if}{#if credit.licenseUrl}
	<a href={credit.licenseUrl} rel="external license noopener noreferrer">{credit.license}</a>
{:else}
	{credit.license}
{/if}{#if credit.changes}{SEPARATOR}{credit.changes}{/if}
