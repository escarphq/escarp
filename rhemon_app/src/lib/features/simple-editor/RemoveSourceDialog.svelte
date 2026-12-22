<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { untrack } from 'svelte';
	import { findCitableSource } from '#lib/features/documents/citations.ts';
	import type { SourceId } from '#lib/features/documents/types.ts';
	import { describeSourceTitle } from '#lib/features/studio/sources/source-labels.ts';
	import ActionButton from '#lib/features/studio/ui/ActionButton.svelte';
	import Dialog from '#lib/features/studio/ui/Dialog.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { getSimpleEditor } from './simple-editor.svelte.ts';
	import { planSourceRemoval } from '#lib/features/studio/sources/source-removal.ts';

	interface Props {
		sourceId: SourceId;
	}

	let { sourceId }: Props = $props();

	const simple = getSimpleEditor();

	const { title, citations, removable } = untrack(() => {
		const document = simple.session.readCurrentDocument();
		const source = findCitableSource(document, sourceId);
		return {
			title: source ? describeSourceTitle(source.csl) : '',
			citations: simple.countCitations(sourceId),
			removable: planSourceRemoval(document, sourceId) !== undefined
		};
	});

	let dialog: HTMLDialogElement | undefined = $state();
	let failed = $state(false);

	function remove() {
		failed = !simple.removeSource(sourceId);
		if (!failed) dialog?.close();
	}

	function close() {
		simple.closeDialog();
		void simple.restoreLostFocus();
	}
</script>

<Dialog bind:element={dialog} title={m.simple_source_remove_title()} onclose={close}>
	<p class="title">{title}</p>
	{#if !removable}
		<p>{m.simple_source_remove_blocked()}</p>
	{:else if citations > 0}
		<p>{m.simple_source_remove_cited({ count: citations })}</p>
	{:else}
		<p>{m.simple_source_remove_uncited()}</p>
	{/if}
	{#if failed}<p role="alert">{m.simple_source_not_saved()}</p>{/if}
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
</style>
