<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { DocumentMedia } from '#lib/features/media/document-media.ts';
	import type { ElementChange } from './change-groups.ts';
	import ChangeContent from './ChangeContent.svelte';
	import ChangeRow from './ChangeRow.svelte';
	import type { SourceTitles } from './content-details.ts';

	interface Props {
		element: ElementChange;
		language: string;
		sourceTitles: SourceTitles;
		media: DocumentMedia;
	}

	let { element, language, sourceTitles, media }: Props = $props();

	const shown = $derived(
		element.changes.length > 1
			? element.changes.filter(({ aspect }) => aspect !== 'structure')
			: element.changes
	);
	const isEmptyContainer = $derived(
		element.nodeType === 'section' && element.changes.every(({ aspect }) => aspect === 'node')
	);
</script>

{#snippet content()}
	{#each shown as change (change.id)}
		<ChangeContent {change} {language} {sourceTitles} {media} />
	{/each}
{/snippet}

<ChangeRow changes={element.changes} children={isEmptyContainer ? undefined : content} />
