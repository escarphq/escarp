<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import Minus from '@lucide/svelte/icons/minus';
	import Plus from '@lucide/svelte/icons/plus';
	import { MAX_SHADOWS } from '#lib/features/documents/limits.ts';
	import { STYLE_LIMITS, type NumberRange } from '#lib/features/documents/node-style.ts';
	import type { NodeId, Shadow } from '#lib/features/documents/types.ts';
	import { castsOutlineShadow } from '#lib/features/reader/box-style.ts';
	import PaintFields from '../inspector/PaintFields.svelte';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import FieldRow from '../ui/FieldRow.svelte';
	import IconButton from '../ui/IconButton.svelte';
	import NumberField from '../ui/NumberField.svelte';
	import MixedNotice from './MixedNotice.svelte';
	import { patchShadow, readStyle, shareValue } from './style-edit.ts';
	import StyleSection from './StyleSection.svelte';
	import { createStyleWriter } from './style-writer.ts';
	import { DEFAULT_SHADOW_COLOR } from './default-colors.ts';

	interface Props {
		ids: readonly NodeId[];
	}

	interface LengthField {
		field: 'x' | 'y' | 'blur' | 'spread';
		label: string;
		prefix: string;
		range: NumberRange;
	}

	const DEFAULT_SHADOW: Shadow = { x: 0, y: 8, blur: 24, color: DEFAULT_SHADOW_COLOR };
	const SHADOW_KEY = 'shadow';
	const OFFSETS: readonly LengthField[] = [
		{ field: 'x', label: m.studio_shadow_x(), prefix: 'X', range: STYLE_LIMITS.shadowOffset },
		{ field: 'y', label: m.studio_shadow_y(), prefix: 'Y', range: STYLE_LIMITS.shadowOffset }
	];
	const BLUR: LengthField = {
		field: 'blur',
		label: m.studio_shadow_blur(),
		prefix: 'B',
		range: STYLE_LIMITS.shadowBlur
	};
	const SPREAD: LengthField = {
		field: 'spread',
		label: m.studio_shadow_spread(),
		prefix: 'S',
		range: STYLE_LIMITS.shadowOffset
	};

	let { ids }: Props = $props();

	const { editor } = getStudioSession();
	const writer = createStyleWriter(editor, () => ids);

	const nodes = $derived(ids.map((id) => editor.document.nodes[id]));
	const lists = $derived(nodes.map((node) => readStyle(node).shadows ?? []));
	const shared = $derived(shareValue(lists));
	const outlined = $derived(nodes.some(castsOutlineShadow));
	const rows = $derived([
		{ label: m.studio_shadow_offset(), fields: OFFSETS },
		outlined
			? { label: m.studio_shadow_blur(), fields: [BLUR] }
			: { label: m.studio_shadow_blur_spread(), fields: [BLUR, SPREAD] }
	]);

	function patch(index: number, fields: Partial<Shadow>) {
		return (current: readonly Shadow[] = []) =>
			current.map((shadow, position) =>
				position === index ? patchShadow(shadow, fields) : shadow
			);
	}

	function toColor(paints: ReadonlyMap<string, string>): Partial<Shadow> {
		const color = paints.get(SHADOW_KEY);
		return color === undefined ? {} : { color };
	}
</script>

<StyleSection
	title={m.studio_style_shadows()}
	modified={lists.some((shadows) => shadows.length > 0)}
	onreset={() => writer.commit('shadows', () => undefined)}
>
	{#snippet actions()}
		<IconButton
			icon={Plus}
			label={m.studio_shadow_add()}
			size="sm"
			disabled={shared.mixed || (shared.value?.length ?? 0) >= MAX_SHADOWS}
			reason={shared.mixed
				? m.studio_style_mixed()
				: m.studio_shadow_add_reason({ count: MAX_SHADOWS })}
			onclick={() => writer.commit('shadows', (current = []) => [...current, DEFAULT_SHADOW])}
		/>
	{/snippet}
	{#if shared.mixed}
		<MixedNotice
			onunify={() => writer.commit('shadows', () => lists.find((shadows) => shadows.length > 0))}
		/>
	{/if}
	{#each shared.value ?? [] as shadow, index (index)}
		{@const label = m.studio_shadow_label({ index: index + 1 })}
		<div class="shadow" role="group" aria-label={label}>
			<PaintFields
				{label}
				paints={new Map([[SHADOW_KEY, shadow.color]])}
				onpreview={(paints: Map<string, string>) =>
					writer.preview('shadows', patch(index, toColor(paints)))}
				oncancel={() => writer.cancel()}
				oncommit={(paints: Map<string, string>) =>
					writer.commit('shadows', patch(index, toColor(paints)), `color-${index}`)}
			>
				{#snippet trailing()}
					<IconButton
						icon={Minus}
						label={m.studio_shadow_remove({ index: index + 1 })}
						size="sm"
						onclick={() => writer.commit('shadows', (current = []) => current.toSpliced(index, 1))}
					/>
				{/snippet}
			</PaintFields>
			{#each rows as row (row.label)}
				<FieldRow label={row.label} columns={2}>
					{#each row.fields as { field, label: fieldLabel, prefix, range } (field)}
						<NumberField
							label={fieldLabel}
							{prefix}
							value={shadow[field] ?? 0}
							unit="px"
							{...range}
							onpreview={(value: number) =>
								writer.preview('shadows', patch(index, { [field]: value }))}
							oncancel={() => writer.cancel()}
							oncommit={(value: number) =>
								writer.commit('shadows', patch(index, { [field]: value }), `${field}-${index}`)}
						/>
					{/each}
				</FieldRow>
			{/each}
		</div>
	{/each}
</StyleSection>

<style>
	.shadow {
		display: grid;
		gap: var(--studio-gap-3);
	}

	.shadow + .shadow {
		padding-block-start: var(--studio-gap-4);
		border-block-start: 1px solid var(--studio-border);
	}
</style>
