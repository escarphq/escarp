<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Frame } from '#lib/features/documents/types.ts';
	import FillField from './FillField.svelte';
	import NumberField from './NumberField.svelte';
	import StudioPanel from './StudioPanel.svelte';
	import type { ElementEntry } from './types.ts';

	interface Props {
		element: ElementEntry | undefined;
		count: number;
		frame: Frame | undefined;
		fill: string | undefined;
		editable: boolean;
		onframechange: (frame: Frame, label: string) => void;
		onfillchange: (fill: string) => void;
	}

	type FrameField = 'x' | 'y' | 'width' | 'height' | 'rotation' | 'z';

	interface FieldDefinition {
		field: FrameField;
		label: string;
		unit?: string;
		min?: number;
	}

	const MIN_FRAME_SIZE = 1;

	const FIELDS: readonly FieldDefinition[] = [
		{ field: 'x', label: 'X', unit: 'px' },
		{ field: 'y', label: 'Y', unit: 'px' },
		{ field: 'width', label: 'W', unit: 'px', min: MIN_FRAME_SIZE },
		{ field: 'height', label: 'H', unit: 'px', min: MIN_FRAME_SIZE },
		{ field: 'rotation', label: 'R', unit: '°' },
		{ field: 'z', label: 'Z' }
	];

	const FIELD_NAMES: Readonly<Record<FrameField, string>> = {
		x: 'Horizontal position',
		y: 'Vertical position',
		width: 'Width',
		height: 'Height',
		rotation: 'Rotation',
		z: 'Stacking order'
	};

	let { element, count, frame, fill, editable, onframechange, onfillchange }: Props = $props();

	function changeField(field: FrameField, value: number) {
		if (!frame) return;
		onframechange({ ...frame, [field]: value }, `Change ${FIELD_NAMES[field].toLowerCase()}`);
	}
</script>

<StudioPanel title="Properties">
	<div class="properties">
		{#if count === 0}
			<p class="hint">Select an element to see its position and size.</p>
		{:else if count > 1 || !element}
			<p class="hint">{count} elements selected.</p>
		{:else}
			<div class="element">
				<element.icon class="icon" aria-hidden="true" />
				<div class="names">
					<span class="type">{element.typeLabel}</span>
					<span class="label">{element.label}</span>
				</div>
			</div>
			{#if element.locked}
				<p class="hint">This element type is not supported by this editor. It stays unchanged.</p>
			{:else if !frame}
				<p class="hint">
					This layout shows the article in reading order, so the element has no position of its own.
				</p>
			{:else}
				<fieldset class="frame-fields" disabled={!editable}>
					<legend class="visually-hidden">Position and size</legend>
					{#each FIELDS as { field, label, unit, min } (field)}
						<NumberField
							{label}
							name={FIELD_NAMES[field]}
							{unit}
							{min}
							value={frame[field] ?? 0}
							disabled={!editable}
							oncommit={(value: number) => changeField(field, value)}
						/>
					{/each}
				</fieldset>
				{#if !editable}
					<p class="hint">This breakpoint reuses another layout and cannot be edited here.</p>
				{/if}
			{/if}
			{#if fill !== undefined}
				<FillField value={fill} disabled={!editable} oncommit={onfillchange} />
			{/if}
		{/if}
	</div>
</StudioPanel>

<style>
	.properties {
		display: grid;
		gap: var(--space-3);
		padding: var(--space-2) var(--space-4);
	}

	.element {
		display: flex;
		align-items: center;
		gap: var(--space-2);
	}

	.element :global(.icon) {
		flex: none;
		inline-size: var(--size-icon-lg);
		block-size: var(--size-icon-lg);
		color: var(--color-text-muted);
	}

	.names {
		display: grid;
		min-inline-size: 0;
	}

	.type {
		color: var(--color-text-muted);
		font-size: var(--font-size-xs);
	}

	.label {
		overflow: hidden;
		font-size: var(--font-size-sm);
		font-weight: var(--font-weight-medium);
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.frame-fields {
		display: grid;
		grid-template-columns: repeat(2, minmax(0, 1fr));
		gap: var(--space-2);
		min-inline-size: 0;
		margin: 0;
		padding: 0;
		border: none;
	}

	.hint {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}
</style>
