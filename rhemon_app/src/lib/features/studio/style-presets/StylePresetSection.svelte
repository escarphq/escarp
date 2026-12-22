<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { MAX_PRESET_NAME_LENGTH, MAX_STYLE_PRESETS } from '#lib/features/documents/limits.ts';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import ActionButton from '../ui/ActionButton.svelte';
	import FieldRow from '../ui/FieldRow.svelte';
	import PanelSection from '../ui/PanelSection.svelte';
	import SelectField from '../ui/SelectField.svelte';
	import TextField from '../ui/TextField.svelte';
	import {
		applyPresetToSelection,
		canUpdatePresetFromSelection,
		createPresetFromSelection,
		describeDetachPresetBlocker,
		describeResetPresetBlocker,
		detachSelectionFromPresets,
		findPresetSource,
		listPresetTargets,
		resetSelectionToPresets,
		updatePresetFromSelection
	} from './preset-actions.ts';
	import {
		canCreateStylePreset,
		readStyleLink,
		readStylePresets,
		renameStylePreset
	} from './style-presets.ts';

	const NO_PRESET = '';
	const MIXED = 'mixed';

	const session = getStudioSession();
	const { editor } = session;

	const document = $derived(editor.store.committedDocument);
	const presets = $derived(readStylePresets(document));
	const targets = $derived(listPresetTargets(editor));
	const links = $derived(targets.map((id) => readStyleLink(document, document.nodes[id])));
	const linkedIds = $derived(new Set(links.map((link) => link?.preset.id ?? NO_PRESET)));
	const value = $derived(linkedIds.size === 1 ? [...linkedIds][0] : MIXED);
	const modified = $derived(links.some((link) => link?.modified));
	const linked = $derived(presets.find((preset) => preset.id === value));
	const options = $derived([
		{ value: NO_PRESET, label: m.studio_style_presets_none() },
		...(value === MIXED ? [{ value: MIXED, label: m.studio_style_presets_mixed() }] : []),
		...presets.map((preset) => ({
			value: preset.id,
			label:
				preset.id === value && modified
					? m.studio_style_presets_modified({ name: preset.name })
					: preset.name
		}))
	]);
	const source = $derived(findPresetSource(editor));
	const canCreate = $derived(canCreateStylePreset(document));
	const canUpdate = $derived(canUpdatePresetFromSelection(editor));
	const canReset = $derived(describeResetPresetBlocker(editor) === undefined);
	const canDetach = $derived(describeDetachPresetBlocker(editor) === undefined);
	const offersCreate = $derived(source !== undefined && canCreate);

	function choose(next: string) {
		if (next === MIXED) return;
		if (next === NO_PRESET) detachSelectionFromPresets(editor);
		else applyPresetToSelection(session, next);
	}

	function rename(name: string) {
		if (linked) editor.store.commit(renameStylePreset(document, linked.id, name));
	}
</script>

{#if targets.length > 0}
	<PanelSection title={m.studio_style_presets_title()}>
		{#if presets.length > 0}
			<FieldRow label={m.studio_style_presets_title()}>
				<SelectField
					label={m.studio_style_presets_title()}
					hiddenLabel
					{options}
					{value}
					onchange={choose}
				/>
			</FieldRow>
		{/if}
		{#if linked}
			<FieldRow label={m.studio_style_presets_name()}>
				<TextField
					label={m.studio_style_presets_name()}
					value={linked.name}
					maxlength={MAX_PRESET_NAME_LENGTH}
					oncommit={rename}
				/>
			</FieldRow>
		{/if}
		{#if modified}
			<p class="note">{m.studio_style_presets_modified_note()}</p>
		{/if}
		{#if canUpdate || canReset || canDetach || offersCreate}
			<div class="actions">
				{#if canUpdate}
					<ActionButton onclick={() => updatePresetFromSelection(editor)}>
						{m.studio_style_presets_update()}
					</ActionButton>
				{/if}
				{#if canReset || canDetach}
					<div class="pair">
						{#if canReset}
							<ActionButton onclick={() => resetSelectionToPresets(editor)}>
								{m.studio_style_presets_reset()}
							</ActionButton>
						{/if}
						{#if canDetach}
							<ActionButton onclick={() => detachSelectionFromPresets(editor)}>
								{m.studio_style_presets_detach()}
							</ActionButton>
						{/if}
					</div>
				{/if}
				{#if offersCreate}
					<ActionButton onclick={() => createPresetFromSelection(session)}>
						{m.studio_style_presets_create()}
					</ActionButton>
				{/if}
			</div>
		{/if}
		{#if source !== undefined && !canCreate}
			<p class="note">{m.studio_style_presets_full({ count: MAX_STYLE_PRESETS })}</p>
		{/if}
	</PanelSection>
{/if}

<style>
	.actions {
		display: grid;
		gap: var(--studio-gap-3);
	}

	.pair {
		display: grid;
		grid-auto-columns: minmax(0, 1fr);
		grid-auto-flow: column;
		gap: var(--studio-gap-3);
	}

	.note {
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
		line-height: var(--line-height-snug);
	}
</style>
