<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { untrack } from 'svelte';
	import { findCitableSource } from '#lib/features/documents/citations.ts';
	import type { SourceId } from '#lib/features/documents/types.ts';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import ActionButton from '../ui/ActionButton.svelte';
	import Dialog from '../ui/Dialog.svelte';
	import { describeSourceTitle } from './source-labels.ts';
	import { countSourceCitations, planSourceRemoval } from './source-removal.ts';

	interface Props {
		sourceId: SourceId;
		onclose: () => void;
	}

	let { sourceId, onclose }: Props = $props();

	const session = getStudioSession();

	const { title, citations, removable } = untrack(() => {
		const document = session.readCurrentDocument();
		const source = findCitableSource(document, sourceId);
		return {
			title: source ? describeSourceTitle(source.csl) : '',
			citations: countSourceCitations(document, sourceId),
			removable: planSourceRemoval(document, sourceId) !== undefined
		};
	});

	let dialog: HTMLDialogElement | undefined = $state();
	let failed = $state(false);

	function remove() {
		failed = !session.sources.removeSource(sourceId);
		if (!failed) dialog?.close();
	}
</script>

<Dialog bind:element={dialog} title={m.simple_source_remove_title()} {onclose}>
	<p class="title">{title}</p>
	{#if !removable}
		<p>{m.studio_source_remove_blocked()}</p>
	{:else if citations > 0}
		<p>{m.studio_source_remove_cited({ count: citations })}</p>
	{:else}
		<p>{m.studio_source_remove_uncited()}</p>
	{/if}
	{#if failed}<p class="problem" role="alert">{m.simple_source_not_saved()}</p>{/if}
	{#snippet actions()}
		<ActionButton onclick={() => dialog?.close()}>
			{removable ? m.studio_action_cancel() : m.studio_action_close()}
		</ActionButton>
		{#if removable}
			<ActionButton primary onclick={remove}>{m.simple_source_remove()}</ActionButton>
		{/if}
	{/snippet}
</Dialog>

<style>
	.title {
		font-weight: var(--font-weight-semibold);
		overflow-wrap: anywhere;
	}

	.problem {
		color: var(--studio-danger);
	}
</style>
