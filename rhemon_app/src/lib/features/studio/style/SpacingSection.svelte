<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import Scan from '@lucide/svelte/icons/scan';
	import SquareRoundCorner from '@lucide/svelte/icons/square-round-corner';
	import { acceptsStyleGroup, STYLE_LIMITS } from '#lib/features/documents/node-style.ts';
	import type { NodeId } from '#lib/features/documents/types.ts';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import FieldRow from '../ui/FieldRow.svelte';
	import NumberField from '../ui/NumberField.svelte';
	import { readStyle, shareValue } from './style-edit.ts';
	import StyleSection from './StyleSection.svelte';
	import { createStyleWriter } from './style-writer.ts';

	interface Props {
		ids: readonly NodeId[];
	}

	const FIELDS = [
		{ group: 'radius', label: m.studio_spacing_radius(), icon: SquareRoundCorner },
		{ group: 'padding', label: m.studio_spacing_padding(), icon: Scan }
	] as const;

	let { ids }: Props = $props();

	const { editor } = getStudioSession();
	const writer = createStyleWriter(editor, () => ids);

	const nodes = $derived(ids.map((id) => editor.document.nodes[id]));
	const fields = $derived(
		FIELDS.filter(({ group }) => nodes.every((node) => acceptsStyleGroup(node, group))).map(
			(field) => ({
				...field,
				shared: shareValue(nodes.map((node) => readStyle(node)[field.group]))
			})
		)
	);
	const title = $derived(fields.length === 1 ? fields[0].label : m.studio_style_corners_spacing());
</script>

{#if fields.length > 0}
	<StyleSection
		{title}
		modified={fields.some(({ shared }) => shared.mixed || shared.value !== undefined)}
		onreset={() => writer.clear(fields.map(({ group }) => group))}
	>
		{#each fields as { group, label, icon, shared } (group)}
			<FieldRow {label}>
				<NumberField
					{label}
					{icon}
					value={shared.value}
					base={0}
					mixed={shared.mixed}
					placeholder="0"
					unit="px"
					{...STYLE_LIMITS[group]}
					onpreview={(value: number) => writer.preview(group, () => value)}
					oncancel={() => writer.cancel()}
					oncommit={(value: number) => writer.commit(group, () => value, 'value')}
				/>
			</FieldRow>
		{/each}
	</StyleSection>
{/if}
