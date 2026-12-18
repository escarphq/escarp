<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { ImageCredit } from './types.ts';

	interface Props {
		credit: ImageCredit;
	}

	let { credit }: Props = $props();
</script>

<a href={credit.sourceUrl} rel="external noopener">{credit.author}</a>,
{#if credit.licenseUrl}
	<a href={credit.licenseUrl} rel="external license noopener">
		{credit.license}
	</a>{:else}{credit.license}{/if}{#if credit.changes},
	{credit.changes}{/if}
