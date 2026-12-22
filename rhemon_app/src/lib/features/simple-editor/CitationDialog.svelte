<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { untrack } from 'svelte';
	import { SvelteSet } from 'svelte/reactivity';
	import { findCitableSource } from '#lib/features/documents/citations.ts';
	import { MAX_LOCATOR_LENGTH } from '#lib/features/documents/limits.ts';
	import { collapseControlCharacters } from '#lib/features/documents/plain-text.ts';
	import type { CslItem, SourceId } from '#lib/features/documents/types.ts';
	import { listSourceEntries } from '#lib/features/studio/panels/assets/assets.ts';
	import { createSourceItem } from '#lib/features/studio/sources/source-form.ts';
	import SourceFields from '#lib/features/studio/sources/SourceFields.svelte';
	import { findSelectedCitation } from '#lib/features/studio/text/citation-marks.ts';
	import ActionButton from '#lib/features/studio/ui/ActionButton.svelte';
	import Dialog from '#lib/features/studio/ui/Dialog.svelte';
	import DialogField from '#lib/features/studio/ui/DialogField.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { getSimpleEditor } from './simple-editor.svelte.ts';

	const FILTER_FROM = 8;

	const simple = getSimpleEditor();
	const { editor } = simple.session;
	const formId = $props.id();

	const selected = untrack(
		() => simple.textEditor && findSelectedCitation(simple.textEditor.state)?.data
	);
	const requested = untrack(() =>
		simple.dialog?.kind === 'citation' ? simple.dialog.sourceId : undefined
	);
	const chosen = new SvelteSet<SourceId>([
		...(selected?.sources ?? []),
		...(requested === undefined ? [] : [requested])
	]);

	const sources = $derived(
		listSourceEntries(editor.document, editor.tree).filter(
			({ id }) => findCitableSource(editor.document, id) !== undefined || chosen.has(id)
		)
	);

	let dialog: HTMLDialogElement | undefined = $state();
	let creating = $state(untrack(() => sources.length === 0));
	let filter = $state('');
	let locator = $state(selected?.locator ?? '');
	let problem = $state<string | undefined>();

	const newItem = createSourceItem('webpage', new Date());

	const listed = $derived.by(() => {
		const wanted = filter.trim().toLocaleLowerCase();
		if (wanted === '') return sources;
		return sources.filter(({ id, citation }) =>
			chosen.has(id) ? true : citation.toLocaleLowerCase().includes(wanted)
		);
	});

	function toggle(id: SourceId, checked: boolean) {
		problem = undefined;
		if (checked) chosen.add(id);
		else chosen.delete(id);
	}

	function cite() {
		if (chosen.size === 0) {
			problem = m.simple_citation_none_chosen();
			return;
		}
		dialog?.close();
		simple.cite({ sources: [...chosen], locator: collapseControlCharacters(locator) });
	}

	function createSource(item: CslItem) {
		const id = simple.saveSource(undefined, item);
		if (id === undefined) {
			problem = simple.problem ?? m.simple_source_not_saved();
			return;
		}
		problem = undefined;
		chosen.add(id);
		cite();
	}

	function remove() {
		dialog?.close();
		simple.removeCitation();
	}
</script>

<Dialog
	bind:element={dialog}
	title={selected ? m.simple_citation_edit_title() : m.simple_citation_insert_title()}
	fixedActions
	onclose={() => simple.closeDialog()}
>
	{#if creating}
		<p class="note">{m.simple_citation_new_note()}</p>
		<SourceFields id={formId} item={newItem} onsave={createSource} />
	{:else}
		<form
			id={formId}
			onsubmit={(event) => {
				event.preventDefault();
				cite();
			}}
		>
			{#if sources.length > FILTER_FROM}
				<DialogField label={m.simple_citation_filter()} type="search" bind:value={filter} />
			{/if}
			<fieldset>
				<legend>{m.simple_citation_choose()}</legend>
				<ul>
					{#each listed as source (source.id)}
						<li>
							<label>
								<input
									type="checkbox"
									checked={chosen.has(source.id)}
									onchange={(event) => toggle(source.id, event.currentTarget.checked)}
								/>
								<span>
									<span class="title">{source.title}</span>
									{#if source.byline !== ''}<span class="note">{source.byline}</span>{/if}
								</span>
							</label>
						</li>
					{:else}
						<li class="note">{m.simple_citation_no_match()}</li>
					{/each}
				</ul>
			</fieldset>
			<DialogField
				label={m.simple_citation_locator()}
				hint={m.simple_citation_locator_hint()}
				maxlength={MAX_LOCATOR_LENGTH}
				autofocus={requested !== undefined}
				bind:value={locator}
			/>
		</form>
		<div>
			<ActionButton onclick={() => (creating = true)}>{m.simple_citation_new()}</ActionButton>
		</div>
	{/if}
	{#if problem}<p class="problem" role="alert">{problem}</p>{/if}
	{#snippet actions()}
		{#if selected && !creating}
			<ActionButton onclick={remove}>{m.simple_citation_remove()}</ActionButton>
		{/if}
		{#if creating && sources.length > 0}
			<ActionButton onclick={() => (creating = false)}>{m.studio_action_back()}</ActionButton>
		{:else}
			<ActionButton onclick={() => dialog?.close()}>{m.studio_action_cancel()}</ActionButton>
		{/if}
		<ActionButton type="submit" form={formId} primary>
			{selected ? m.simple_citation_update() : m.simple_citation_insert()}
		</ActionButton>
	{/snippet}
</Dialog>

<style>
	form,
	ul {
		display: grid;
		gap: var(--space-4);
	}

	ul {
		gap: 0;
		max-block-size: 16rem;
		margin: 0;
		padding: 0;
		overflow-y: auto;
		list-style: none;
	}

	fieldset {
		min-inline-size: 0;
		margin: 0;
		padding: 0;
		border: 0;
	}

	legend {
		margin-block-end: var(--space-2);
		padding: 0;
		color: var(--color-text-muted);
	}

	label {
		display: grid;
		grid-template-columns: auto minmax(0, 1fr);
		gap: var(--space-3);
		padding: var(--space-2);
		border-radius: var(--radius-sm);
		overflow-wrap: anywhere;
		cursor: pointer;
	}

	label:hover {
		background-color: var(--color-surface-muted);
	}

	input {
		inline-size: var(--size-icon);
		block-size: var(--size-icon);
		margin: 0;
		accent-color: var(--color-accent);
	}

	.title {
		display: block;
		font-weight: var(--font-weight-medium);
	}

	.note {
		color: var(--color-text-muted);
	}

	.problem {
		color: var(--color-danger);
	}
</style>
